use crate::{
    access::{Error, Identity},
    plans,
};
use openlastro_core::model::{Field, Kind, Model};
use postgres::Client;
use serde_json::{Value, json};

fn schema(f: &Field) -> Value {
    let base = match f.kind {
        Kind::Text => json!({"type":"string"}),
        Kind::Integer => json!({"type":"integer","minimum":i32::MIN,"maximum":i32::MAX}),
        Kind::Boolean => json!({"type":"boolean"}),
        Kind::Bigint => json!({"type":"string","pattern":"^-?[0-9]+$"}),
        Kind::Decimal => json!({"type":"string","pattern":"^-?[0-9]+(\\.[0-9]+)?$"}),
        Kind::Uuid => json!({"type":"string","format":"uuid"}),
        Kind::Date => json!({"type":"string","format":"date"}),
        Kind::Time => json!({"type":"string","pattern":"^[0-9]{2}:[0-9]{2}"}),
        Kind::Timestamp => json!({"type":"string","format":"date-time"}),
        Kind::Json => json!({}),
    };
    if f.nullable {
        json!({"anyOf":[base,{"type":"null"}]})
    } else {
        base
    }
}

pub fn describe(
    db: &mut Client,
    actor: &Identity,
    system: &str,
    export: bool,
) -> Result<Value, Error> {
    let mut tx = db.transaction()?;
    let manager = actor
        .grants
        .iter()
        .any(|(id, code)| id == system && code == "manage_system");
    let row = if manager {
        plans::lock(&mut tx, actor, system)?
    } else {
        let visible = actor
            .grants
            .iter()
            .any(|(id, code)| id == system && code == "discover_system");
        if export || !visible {
            tx.execute(
                "INSERT INTO audit.audit_events(client_id,credential_id,action,outcome)
                VALUES($1::text::uuid,$2::text::uuid,$3,'denied')",
                &[
                    &actor.client,
                    &actor.credential,
                    &if export {
                        "export_schema"
                    } else {
                        "describe_schema"
                    },
                ],
            )?;
            tx.commit()?;
            return Err(Error::Hidden);
        }
        tx.query_opt(
            "SELECT v.version,v.definition::text,v.checksum
            FROM catalog.systems s JOIN catalog.schema_versions v ON v.id=s.current_version_id
            WHERE s.id::text=$1 AND s.status='active'",
            &[&system],
        )?
        .ok_or(Error::Hidden)?
    };
    let Some(snapshot) = row.get::<_, Option<&str>>("definition") else {
        return Err(Error::Hidden);
    };
    let (mut model, ids, _) = plans::decode(snapshot, row.get("checksum"))?;
    if !manager {
        let readable = |name: &str| {
            actor
                .grants
                .iter()
                .any(|(id, code)| id == &ids[name] && code == "read")
        };
        model.tables.retain(|t| readable(&t.name));
        for t in &mut model.tables {
            t.columns
                .retain(|f| readable(&format!("{}.{}", t.name, f.name)));
            t.keys.clear();
            t.indexes.clear();
            t.relationships.clear();
            t.checks.clear();
        }
    }
    model
        .tables
        .retain(|t| !model.retired_tables.contains(&t.name));
    for t in &mut model.tables {
        t.columns.retain(|f| {
            !model
                .retired_columns
                .contains(&(t.name.clone(), f.name.clone()))
        });
    }
    let result = if export {
        Model::validate_export(&model.tables).map_err(|_| Error::Conflict)?;
        let mut properties = json!({});
        for table in &model.tables {
            let mut fields = json!({});
            let mut required = vec![];
            for f in &table.columns {
                fields[&f.name] = schema(f);
                if !f.nullable {
                    required.push(&f.name);
                }
            }
            properties[&table.name] = json!({"type":"array","items":{"type":"object","additionalProperties":false,"properties":fields,"required":required}});
        }
        json!({"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object",
            "additionalProperties":false,"properties":properties,"x-openlastro":{"tables":model.tables}})
    } else {
        json!({"version":row.get::<_,i64>(if manager{1}else{0}),"tables":model.tables})
    };
    tx.execute(
        "INSERT INTO audit.audit_events(client_id,credential_id,object_id,action,outcome)
        VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4,'success')",
        &[
            &actor.client,
            &actor.credential,
            &system,
            &if export {
                "export_schema"
            } else {
                "describe_schema"
            },
        ],
    )?;
    tx.commit()?;
    Ok(result)
}
