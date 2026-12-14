-- The snapshot is bound to $1, the owning system to $2.
WITH changes AS (
    SELECT value->'create_table' AS t FROM jsonb_array_elements($1::text::jsonb#>'{request,changes}')
    WHERE value ? 'create_table'
), additions AS (
    SELECT t, ($1::text::jsonb->'ids'->>(t->>'name'))::uuid AS tid, $1::text::jsonb->'ids' AS ids FROM changes
), fields AS (
    SELECT a.*,f,pos,(ids->>((t->>'name')||'.'||(f->>'name')))::uuid AS fid
    FROM additions a, jsonb_array_elements(t->'columns') WITH ORDINALITY AS x(f,pos)
), resources AS (
    INSERT INTO catalog.objects(id,kind,parent_id)
    SELECT tid,'table',$2::text::uuid FROM additions
    UNION ALL SELECT fid,'column',tid FROM fields
), new_tables AS (
    INSERT INTO catalog.tables(id,system_id,name)
    SELECT tid,$2::text::uuid,t->>'name' FROM additions
), new_columns AS (
    INSERT INTO catalog.columns(id,table_id,name,data_type,nullable,position,precision_value,scale_value)
    SELECT fid,tid,f->>'name',f->>'type',(f->>'nullable')::boolean,pos,
        (f->>'precision')::integer,(f->>'scale')::integer FROM fields
), components AS (
    SELECT a.*,kind,c,(ids->>((t->>'name')||':'||(c->>'name')))::uuid AS cid
    FROM additions a, unnest(ARRAY['keys','indexes','relationships','checks']) kind,
        jsonb_array_elements(t->kind) c
), members AS (
    SELECT cid,tid,kind,c,pos,m,(ids->>((t->>'name')||'.'||coalesce(m->>'column',m#>>'{}')))::uuid AS fid
    FROM components,jsonb_array_elements(c->'columns') WITH ORDINALITY AS x(m,pos)
), new_keys AS (
    INSERT INTO catalog.keys SELECT cid,tid,c->>'name',c->>'kind' FROM components WHERE kind='keys'
), key_parts AS (
    INSERT INTO catalog.key_columns SELECT cid,tid,fid,pos FROM members WHERE kind='keys'
), new_indexes AS (
    INSERT INTO catalog.indexes SELECT cid,tid,c->>'name' FROM components WHERE kind='indexes'
), index_parts AS (
    INSERT INTO catalog.index_columns SELECT cid,tid,fid,pos,m->>'direction' FROM members WHERE kind='indexes'
), links AS (
    INSERT INTO catalog.relationships SELECT cid,$2::text::uuid,c->>'name',tid,
        (ids->>(c->>'target_table'))::uuid,(ids->>((c->>'target_table')||':'||(c->>'target_key')))::uuid
        FROM components WHERE kind='relationships' RETURNING id,target_key_id
), mappings AS (
    INSERT INTO catalog.relationship_columns SELECT cid,pos,tid,fid,target_key_id
        FROM members JOIN links ON id=cid
), checks AS (
    INSERT INTO catalog.constraints SELECT cid,tid,c->>'name',c FROM components WHERE kind='checks'
), dependencies AS (
    INSERT INTO catalog.constraint_columns SELECT cid,tid,(ids->>((t->>'name')||'.'||(c->>'column')))::uuid
        FROM components WHERE kind='checks'
)
UPDATE catalog.objects SET retired_at=clock_timestamp()
WHERE id IN (SELECT subject_id FROM catalog.schema_changes WHERE schema_version_id=$3::text::uuid
    AND operation IN ('retire_table','retire_column'));
