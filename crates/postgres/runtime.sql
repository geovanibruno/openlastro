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
COMMIT;
