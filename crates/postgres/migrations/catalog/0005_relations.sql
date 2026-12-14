ALTER TABLE catalog.objects DROP CONSTRAINT objects_kind_check,
    ADD CHECK (kind IN ('installation','system','database','table','column'));

CREATE TABLE catalog.tables (
    id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('table'::text) STORED,
    system_id uuid NOT NULL REFERENCES catalog.systems(id),
    name text NOT NULL CHECK (name ~ '^[a-z][a-z0-9_]{0,62}$' AND name !~ '(__|_$)'),
    UNIQUE(system_id,id), UNIQUE(system_id,name),
    FOREIGN KEY(id,kind,system_id) REFERENCES catalog.objects(id,kind,parent_id)
);
CREATE TABLE catalog.columns (
    id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('column'::text) STORED,
    table_id uuid NOT NULL REFERENCES catalog.tables(id),
    name text NOT NULL CHECK (name ~ '^[a-z][a-z0-9_]{0,62}$' AND name !~ '(__|_$)'),
    data_type text NOT NULL CHECK (data_type IN ('text','boolean','integer','bigint','decimal','uuid','date','time','timestamp','json')),
    precision_value integer,
    scale_value integer,
    nullable boolean NOT NULL,
    position integer NOT NULL CHECK (position>0),
    CHECK (CASE WHEN data_type='decimal' THEN precision_value IS NOT NULL AND scale_value IS NOT NULL
        AND precision_value BETWEEN 1 AND 1000 AND scale_value BETWEEN 0 AND precision_value
        ELSE precision_value IS NULL AND scale_value IS NULL END),
    UNIQUE(table_id,id), UNIQUE(table_id,name), UNIQUE(table_id,position),
    FOREIGN KEY(id,kind,table_id) REFERENCES catalog.objects(id,kind,parent_id)
);

CREATE OR REPLACE FUNCTION catalog.check_resource() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE target uuid;
BEGIN
    IF TG_OP = 'INSERT' THEN target := NEW.id; ELSE target := OLD.id; END IF;
    IF EXISTS (SELECT FROM catalog.objects WHERE id=target)
       AND NOT EXISTS (SELECT FROM catalog.installations WHERE id=target)
       AND NOT EXISTS (SELECT FROM catalog.systems WHERE id=target)
       AND NOT EXISTS (SELECT FROM catalog.databases WHERE id=target)
       AND NOT EXISTS (SELECT FROM catalog.tables WHERE id=target)
       AND NOT EXISTS (SELECT FROM catalog.columns WHERE id=target) THEN
        RAISE EXCEPTION 'missing resource subtype' USING ERRCODE='23503';
    END IF;
    RETURN NULL;
END
$$;
CREATE CONSTRAINT TRIGGER retain_table AFTER DELETE OR UPDATE ON catalog.tables
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION catalog.check_resource();
CREATE CONSTRAINT TRIGGER retain_column AFTER DELETE OR UPDATE ON catalog.columns
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION catalog.check_resource();

