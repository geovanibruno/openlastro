ALTER TABLE audit.audit_events ALTER COLUMN request_id SET DEFAULT
    coalesce(nullif(current_setting('openlastro.request_id',true),'')::uuid,gen_random_uuid());
