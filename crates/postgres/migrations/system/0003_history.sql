CREATE TABLE openlastro.audit_events (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    request_id uuid NOT NULL,
    transaction_id uuid NOT NULL,
    client_id uuid NOT NULL,
    credential_id uuid NOT NULL,
    table_id uuid NOT NULL,
    record_id uuid,
    action text NOT NULL,
    outcome text NOT NULL DEFAULT 'success' CHECK(outcome='success'),
    occurred_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX events_by_request ON openlastro.audit_events(request_id);
CREATE INDEX events_by_client ON openlastro.audit_events(client_id,occurred_at);

CREATE TABLE openlastro.record_history (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    audit_event_id uuid NOT NULL UNIQUE REFERENCES openlastro.audit_events(id),
    table_id uuid NOT NULL,
    record_id uuid NOT NULL,
    schema_version_id uuid NOT NULL REFERENCES openlastro.schema_deployments(schema_version_id),
    operation text NOT NULL CHECK(operation IN ('insert','update','delete')),
    before_data jsonb,
    after_data jsonb,
    occurred_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK ((before_data IS NULL)=(operation='insert')),
    CHECK ((after_data IS NULL)=(operation='delete')),
    CHECK (jsonb_typeof(before_data)='object' AND jsonb_typeof(after_data)='object')
);
CREATE INDEX history_by_record ON openlastro.record_history(table_id,record_id,id);

CREATE TABLE openlastro.idempotency_keys (
    client_id uuid,
    operation text,
    key text CHECK(length(key) BETWEEN 1 AND 128),
    input_hash text NOT NULL,
    receipt jsonb NOT NULL,
    PRIMARY KEY(client_id,operation,key)
);

CREATE TABLE openlastro.query_cursors (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    client_id uuid NOT NULL,
    query_hash text NOT NULL,
    position bigint NOT NULL CHECK(position>0),
    expires_at timestamptz NOT NULL DEFAULT now()+interval '15 minutes'
);