CREATE TABLE catalog.keys (
    id uuid PRIMARY KEY,
    table_id uuid NOT NULL REFERENCES catalog.tables(id),
    name text NOT NULL,
    kind text NOT NULL CHECK(kind IN ('primary','unique')),
    UNIQUE(table_id,id), UNIQUE(table_id,name)
);
CREATE UNIQUE INDEX primary_per_table ON catalog.keys(table_id) WHERE kind='primary';
CREATE TABLE catalog.key_columns (
    key_id uuid NOT NULL,
    table_id uuid NOT NULL,
    column_id uuid NOT NULL,
    position integer CHECK(position>0),
    PRIMARY KEY(key_id,position), UNIQUE(key_id,column_id),
    FOREIGN KEY(table_id,key_id) REFERENCES catalog.keys(table_id,id),
    FOREIGN KEY(table_id,column_id) REFERENCES catalog.columns(table_id,id)
);
CREATE TABLE catalog.relationships (
    id uuid PRIMARY KEY,
    system_id uuid NOT NULL,
    name text NOT NULL,
    source_table_id uuid NOT NULL,
    target_table_id uuid NOT NULL,
    target_key_id uuid NOT NULL,
    UNIQUE(source_table_id,name), UNIQUE(id,source_table_id,target_key_id),
    FOREIGN KEY(system_id,source_table_id) REFERENCES catalog.tables(system_id,id),
    FOREIGN KEY(system_id,target_table_id) REFERENCES catalog.tables(system_id,id),
    FOREIGN KEY(target_table_id,target_key_id) REFERENCES catalog.keys(table_id,id)
);
CREATE TABLE catalog.relationship_columns (
    relationship_id uuid,
    position integer,
    source_table_id uuid NOT NULL,
    source_column_id uuid NOT NULL,
    target_key_id uuid NOT NULL,
    PRIMARY KEY(relationship_id,position), UNIQUE(relationship_id,source_column_id),
    FOREIGN KEY(relationship_id,source_table_id,target_key_id)
        REFERENCES catalog.relationships(id,source_table_id,target_key_id),
    FOREIGN KEY(source_table_id,source_column_id) REFERENCES catalog.columns(table_id,id),
    FOREIGN KEY(target_key_id,position) REFERENCES catalog.key_columns(key_id,position)
);
CREATE TABLE catalog.indexes (
    id uuid PRIMARY KEY,
    table_id uuid NOT NULL REFERENCES catalog.tables(id),
    name text NOT NULL,
    UNIQUE(table_id,id), UNIQUE(table_id,name)
);
CREATE TABLE catalog.index_columns (
    index_id uuid,
    table_id uuid NOT NULL,
    column_id uuid NOT NULL,
    position integer CHECK(position>0),
    direction text NOT NULL DEFAULT 'ASC' CHECK(direction IN ('ASC','DESC')),
    PRIMARY KEY(index_id,position), UNIQUE(index_id,column_id),
    FOREIGN KEY(table_id,index_id) REFERENCES catalog.indexes(table_id,id),
    FOREIGN KEY(table_id,column_id) REFERENCES catalog.columns(table_id,id)
);
CREATE TABLE catalog.constraints (
    id uuid PRIMARY KEY,
    table_id uuid NOT NULL REFERENCES catalog.tables(id),
    name text NOT NULL,
    expression jsonb NOT NULL CHECK(jsonb_typeof(expression)='object'),
    UNIQUE(table_id,id), UNIQUE(table_id,name)
);
CREATE TABLE catalog.constraint_columns (
    constraint_id uuid,
    table_id uuid NOT NULL,
    column_id uuid,
    PRIMARY KEY(constraint_id,column_id),
    FOREIGN KEY(table_id,constraint_id) REFERENCES catalog.constraints(table_id,id),
    FOREIGN KEY(table_id,column_id) REFERENCES catalog.columns(table_id,id)
);

-- Validate final state, including changes to the referenced key or column type.
CREATE FUNCTION catalog.check_components() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    IF EXISTS (
        SELECT FROM catalog.keys k LEFT JOIN catalog.key_columns m ON m.key_id=k.id
        LEFT JOIN catalog.columns c ON c.id=m.column_id
        GROUP BY k.id HAVING count(m.position)=0 OR max(m.position)<>count(m.position)
            OR (k.kind='primary' AND bool_or(c.nullable))
    ) OR EXISTS (
        SELECT FROM catalog.indexes i LEFT JOIN catalog.index_columns m ON m.index_id=i.id
        GROUP BY i.id HAVING count(m.position)=0 OR max(m.position)<>count(m.position)
    ) OR EXISTS (
        SELECT FROM catalog.relationships r JOIN catalog.key_columns k ON k.key_id=r.target_key_id
        LEFT JOIN catalog.relationship_columns m ON m.relationship_id=r.id AND m.position=k.position
        JOIN catalog.columns t ON t.id=k.column_id
        LEFT JOIN catalog.columns s ON s.id=m.source_column_id
        WHERE s.id IS NULL OR (s.data_type,s.precision_value,s.scale_value)
            IS DISTINCT FROM (t.data_type,t.precision_value,t.scale_value)
    ) OR EXISTS (
        SELECT FROM catalog.constraints c WHERE NOT EXISTS
            (SELECT FROM catalog.constraint_columns m WHERE m.constraint_id=c.id)
    ) THEN
        RAISE EXCEPTION 'invalid relational components' USING ERRCODE='23514';
    END IF;
    RETURN NULL;
END
$$;

DO $$
DECLARE relation_name text;
BEGIN
    FOREACH relation_name IN ARRAY ARRAY['keys','key_columns','indexes','index_columns',
        'relationships','relationship_columns','columns','constraints','constraint_columns']
    LOOP
        EXECUTE format('CREATE CONSTRAINT TRIGGER validate_components AFTER INSERT OR UPDATE OR DELETE
            ON catalog.%I DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
            EXECUTE FUNCTION catalog.check_components()',relation_name);
    END LOOP;
END
$$;
