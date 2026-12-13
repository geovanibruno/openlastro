CREATE SCHEMA catalog;

-- Only bootstrap subtypes are available until the system and group migrations.
CREATE TABLE catalog.objects (
    id uuid PRIMARY KEY,
    kind text NOT NULL CHECK (kind = 'installation'),
    parent_id uuid REFERENCES catalog.objects (id) CHECK (parent_id IS NULL),
    retired_at timestamptz,
    UNIQUE (id, kind)
);

CREATE TABLE catalog.installations (
    id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('installation'::text) STORED,
    singleton boolean NOT NULL DEFAULT true UNIQUE CHECK (singleton),
    name text NOT NULL CHECK (btrim(name) <> ''),
    format_version integer NOT NULL CHECK (format_version > 0),
    FOREIGN KEY (id, kind) REFERENCES catalog.objects (id, kind)
);

CREATE TABLE catalog.principals (
    id uuid PRIMARY KEY,
    kind text NOT NULL CHECK (kind = 'client'),
    status text NOT NULL CHECK (status IN ('active', 'disabled')),
    UNIQUE (id, kind)
);

CREATE TABLE catalog.clients (
    id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('client'::text) STORED,
    name text NOT NULL UNIQUE CHECK (btrim(name) <> ''),
    description text,
    FOREIGN KEY (id, kind) REFERENCES catalog.principals (id, kind)
);

CREATE FUNCTION catalog.reject_identity_change() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'immutable registry identity' USING ERRCODE = '23514';
END
$$;

CREATE TRIGGER immutable_object_id BEFORE UPDATE OF id ON catalog.objects
FOR EACH ROW WHEN (NEW.id IS DISTINCT FROM OLD.id)
EXECUTE FUNCTION catalog.reject_identity_change();

CREATE TRIGGER immutable_principal_id BEFORE UPDATE OF id ON catalog.principals
FOR EACH ROW WHEN (NEW.id IS DISTINCT FROM OLD.id)
EXECUTE FUNCTION catalog.reject_identity_change();

-- Validate the final transaction state regardless of which side changed.
CREATE FUNCTION catalog.check_bootstrap_subtype() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    target uuid;
BEGIN
    IF TG_OP = 'INSERT' THEN
        target := NEW.id;
    ELSE
        target := OLD.id;
    END IF;

    IF TG_TABLE_NAME IN ('objects', 'installations') THEN
        IF EXISTS (SELECT FROM catalog.objects WHERE id = target)
           AND NOT EXISTS (SELECT FROM catalog.installations WHERE id = target) THEN
            RAISE EXCEPTION 'missing installation' USING ERRCODE = '23503';
        END IF;
    ELSE
        IF EXISTS (SELECT FROM catalog.principals WHERE id = target)
           AND NOT EXISTS (SELECT FROM catalog.clients WHERE id = target) THEN
            RAISE EXCEPTION 'missing client' USING ERRCODE = '23503';
        END IF;
    END IF;
    RETURN NULL;
END
$$;

CREATE CONSTRAINT TRIGGER require_installation
AFTER INSERT ON catalog.objects DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION catalog.check_bootstrap_subtype();

CREATE CONSTRAINT TRIGGER retain_installation
AFTER DELETE OR UPDATE ON catalog.installations DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION catalog.check_bootstrap_subtype();

CREATE CONSTRAINT TRIGGER require_client
AFTER INSERT ON catalog.principals DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION catalog.check_bootstrap_subtype();

CREATE CONSTRAINT TRIGGER retain_client
AFTER DELETE OR UPDATE ON catalog.clients DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION catalog.check_bootstrap_subtype();
