use crate::{
    access::{Error, Identity},
    compiler,
    destination::Destinations,
    plans,
};
use postgres::Client;
use serde_json::{Value, json};

pub fn apply(
    db: &mut Client,
    targets: &Destinations,
    actor: &Identity,
    system: &str,
    plan: &str,
) -> Result<Value, Error> {
    let mut tx = db.transaction()?;
    let head = plans::lock(&mut tx, actor, system)?;
    let row = tx
        .query_opt(
            "SELECT parent_id::text,status,definition::text,checksum,version
        FROM catalog.schema_versions WHERE system_id::text=$1 AND id::text=$2 FOR UPDATE",
            &[&system, &plan],
        )?
        .ok_or(Error::Hidden)?;
    let version: i64 = row.get(4);
    let parent: Option<String> = row.get(0);
    let status: &str = row.get(1);
    if head.get::<_, Option<String>>(0) != parent || !matches!(status, "planned" | "applying") {
        return Err(Error::Conflict);
    }
    let hash: &str = row.get(3);
    let snapshot: &str = row.get(2);
    let (model, ids, request) = plans::decode(snapshot, hash)?;
    let database: &str = head.get(4);
    let root: &str = head.get(3);
    let alias: &str = head.get(5);
    let deployment: String = if status == "planned" {
        if tx.query_opt("SELECT id FROM catalog.schema_versions WHERE system_id::text=$1 AND status='applying'",&[&system])?.is_some(){
            return Err(Error::Conflict);
        }
        tx.execute(
            "UPDATE catalog.schema_versions SET status='applying' WHERE id::text=$1",
            &[&plan],
        )?;
        tx.query_one("INSERT INTO catalog.schema_deployments(id,system_id,schema_version_id,database_id,applied_by)
            VALUES(gen_random_uuid(),$1::text::uuid,$2::text::uuid,$3::text::uuid,$4::text::uuid) RETURNING id::text",
            &[&system,&plan,&database,&actor.client])?.get(0)
    } else {
        tx.query_one(
            "SELECT id::text FROM catalog.schema_deployments WHERE schema_version_id::text=$1",
            &[&plan],
        )?
        .get(0)
    };
    tx.execute(
        "INSERT INTO audit.audit_events(client_id,credential_id,object_id,action,outcome)
        VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,'begin_deployment','success')",
        &[&actor.client, &actor.credential, &system],
    )?;
    tx.commit()?;
    let mut tx = db.transaction()?;
    let current = plans::lock(&mut tx, actor, system)?;
    if current.get::<_, Option<String>>(0) != parent || current.get::<_, &str>(5) != alias {
        return Err(Error::Conflict);
    }
    let mut local = targets.connect(alias).map_err(|_| Error::Storage)?;
    let mut dest = local.transaction()?;
    dest.batch_execute("SET LOCAL search_path=pg_catalog; SET LOCAL lock_timeout='5s'")?;
    let marker = dest
        .query_opt(
            "SELECT head_id::text FROM openlastro.database_identity
        WHERE installation_id::text=$1 AND system_id::text=$2 AND database_id::text=$3 FOR UPDATE",
            &[&root, &system, &database],
        )?
        .ok_or(Error::Conflict)?
        .get::<_, Option<String>>(0);
    let recovered = marker.as_deref() == Some(&deployment);
    if !recovered && marker != head.get::<_, Option<String>>(7) {
        return Err(Error::Conflict);
    }
    if let Some(id) = marker {
        let check=dest.query_one("SELECT schema_version_id::text,checksum,physical_checksum FROM openlastro.schema_deployments WHERE id::text=$1",&[&id])?;
        let expected = if recovered {
            (Some(plan), Some(hash))
        } else {
            (parent.as_deref(), head.get(6))
        };
        if (check.get(0), check.get(1)) != expected
            || compiler::inspect(&mut dest)? != check.get::<_, &str>(2)
        {
            return Err(Error::Conflict);
        }
    } else {
        if parent.is_some() {
            return Err(Error::Conflict);
        }
        dest.batch_execute(include_str!("../migrations/system/0002_projection.sql"))?;
        dest.batch_execute(include_str!("../migrations/system/0003_history.sql"))?;
    }
    if !recovered {
        dest.batch_execute(&compiler::compile(&model, &ids, &request))?;
        if let Some(role) = targets.runtime_role(alias) {
            let role = compiler::ident(role);
            dest.batch_execute(&format!("GRANT USAGE ON SCHEMA data,openlastro TO {role};
                GRANT SELECT,INSERT,UPDATE,DELETE ON ALL TABLES IN SCHEMA data TO {role};
                GRANT SELECT ON openlastro.database_identity,openlastro.schema_deployments TO {role};
                GRANT SELECT,INSERT ON openlastro.audit_events,openlastro.record_history,openlastro.idempotency_keys,openlastro.query_cursors TO {role};"))?;
        }
        let physical = compiler::inspect(&mut dest)?;
        dest.execute("INSERT INTO openlastro.schema_deployments(id,schema_version_id,checksum,physical_checksum)
            VALUES($1::text::uuid,$2::text::uuid,$3,$4)",&[&deployment,&plan,&hash,&physical])?;
        dest.execute(
            "UPDATE openlastro.database_identity SET head_id=$1::text::uuid",
            &[&deployment],
        )?;
    }
    dest.commit()?;
    tx.execute(include_str!("publish.sql"), &[&snapshot, &system, &plan])?;
    tx.execute(
        "UPDATE catalog.schema_deployments SET finished_at=clock_timestamp()
        WHERE id::text=$1",
        &[&deployment],
    )?;
    tx.execute("UPDATE catalog.schema_versions SET status='applied',applied_at=clock_timestamp() WHERE id::text=$1",&[&plan])?;
    tx.execute(
        "UPDATE catalog.systems SET current_version_id=$1::text::uuid WHERE id::text=$2",
        &[&plan, &system],
    )?;
    tx.execute(
        "INSERT INTO audit.audit_events(client_id,credential_id,object_id,action,outcome)
        VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,'publish_schema','success')",
        &[&actor.client, &actor.credential, &system],
    )?;
    tx.commit()?;
    Ok(json!({"version":version,"recovered":recovered}))
}
