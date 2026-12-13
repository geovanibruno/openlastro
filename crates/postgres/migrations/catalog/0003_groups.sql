ALTER TABLE catalog.principals DROP CONSTRAINT principals_kind_check,
    ADD CHECK (kind IN ('client', 'group'));

CREATE TABLE catalog.client_groups (
    id uuid PRIMARY KEY,
    kind text GENERATED ALWAYS AS ('group'::text) STORED,
    name text NOT NULL UNIQUE CHECK (btrim(name) <> ''),
    FOREIGN KEY (id,kind) REFERENCES catalog.principals(id,kind)
);
CREATE TABLE catalog.group_memberships (
    group_id uuid REFERENCES catalog.client_groups(id),
    client_id uuid REFERENCES catalog.clients(id),
    granted_at timestamptz NOT NULL DEFAULT now(),
    granted_by uuid NOT NULL REFERENCES catalog.clients(id),
    PRIMARY KEY (group_id, client_id)
);
CREATE INDEX memberships_by_client ON catalog.group_memberships(client_id);

CREATE FUNCTION catalog.check_principal() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    target uuid;
BEGIN
    IF TG_OP = 'INSERT' THEN
        target := NEW.id;
    ELSE
        target := OLD.id;
    END IF;
    IF EXISTS (SELECT FROM catalog.principals WHERE id = target)
       AND NOT EXISTS (SELECT FROM catalog.clients WHERE id = target)
       AND NOT EXISTS (SELECT FROM catalog.client_groups WHERE id = target) THEN
        RAISE EXCEPTION 'missing principal subtype' USING ERRCODE = '23503';
    END IF;
    RETURN NULL;
END
$$;

DROP TRIGGER require_client ON catalog.principals;
DROP TRIGGER retain_client ON catalog.clients;
CREATE CONSTRAINT TRIGGER require_principal_subtype
AFTER INSERT ON catalog.principals DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION catalog.check_principal();
CREATE CONSTRAINT TRIGGER retain_client
AFTER DELETE OR UPDATE ON catalog.clients DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION catalog.check_principal();
CREATE CONSTRAINT TRIGGER retain_group
AFTER DELETE OR UPDATE ON catalog.client_groups DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION catalog.check_principal();

CREATE VIEW catalog.effective_permissions AS
WITH beneficiaries AS (
    SELECT id AS client_id, id AS principal_id FROM catalog.clients
    UNION ALL
    SELECT client_id, group_id FROM catalog.group_memberships
)
SELECT b.client_id, b.principal_id, p.id AS permission_id, p.object_id,
       p.object_kind, a.code, p.grantable
FROM beneficiaries b
JOIN catalog.principals c ON c.id = b.client_id AND c.status = 'active'
JOIN catalog.principals g ON g.id = b.principal_id AND g.status = 'active'
JOIN catalog.permissions p ON p.principal_id = g.id
JOIN catalog.actions a ON a.id = p.action_id
JOIN catalog.objects o ON o.id = p.object_id AND o.retired_at IS NULL
WHERE p.revoked_at IS NULL AND (p.expires_at IS NULL OR p.expires_at > statement_timestamp());
