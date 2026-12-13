CREATE TABLE catalog.migrations (
    version integer PRIMARY KEY CHECK (version > 0),
    checksum bytea NOT NULL CHECK (length(checksum) = 32),
    applied_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE catalog.credentials (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    client_id uuid NOT NULL REFERENCES catalog.clients(id),
    public_prefix text UNIQUE NOT NULL,
    secret_hash bytea UNIQUE NOT NULL CHECK (length(secret_hash) = 32),
    expires_at timestamptz,
    revoked_at timestamptz,
    UNIQUE (client_id, id)
);

CREATE TABLE catalog.actions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    code text UNIQUE NOT NULL
);
CREATE TABLE catalog.action_targets (
    action_id uuid REFERENCES catalog.actions(id),
    object_kind text,
    PRIMARY KEY (action_id, object_kind)
);
CREATE TABLE catalog.permissions (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    principal_id uuid NOT NULL REFERENCES catalog.principals(id),
    action_id uuid NOT NULL,
    object_id uuid NOT NULL,
    object_kind text NOT NULL,
    grantable boolean NOT NULL DEFAULT false,
    granted_by uuid NOT NULL REFERENCES catalog.clients(id),
    granted_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz,
    revoked_at timestamptz,
    FOREIGN KEY (action_id, object_kind) REFERENCES catalog.action_targets(action_id, object_kind),
    FOREIGN KEY (object_id, object_kind) REFERENCES catalog.objects(id, kind)
);
CREATE UNIQUE INDEX live_permissions ON catalog.permissions(principal_id, action_id, object_id)
    WHERE revoked_at IS NULL;
CREATE INDEX permissions_by_object ON catalog.permissions(object_id);

CREATE SCHEMA audit;
CREATE TABLE audit.audit_events (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    request_id uuid NOT NULL DEFAULT gen_random_uuid(),
    client_id uuid REFERENCES catalog.clients(id),
    credential_id uuid,
    object_id uuid REFERENCES catalog.objects(id),
    action text NOT NULL,
    outcome text NOT NULL CHECK (outcome IN ('success','denied','failed')),
    occurred_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (credential_id IS NULL OR client_id IS NOT NULL),
    FOREIGN KEY (client_id, credential_id) REFERENCES catalog.credentials(client_id, id)
);
CREATE INDEX events_by_request ON audit.audit_events(request_id);
CREATE INDEX events_by_client ON audit.audit_events(client_id, occurred_at);

WITH added AS (
    INSERT INTO catalog.actions(code) VALUES ('administer') RETURNING id
)
INSERT INTO catalog.action_targets SELECT id, 'installation' FROM added;
