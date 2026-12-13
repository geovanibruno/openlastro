\set ON_ERROR_STOP on
BEGIN;
\ir ../migrations/system/0001_identity.sql

INSERT INTO openlastro.database_identity (installation_id, system_id, database_id)
VALUES (gen_random_uuid(), gen_random_uuid(), gen_random_uuid());

DO $$
BEGIN
    BEGIN
        INSERT INTO openlastro.database_identity (installation_id, system_id, database_id)
        VALUES (gen_random_uuid(), gen_random_uuid(), gen_random_uuid());
        RAISE EXCEPTION 'accepted a second claim';
    EXCEPTION WHEN unique_violation THEN NULL;
    END;
    BEGIN
        UPDATE openlastro.database_identity SET singleton = false;
        RAISE EXCEPTION 'accepted an alternate singleton key';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
    BEGIN
        UPDATE openlastro.database_identity SET head_id = gen_random_uuid();
        RAISE EXCEPTION 'accepted an unknown head';
    EXCEPTION WHEN foreign_key_violation THEN NULL;
    END;
END $$;

WITH marker AS (
    INSERT INTO openlastro.schema_deployments (id, schema_version_id, checksum)
    VALUES (gen_random_uuid(), gen_random_uuid(), 'synthetic') RETURNING id
)
UPDATE openlastro.database_identity SET head_id = (SELECT id FROM marker);

ROLLBACK;
DO $$
BEGIN
    IF to_regnamespace('openlastro') IS NOT NULL THEN
        RAISE EXCEPTION 'migration survived rollback';
    END IF;
END $$;
