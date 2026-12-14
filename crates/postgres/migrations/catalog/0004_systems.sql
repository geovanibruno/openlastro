ALTER TABLE catalog.objects
    DROP CONSTRAINT objects_kind_check,
    DROP CONSTRAINT objects_parent_id_check,
    ADD CHECK (kind IN ('installation','system','database')),
    ADD CHECK ((kind='installation') = (parent_id IS NULL)),
    ADD UNIQUE (id,kind,parent_id);

CREATE TABLE catalog.systems (
    id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('system'::text) STORED,
    installation_id uuid NOT NULL REFERENCES catalog.installations(id),
    name text NOT NULL CHECK (name ~ '^[a-z][a-z0-9_]{0,62}$' AND name !~ '(__|_$)'),
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','active')),
    UNIQUE (installation_id,name),
    FOREIGN KEY (id,kind,installation_id) REFERENCES catalog.objects(id,kind,parent_id)
);

CREATE TABLE catalog.databases (
    id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('database'::text) STORED,
    system_id uuid NOT NULL UNIQUE REFERENCES catalog.systems(id),
    connection_ref text NOT NULL UNIQUE CHECK (connection_ref <> ''),
    FOREIGN KEY (id,kind,system_id) REFERENCES catalog.objects(id,kind,parent_id)
);

CREATE TRIGGER immutable_scope BEFORE UPDATE OF kind,parent_id ON catalog.objects
FOR EACH ROW EXECUTE FUNCTION catalog.reject_identity_change();

CREATE FUNCTION catalog.check_resource() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE target uuid;
BEGIN
    IF TG_OP = 'INSERT' THEN target := NEW.id; ELSE target := OLD.id; END IF;
    IF EXISTS (SELECT FROM catalog.objects o WHERE o.id=target AND NOT (
        EXISTS (SELECT FROM catalog.installations WHERE id=target)
        OR EXISTS (SELECT FROM catalog.systems WHERE id=target)
        OR EXISTS (SELECT FROM catalog.databases WHERE id=target)
    )) THEN
        RAISE EXCEPTION 'missing resource subtype' USING ERRCODE='23503';
    END IF;
    RETURN NULL;
END
$$;

DROP TRIGGER require_installation ON catalog.objects;
CREATE CONSTRAINT TRIGGER require_resource AFTER INSERT ON catalog.objects
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION catalog.check_resource();
CREATE CONSTRAINT TRIGGER retain_system AFTER DELETE OR UPDATE ON catalog.systems
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION catalog.check_resource();
CREATE CONSTRAINT TRIGGER retain_database AFTER DELETE OR UPDATE ON catalog.databases
DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION catalog.check_resource();

-- Even pending systems reserve a stable destination identity before external I/O.
ALTER TABLE catalog.systems ADD FOREIGN KEY (id) REFERENCES catalog.databases(system_id)
    DEFERRABLE INITIALLY DEFERRED;

WITH added AS (
    INSERT INTO catalog.actions(code) VALUES ('manage_system'), ('discover_system') RETURNING id
)
INSERT INTO catalog.action_targets SELECT id,'system' FROM added;
