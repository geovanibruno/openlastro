use postgres::Client;
use sha2::{Digest, Sha256};

#[derive(Debug, PartialEq)]
pub enum Error {
    Denied,
    Hidden,
    Invalid,
    Conflict,
    Storage,
}

impl From<postgres::Error> for Error {
    fn from(_: postgres::Error) -> Self {
        Self::Storage
    }
}

pub struct Identity {
    pub client: String,
    pub credential: String,
    pub grants: Vec<(String, String)>,
}

pub enum Operation {
    Discover,
    Rotate,
    Revoke,
}

pub struct Response {
    pub identity: Identity,
    pub replacement: Option<String>,
}

/// A credential can only rotate or revoke itself. Serialize concurrent use
/// against changes to the principal and credential.
pub fn execute(db: &mut Client, token: &str, operation: Operation) -> Result<Response, Error> {
    let mut tx = db.transaction()?;
    tx.batch_execute("SET LOCAL search_path = pg_catalog")?;
    let hash = Sha256::digest(token.as_bytes()).to_vec();
    let action = match operation {
        Operation::Discover => "discover",
        Operation::Rotate => "rotate",
        Operation::Revoke => "revoke",
    };
    let Some(row) = tx.query_opt(
        "SELECT c.client_id::text,c.id::text
        FROM catalog.credentials c JOIN catalog.principals p ON p.id=c.client_id
        WHERE c.secret_hash=$1 AND p.status='active' AND c.revoked_at IS NULL
        AND (c.expires_at IS NULL OR c.expires_at > clock_timestamp())
        FOR UPDATE OF c FOR SHARE OF p",
        &[&hash],
    )?
    else {
        tx.execute(
            "INSERT INTO audit.audit_events(action,outcome) VALUES ($1,'denied')",
            &[&action],
        )?;
        tx.commit()?;
        return Err(Error::Denied);
    };
    let client: String = row.get(0);
    let credential: String = row.get(1);
    let grants = tx
        .query(
            "SELECT DISTINCT object_id::text,code FROM catalog.effective_permissions
        WHERE client_id=$1::text::uuid ORDER BY 1,2",
            &[&client],
        )?
        .into_iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    let mut replacement = None;
    if !matches!(operation, Operation::Discover) {
        tx.execute(
            "UPDATE catalog.credentials SET revoked_at=clock_timestamp()
            WHERE id=$1::text::uuid",
            &[&credential],
        )?;
        if matches!(operation, Operation::Rotate) {
            let next: String = tx
                .query_one(
                    "SELECT gen_random_uuid()::text || gen_random_uuid()::text",
                    &[],
                )?
                .get(0);
            tx.execute(
                "INSERT INTO catalog.credentials(client_id,public_prefix,secret_hash,expires_at)
                SELECT client_id,$1,$2,expires_at FROM catalog.credentials WHERE id=$3::text::uuid",
                &[
                    &&next[..12],
                    &Sha256::digest(next.as_bytes()).to_vec(),
                    &credential,
                ],
            )?;
            replacement = Some(next);
        }
    }
    tx.execute(
        "INSERT INTO audit.audit_events(client_id,credential_id,action,outcome)
        VALUES ($1::text::uuid,$2::text::uuid,$3,'success')",
        &[&client, &credential, &action],
    )?;
    tx.commit()?;
    Ok(Response {
        identity: Identity {
            client,
            credential,
            grants,
        },
        replacement,
    })
}
pub fn verify_runtime(db: &mut Client) -> Result<(), Error> {
    let role_ok:bool=db.query_one("SELECT NOT rolsuper AND NOT rolcreaterole AND NOT rolcreatedb
            AND NOT has_schema_privilege('catalog','CREATE') AND has_schema_privilege('catalog','USAGE')
            FROM pg_catalog.pg_roles WHERE rolname=current_user",&[])?.get(0);
    if !role_ok {
        return Err(Error::Storage);
    }
    db.query("SELECT 1 FROM catalog.effective_permissions LIMIT 0", &[])?;
    Ok(())
}

/// Each HTTP call owns a fresh connection.
pub fn start_request(db: &mut Client) -> Result<String, Error> {
    Ok(db
        .query_one(
            "SELECT set_config('openlastro.request_id',gen_random_uuid()::text,false)",
            &[],
        )?
        .get(0))
}
