\set ON_ERROR_STOP on
BEGIN;
GRANT USAGE ON SCHEMA catalog, audit TO :"runtime";
GRANT SELECT ON catalog.credentials, catalog.principals, catalog.effective_permissions TO :"runtime";
GRANT INSERT ON catalog.credentials, audit.audit_events TO :"runtime";
GRANT UPDATE (revoked_at) ON catalog.credentials TO :"runtime";
-- PostgreSQL requires an update privilege for SELECT FOR SHARE.
GRANT UPDATE (id) ON catalog.principals TO :"runtime";
GRANT SELECT ON catalog.objects, catalog.installations, catalog.actions,
    catalog.systems, catalog.databases TO :"runtime";
GRANT INSERT ON catalog.objects, catalog.systems, catalog.databases, catalog.permissions TO :"runtime";
GRANT UPDATE (status) ON catalog.systems TO :"runtime";
GRANT SELECT ON catalog.tables, catalog.columns, catalog.keys, catalog.key_columns,
    catalog.relationships, catalog.relationship_columns, catalog.indexes, catalog.index_columns,
    catalog.constraints, catalog.constraint_columns TO :"runtime";
GRANT SELECT, INSERT ON catalog.schema_versions, catalog.schema_changes, catalog.schema_deployments TO :"runtime";
GRANT UPDATE (status,applied_at) ON catalog.schema_versions TO :"runtime";
GRANT UPDATE (current_version_id) ON catalog.systems TO :"runtime";
GRANT UPDATE (retired_at) ON catalog.objects TO :"runtime";
GRANT UPDATE (finished_at) ON catalog.schema_deployments TO :"runtime";
GRANT INSERT ON catalog.tables, catalog.columns, catalog.keys, catalog.key_columns,
    catalog.relationships, catalog.relationship_columns, catalog.indexes, catalog.index_columns,
    catalog.constraints, catalog.constraint_columns TO :"runtime";
GRANT SELECT, INSERT ON catalog.clients, catalog.principals TO :"runtime";
GRANT SELECT ON catalog.client_groups TO :"runtime";
COMMIT;
