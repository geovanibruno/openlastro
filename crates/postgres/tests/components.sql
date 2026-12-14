-- Run inside a rolled-back transaction with one active system.
DO $$
DECLARE
    sys uuid := (SELECT id FROM catalog.systems WHERE status='active' LIMIT 1);
    a uuid := gen_random_uuid();
    b uuid := gen_random_uuid();
    a1 uuid := gen_random_uuid();
    a2 uuid := gen_random_uuid();
    b1 uuid := gen_random_uuid();
    b2 uuid := gen_random_uuid();
    pk uuid := gen_random_uuid();
    fk uuid := gen_random_uuid();
    ix uuid := gen_random_uuid();
    ver uuid := gen_random_uuid();
    actor uuid := (SELECT id FROM catalog.clients LIMIT 1);
BEGIN
    INSERT INTO catalog.objects(id,kind,parent_id) VALUES
        (a,'table',sys),(b,'table',sys),(a1,'column',a),(a2,'column',a),(b1,'column',b),(b2,'column',b);
    INSERT INTO catalog.tables(id,system_id,name) VALUES (a,sys,'parents'),(b,sys,'children');
    INSERT INTO catalog.columns(id,table_id,name,data_type,nullable,position) VALUES
        (a1,a,'code','text',false,1),(a2,a,'number','integer',false,2),
        (b1,b,'parent_code','text',false,1),(b2,b,'parent_number','integer',false,2);
    INSERT INTO catalog.keys VALUES (pk,a,'parent_key','primary');
    INSERT INTO catalog.key_columns VALUES (pk,a,a1,1),(pk,a,a2,2);
    INSERT INTO catalog.relationships VALUES (fk,sys,'parent',b,a,pk);
    INSERT INTO catalog.relationship_columns VALUES (fk,1,b,b1,pk),(fk,2,b,b2,pk);
    INSERT INTO catalog.indexes VALUES (ix,b,'by_parent');
    INSERT INTO catalog.index_columns VALUES (ix,b,b1,1,'ASC'),(ix,b,b2,2,'DESC');
    SET CONSTRAINTS ALL IMMEDIATE;
    BEGIN
        UPDATE catalog.index_columns SET column_id=a1 WHERE index_id=ix AND position=1;
        RAISE EXCEPTION 'accepted foreign index column';
    EXCEPTION WHEN foreign_key_violation THEN NULL; END;
    BEGIN
        DELETE FROM catalog.relationship_columns WHERE relationship_id=fk AND position=2;
        RAISE EXCEPTION 'accepted incomplete relationship';
    EXCEPTION WHEN check_violation THEN NULL; END;
    BEGIN
        UPDATE catalog.columns SET data_type='text' WHERE id=b2;
        RAISE EXCEPTION 'accepted mismatched target';
    EXCEPTION WHEN check_violation THEN NULL; END;
    BEGIN
        UPDATE catalog.columns SET nullable=true WHERE id=a1;
        RAISE EXCEPTION 'accepted nullable primary field';
    EXCEPTION WHEN check_violation THEN NULL; END;
    BEGIN
        UPDATE catalog.index_columns SET position=3 WHERE index_id=ix AND position=2;
        RAISE EXCEPTION 'accepted ordinal gap';
    EXCEPTION WHEN check_violation THEN NULL; END;
    BEGIN
        UPDATE catalog.objects SET retired_at=now() WHERE id=a;
        RAISE EXCEPTION 'retired referenced table';
    EXCEPTION WHEN check_violation THEN NULL; END;
    BEGIN
        UPDATE catalog.objects SET retired_at=now() WHERE id=b1;
        RAISE EXCEPTION 'retired required field';
    EXCEPTION WHEN check_violation THEN NULL; END;
    INSERT INTO catalog.schema_versions(id,system_id,version,definition,checksum,created_by)
        VALUES (ver,sys,1,'{}',repeat('a',64),actor);
    INSERT INTO catalog.schema_changes VALUES (ver,1,'create_table',a,'{}');
    BEGIN
        UPDATE catalog.systems SET current_version_id=ver WHERE id=sys;
        RAISE EXCEPTION 'unapplied head';
    EXCEPTION WHEN check_violation THEN NULL; END;
    UPDATE catalog.schema_versions SET status='applying' WHERE id=ver;
    UPDATE catalog.schema_versions SET status='applied',applied_at=now() WHERE id=ver;
    UPDATE catalog.systems SET current_version_id=ver WHERE id=sys;
    BEGIN
        UPDATE catalog.schema_versions SET definition='{"mutated":true}' WHERE id=ver;
        RAISE EXCEPTION 'mutable applied snapshot';
    EXCEPTION WHEN check_violation THEN NULL; END;
    BEGIN
        INSERT INTO catalog.schema_changes VALUES (ver,2,'create_table',b,'{}');
        RAISE EXCEPTION 'mutable change log';
    EXCEPTION WHEN check_violation THEN NULL; END;
END
$$;
