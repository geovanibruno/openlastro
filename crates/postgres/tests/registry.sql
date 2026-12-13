\set ON_ERROR_STOP on
BEGIN;
\ir ../migrations/catalog/0001_registry.sql

WITH root AS (
    INSERT INTO catalog.objects (id, kind)
    VALUES (gen_random_uuid(), 'installation') RETURNING id
)
INSERT INTO catalog.installations (id, name, format_version)
SELECT id, 'Synthetic installation', 1 FROM root;

WITH actor AS (
    INSERT INTO catalog.principals (id, kind, status)
    VALUES (gen_random_uuid(), 'client', 'active') RETURNING id
)
INSERT INTO catalog.clients (id, name) SELECT id, 'bootstrap' FROM actor;

SET CONSTRAINTS ALL IMMEDIATE;
DO $$
BEGIN
    BEGIN
        INSERT INTO catalog.objects (id, kind, parent_id)
        SELECT gen_random_uuid(), 'installation', id FROM catalog.installations;
        RAISE EXCEPTION 'accepted a nested installation';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
    BEGIN
        INSERT INTO catalog.principals (id, kind, status)
        VALUES (gen_random_uuid(), 'client', 'active');
        RAISE EXCEPTION 'accepted an orphan principal';
    EXCEPTION WHEN foreign_key_violation THEN NULL;
    END;
    BEGIN
        UPDATE catalog.principals SET id = gen_random_uuid();
        RAISE EXCEPTION 'accepted a changed identity';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
    BEGIN
        DELETE FROM catalog.clients;
        RAISE EXCEPTION 'accepted an orphaned client identity';
    EXCEPTION WHEN foreign_key_violation THEN NULL;
    END;
    BEGIN
        SET CONSTRAINTS ALL DEFERRED;
        WITH root AS (
            INSERT INTO catalog.objects (id, kind)
            VALUES (gen_random_uuid(), 'installation') RETURNING id
        )
        INSERT INTO catalog.installations (id, name, format_version)
        SELECT id, 'duplicate', 1 FROM root;
        RAISE EXCEPTION 'accepted a second installation';
    EXCEPTION WHEN unique_violation THEN NULL;
    END;
    IF (SELECT count(*) FROM catalog.objects) <> 1
       OR (SELECT count(*) FROM catalog.clients) <> 1 THEN
        RAISE EXCEPTION 'failed operation changed the registry';
    END IF;
END
$$;
ROLLBACK;
