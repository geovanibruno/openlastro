use postgres::{Client, NoTls};
use sha2::Digest;

const MIGRATIONS: [&str; 8] = [
    super::REGISTRY,
    include_str!("../migrations/catalog/0002_access.sql"),
    include_str!("../migrations/catalog/0003_groups.sql"),
    include_str!("../migrations/catalog/0004_systems.sql"),
    include_str!("../migrations/catalog/0005_relations.sql"),
    include_str!("../migrations/catalog/0006_versions.sql"),
    include_str!("../migrations/catalog/0007_records.sql"),
    include_str!("../migrations/catalog/0008_requests.sql"),
];

#[derive(Debug, PartialEq)]
pub enum Failure {
    Storage,
    IncompatibleRole,
    NonEmptyDatabase,
    AlreadyInitialized,
    MigrationMismatch,
}

impl From<postgres::Error> for Failure {
    fn from(_: postgres::Error) -> Self {
        Self::Storage
    }
}

/// Local operator entry point. Return the bearer credential only after commit.
pub fn initialize(url: &str, installation: &str, client: &str) -> Result<String, Failure> {
    let config = url.parse::<postgres::Config>()?;
    if !matches!(config.get_hosts(), [postgres::config::Host::Tcp(h)] if h == "127.0.0.1" || h == "::1")
        || !config.get_hostaddrs().is_empty()
    {
        return Err(Failure::Storage);
    }
    let mut db = config.connect(NoTls)?;
    bootstrap(&mut db, installation, client)
}

fn bootstrap(db: &mut Client, installation: &str, client: &str) -> Result<String, Failure> {
    let mut tx = db.transaction()?;
    tx.batch_execute(
        "SET LOCAL search_path = pg_catalog;
        SELECT pg_advisory_xact_lock(68277635)",
    )?;
    if !tx
        .query_one(
            "SELECT NOT rolsuper AND NOT rolcreatedb AND NOT rolcreaterole
        AND NOT rolreplication AND NOT rolbypassrls
        AND has_database_privilege(current_database(), 'CREATE')
        FROM pg_roles WHERE rolname=current_user",
            &[],
        )?
        .get::<_, bool>(0)
    {
        return Err(Failure::IncompatibleRole);
    }
    let existing: bool = tx
        .query_one("SELECT to_regnamespace('catalog') IS NOT NULL", &[])?
        .get(0);
    if existing {
        let rows = tx
            .query(
                "SELECT version, checksum FROM catalog.migrations ORDER BY version",
                &[],
            )
            .map_err(|_| Failure::MigrationMismatch)?;
        if rows.len() != MIGRATIONS.len() {
            return Err(Failure::MigrationMismatch);
        }
        for (i, row) in rows.iter().enumerate() {
            let hash: Vec<u8> = tx
                .query_one("SELECT sha256($1)", &[&MIGRATIONS[i].as_bytes()])?
                .get(0);
            if row.get::<_, i32>(0) != i as i32 + 1 || row.get::<_, Vec<u8>>(1) != hash {
                return Err(Failure::MigrationMismatch);
            }
        }
        return Err(Failure::AlreadyInitialized);
    }
    if tx
        .query_one(
            "SELECT EXISTS (SELECT FROM pg_namespace
        WHERE nspname NOT IN ('pg_catalog','public','information_schema') AND nspname !~ '^pg_')
        OR EXISTS (SELECT FROM pg_class WHERE relnamespace='public'::regnamespace)
        OR EXISTS (SELECT FROM pg_proc WHERE pronamespace='public'::regnamespace)
        OR EXISTS (SELECT FROM pg_type WHERE typnamespace='public'::regnamespace)",
            &[],
        )?
        .get::<_, bool>(0)
    {
        return Err(Failure::NonEmptyDatabase);
    }
    for sql in MIGRATIONS {
        tx.batch_execute(sql)?;
    }
    for (i, sql) in MIGRATIONS.iter().enumerate() {
        tx.execute(
            "INSERT INTO catalog.migrations(version,checksum) VALUES ($1,sha256($2))",
            &[&(i as i32 + 1), &sql.as_bytes()],
        )?;
    }
    let token: String = tx
        .query_one(
            "SELECT gen_random_uuid()::text || gen_random_uuid()::text",
            &[],
        )?
        .get(0);
    tx.execute(
        "WITH root AS (
        INSERT INTO catalog.objects(id,kind) VALUES (gen_random_uuid(),'installation') RETURNING id
    ) INSERT INTO catalog.installations(id,name,format_version) SELECT id,$1,1 FROM root",
        &[&installation],
    )?;
    tx.execute(
        "WITH principal AS (
        INSERT INTO catalog.principals VALUES (gen_random_uuid(),'client','active') RETURNING id
    ) INSERT INTO catalog.clients(id,name) SELECT id,$1 FROM principal",
        &[&client],
    )?;
    tx.execute(
        "INSERT INTO catalog.credentials(client_id,public_prefix,secret_hash)
        SELECT id,$1,$2 FROM catalog.clients",
        &[
            &&token[..12],
            &sha2::Sha256::digest(token.as_bytes()).to_vec(),
        ],
    )?;
    tx.batch_execute("INSERT INTO catalog.permissions(principal_id,action_id,object_id,object_kind,grantable,granted_by)
        SELECT c.id,a.id,i.id,i.kind,true,c.id FROM catalog.clients c
        CROSS JOIN catalog.actions a CROSS JOIN catalog.installations i WHERE a.code='administer';
        INSERT INTO audit.audit_events(client_id,credential_id,object_id,action,outcome)
        SELECT c.client_id,c.id,i.id,'bootstrap','success' FROM catalog.credentials c
        CROSS JOIN catalog.installations i")?;
    tx.commit()?;
    Ok(token)
}
