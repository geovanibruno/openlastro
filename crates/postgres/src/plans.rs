use crate::access::{Error, Identity};
use openlastro_core::model::{Change, Model, Request};
use postgres::{Client, Transaction};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(crate) type Ids = BTreeMap<String, String>;

pub(crate) fn lock(
    tx: &mut Transaction<'_>,
    actor: &Identity,
    system: &str,
) -> Result<postgres::Row, Error> {
    tx.query_opt("SELECT s.current_version_id::text,coalesce(v.version,0),v.definition::text,
        s.installation_id::text,d.id::text,d.connection_ref,v.checksum,dep.id::text
        FROM catalog.systems s JOIN catalog.databases d ON d.system_id=s.id
        LEFT JOIN catalog.schema_versions v ON v.id=s.current_version_id
        LEFT JOIN catalog.schema_deployments dep ON dep.schema_version_id=v.id
        WHERE s.id::text=$1 AND s.status='active' AND EXISTS(
            SELECT FROM catalog.effective_permissions p JOIN catalog.credentials c ON c.client_id=p.client_id
            WHERE p.object_id=s.id AND p.code='manage_system' AND p.client_id::text=$2
            AND c.id::text=$3 AND c.revoked_at IS NULL AND (c.expires_at IS NULL OR c.expires_at>clock_timestamp()))
        FOR UPDATE OF s",&[&system,&actor.client,&actor.credential])?.ok_or(Error::Hidden)
}

pub(crate) fn checksum(value: &Value) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(value.to_string().as_bytes()) {
        write!(out, "{b:02x}").expect("string write");
    }
    out
}

pub(crate) fn decode(data: &str, hash: &str) -> Result<(Model, Ids, Request), Error> {
    let snapshot: Value = serde_json::from_str(data).map_err(|_| Error::Storage)?;
    if checksum(&snapshot) != hash {
        return Err(Error::Conflict);
    }
    Ok((
        serde_json::from_value(snapshot["model"].clone()).map_err(|_| Error::Storage)?,
        serde_json::from_value(snapshot["ids"].clone()).map_err(|_| Error::Storage)?,
        serde_json::from_value(snapshot["request"].clone()).map_err(|_| Error::Storage)?,
    ))
}

pub fn plan(db: &mut Client, actor: &Identity, system: &str, input: &[u8]) -> Result<Value, Error> {
    let mut tx = db.transaction()?;
    let row = lock(&mut tx, actor, system)?;
    let base: Option<String> = row.get(0);
    let version: i64 = row.get(1);
    let (model, mut ids) = if let Some(data) = row.get::<_, Option<String>>(2) {
        let (model, ids, _) = decode(&data, row.get(6))?;
        (model, ids)
    } else {
        (Model::default(), Ids::new())
    };
    let request: Request = serde_json::from_slice(input).map_err(|_| Error::Invalid)?;
    let (model, expanded) = match model.expand(request) {
        Ok(result) => result,
        Err(issues) => {
            return Ok(json!({"status":"blocked","issues":issues,"base_version":version}));
        }
    };
    let mut paths = Vec::new();
    for change in &expanded.changes {
        if let Change::CreateTable(t) = change {
            paths.push(t.name.clone());
            paths.extend(t.columns.iter().map(|f| format!("{}.{}", t.name, f.name)));
            paths.extend(t.keys.iter().map(|k| format!("{}:{}", t.name, k.name)));
            paths.extend(t.indexes.iter().map(|k| format!("{}:{}", t.name, k.name)));
            paths.extend(
                t.relationships
                    .iter()
                    .map(|k| format!("{}:{}", t.name, k.name)),
            );
            paths.extend(t.checks.iter().map(|k| format!("{}:{}", t.name, k.name)));
        }
    }
    let generated = tx.query(
        "SELECT gen_random_uuid()::text FROM generate_series(1,$1::integer)",
        &[&(paths.len() as i32)],
    )?;
    for (path, row) in paths.into_iter().zip(generated) {
        ids.insert(path, row.get(0));
    }
    let snapshot = json!({"model":model,"ids":ids,"request":expanded});
    let hash = checksum(&snapshot);
    let plan_id: String = tx
        .query_one(
            "INSERT INTO catalog.schema_versions
        (id,system_id,version,parent_id,definition,checksum,created_by)
        VALUES(gen_random_uuid(),$1::text::uuid,$2,$3::text::uuid,$4::text::jsonb,$5,$6::text::uuid)
        RETURNING id::text",
            &[
                &system,
                &(version + 1),
                &base,
                &snapshot.to_string(),
                &hash,
                &actor.client,
            ],
        )?
        .get(0);
    for (i, change) in expanded.changes.iter().enumerate() {
        let (op, key) = match change {
            Change::CreateTable(t) => ("create_table", t.name.clone()),
            Change::RetireTable(t) => ("retire_table", t.clone()),
            Change::RetireColumn { table, column } => {
                ("retire_column", format!("{table}.{column}"))
            }
        };
        tx.execute("INSERT INTO catalog.schema_changes VALUES($1::text::uuid,$2,$3,$4::text::uuid,$5::text::jsonb)",
            &[&plan_id,&(i as i32+1),&op,&ids.get(&key).ok_or(Error::Storage)?,&json!(change).to_string()])?;
    }
    tx.execute(
        "INSERT INTO audit.audit_events(client_id,credential_id,object_id,action,outcome)
        VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,'plan_schema','success')",
        &[&actor.client, &actor.credential, &system],
    )?;
    tx.commit()?;
    Ok(
        json!({"status":"ready","plan_id":plan_id,"base_version":version,"effective":expanded,
        "defaults":{"initial_version":1,"history":true,"index_direction":"ASC","nullable":false}}),
    )
}
