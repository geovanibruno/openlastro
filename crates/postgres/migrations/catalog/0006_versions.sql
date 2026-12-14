CREATE TABLE catalog.schema_versions (
    id uuid PRIMARY KEY,
    system_id uuid NOT NULL REFERENCES catalog.systems(id),
    version bigint NOT NULL CHECK(version>0),
    parent_id uuid,
    status text NOT NULL DEFAULT 'planned' CHECK(status IN ('planned','applying','applied','stale')),
    definition jsonb NOT NULL CHECK(jsonb_typeof(definition)='object'),
    checksum text NOT NULL CHECK(checksum ~ '^[0-9a-f]{64}$'),
    created_by uuid NOT NULL REFERENCES catalog.clients(id),
    applied_at timestamptz,
    UNIQUE(system_id,id),
    FOREIGN KEY(system_id,parent_id) REFERENCES catalog.schema_versions(system_id,id),
    CHECK ((version=1)=(parent_id IS NULL)),
    CHECK ((status='applied')=(applied_at IS NOT NULL))
);
CREATE UNIQUE INDEX published_versions ON catalog.schema_versions(system_id,version)
    WHERE status='applied';
CREATE UNIQUE INDEX applying_versions ON catalog.schema_versions(system_id)
    WHERE status='applying';

ALTER TABLE catalog.systems ADD COLUMN current_version_id uuid,
    ADD FOREIGN KEY(id,current_version_id) REFERENCES catalog.schema_versions(system_id,id);

CREATE TABLE catalog.schema_changes (
    schema_version_id uuid REFERENCES catalog.schema_versions(id),
    sequence integer CHECK(sequence>0),
    operation text NOT NULL CHECK(operation IN ('create_table','retire_table','retire_column')),
    subject_id uuid NOT NULL,
    definition jsonb NOT NULL,
    PRIMARY KEY(schema_version_id,sequence)
);
ALTER TABLE catalog.databases ADD UNIQUE(system_id,id);
CREATE TABLE catalog.schema_deployments (
    id uuid PRIMARY KEY,
    system_id uuid NOT NULL,
    schema_version_id uuid NOT NULL UNIQUE,
    database_id uuid NOT NULL,
    applied_by uuid NOT NULL REFERENCES catalog.clients(id),
    started_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    finished_at timestamptz,
    FOREIGN KEY(system_id,schema_version_id) REFERENCES catalog.schema_versions(system_id,id),
    FOREIGN KEY(system_id,database_id) REFERENCES catalog.databases(system_id,id)
);

CREATE FUNCTION catalog.check_version() RETURNS trigger
LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN
    IF TG_OP='UPDATE' AND (OLD.status='applied'
        OR NOT ((OLD.status='planned' AND NEW.status IN ('applying','stale'))
            OR (OLD.status='applying' AND NEW.status='applied'))) THEN
        RAISE EXCEPTION 'invalid version transition' USING ERRCODE='23514';
    END IF;
    IF NEW.parent_id IS NOT NULL AND NOT EXISTS (
        SELECT FROM catalog.schema_versions WHERE id=NEW.parent_id
        AND system_id=NEW.system_id AND version=NEW.version-1 AND status='applied'
    ) THEN
        RAISE EXCEPTION 'invalid parent' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER version_order BEFORE INSERT OR UPDATE ON catalog.schema_versions
FOR EACH ROW EXECUTE FUNCTION catalog.check_version();
CREATE TRIGGER immutable_definition BEFORE UPDATE OF id,system_id,version,parent_id,definition,checksum,created_by
    OR DELETE ON catalog.schema_versions FOR EACH ROW EXECUTE FUNCTION catalog.reject_identity_change();
CREATE TRIGGER immutable_change BEFORE UPDATE OR DELETE ON catalog.schema_changes
FOR EACH ROW EXECUTE FUNCTION catalog.reject_identity_change();

CREATE FUNCTION catalog.guard_change() RETURNS trigger
LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM catalog.schema_versions WHERE id=NEW.schema_version_id
        AND status='planned' FOR SHARE) THEN
        RAISE EXCEPTION 'closed change set' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER guard_change BEFORE INSERT ON catalog.schema_changes
FOR EACH ROW EXECUTE FUNCTION catalog.guard_change();

CREATE FUNCTION catalog.check_head() RETURNS trigger
LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM catalog.schema_versions WHERE id=NEW.current_version_id
        AND system_id=NEW.id AND status='applied' AND parent_id IS NOT DISTINCT FROM OLD.current_version_id) THEN
        RAISE EXCEPTION 'invalid head' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER advance_head BEFORE UPDATE OF current_version_id ON catalog.systems
FOR EACH ROW EXECUTE FUNCTION catalog.check_head();

CREATE FUNCTION catalog.check_retirement() RETURNS trigger
LANGUAGE plpgsql SET search_path=pg_catalog AS $$
BEGIN
    IF OLD.retired_at IS NOT NULL OR NEW.kind NOT IN ('column','table') OR NEW.retired_at IS NULL THEN
        RAISE EXCEPTION 'unsupported lifecycle change' USING ERRCODE='23514';
    END IF;
    IF NEW.kind='column' AND (
        EXISTS (SELECT FROM catalog.columns WHERE id=NEW.id AND NOT nullable)
        OR EXISTS (SELECT FROM catalog.key_columns WHERE column_id=NEW.id)
        OR EXISTS (SELECT FROM catalog.index_columns WHERE column_id=NEW.id)
        OR EXISTS (SELECT FROM catalog.relationship_columns WHERE source_column_id=NEW.id)
        OR EXISTS (SELECT FROM catalog.constraint_columns WHERE column_id=NEW.id)
    ) OR NEW.kind='table' AND EXISTS (
        SELECT FROM catalog.relationships WHERE target_table_id=NEW.id OR source_table_id=NEW.id
    ) THEN
        RAISE EXCEPTION 'unsafe retirement' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER retire_resource BEFORE UPDATE OF retired_at ON catalog.objects
FOR EACH ROW EXECUTE FUNCTION catalog.check_retirement();
