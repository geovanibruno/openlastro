CREATE SCHEMA openlastro;

CREATE TABLE openlastro.schema_deployments (
    id uuid PRIMARY KEY,
    schema_version_id uuid NOT NULL UNIQUE,
    checksum text NOT NULL CHECK (checksum <> ''),
    applied_at timestamptz NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE openlastro.database_identity (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    installation_id uuid NOT NULL,
    system_id uuid NOT NULL,
    database_id uuid NOT NULL,
    head_id uuid REFERENCES openlastro.schema_deployments (id)
);
