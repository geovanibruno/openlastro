use crate::{
    access::{Error, Identity},
    compiler::{ident, inspect},
    destination::Destinations,
    plans::{self, Ids},
};
use openlastro_core::model::{Field, Kind, Model, Table};
use postgres::{Client, Transaction};
use serde_json::{Value, json};

fn data_error(err: postgres::Error) -> Error {
    match err.code().map(|c| &c.code()[..2]) {
        Some("22" | "23") => Error::Invalid,
        _ => Error::Storage,
    }
}
fn parse(row: postgres::Row) -> Result<Value, Error> {
    serde_json::from_str(row.get(0)).map_err(|_| Error::Storage)
}
fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str, Error> {
    v[k].as_str().ok_or(Error::Invalid)
}
fn valid(f: &Field, v: &Value) -> bool {
    if v.is_null() {
        return f.nullable;
    }
    let s = v.as_str().unwrap_or("");
    match f.kind {
        Kind::Boolean => v.is_boolean(),
        Kind::Integer => v.as_i64().is_some_and(|n| i32::try_from(n).is_ok()),
        Kind::Bigint => s.parse::<i64>().is_ok(),
        Kind::Decimal => {
            let (whole, frac) = s
                .strip_prefix('-')
                .unwrap_or(s)
                .split_once('.')
                .unwrap_or((s.trim_start_matches('-'), ""));
            !s.starts_with("--")
                && !whole.is_empty()
                && !s.ends_with('.')
                && whole
                    .bytes()
                    .chain(frac.bytes())
                    .all(|b| b.is_ascii_digit())
                && whole.trim_start_matches('0').len()
                    <= (f.precision.unwrap() - f.scale.unwrap()) as usize
                && frac.len() <= f.scale.unwrap() as usize
        }
        Kind::Text => v.is_string(),
        Kind::Json => true,
        Kind::Uuid => s.len() == 36,
        Kind::Date => s.len() == 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-',
        Kind::Time => s.len() >= 5 && s.as_bytes()[2] == b':',
        Kind::Timestamp => {
            s.contains('T')
                && (s.ends_with('Z') || s.get(11..).is_some_and(|t| t.contains(['+', '-'])))
        }
    }
}

struct Scope<'a> {
    actor: &'a Identity,
    model: &'a Model,
    ids: &'a Ids,
    version: &'a str,
    request: &'a str,
}
impl Scope<'_> {
    fn allowed(&self, path: &str, action: &str) -> bool {
        self.ids.get(path).is_some_and(|id| {
            self.actor
                .grants
                .iter()
                .any(|(o, a)| o == id && a == action)
        })
    }
    fn table(&self, v: &Value, action: &str) -> Result<&Table, Error> {
        let name = string(v, "table")?;
        self.model
            .active(name)
            .filter(|_| self.allowed(name, action))
            .ok_or(Error::Hidden)
    }
    fn field<'a>(&self, t: &'a Table, name: &str, action: &str) -> Result<&'a Field, Error> {
        t.field(name)
            .filter(|_| {
                !self
                    .model
                    .retired_columns
                    .contains(&(t.name.clone(), name.into()))
                    && self.allowed(&format!("{}.{}", t.name, name), action)
            })
            .ok_or(Error::Hidden)
    }
    fn audit(
        &self,
        tx: &mut Transaction<'_>,
        t: &Table,
        id: Option<&str>,
        action: &str,
    ) -> Result<String, Error> {
        Ok(tx.query_one("INSERT INTO openlastro.audit_events(request_id,transaction_id,client_id,credential_id,table_id,record_id,action)
            VALUES($1::text::uuid,$1::text::uuid,$2::text::uuid,$3::text::uuid,$4::text::uuid,$5::text::uuid,$6) RETURNING id::text",
            &[&self.request,&self.actor.client,&self.actor.credential,&self.ids[&t.name],&id,&action])?.get(0))
    }
    fn project(&self, t: &Table, fields: &[&Field], history: bool) -> String {
        let mut sql = "jsonb_build_object('_ol_id',_ol_id,'_ol_version',_ol_version)".to_string();
        for f in fields {
            let key = if history {
                &self.ids[&format!("{}.{}", t.name, f.name)]
            } else {
                &f.name
            };
            let cast = if matches!(f.kind, Kind::Bigint | Kind::Decimal) {
                "::text"
            } else {
                ""
            };
            sql.push_str(&format!(
                " || jsonb_build_object('{key}',{}{cast})",
                ident(&f.name)
            ));
        }
        format!("({sql})::text")
    }
    fn validate(&self, v: &Value) -> Result<(), Error> {
        let t = self.table(v, "write")?;
        let op = string(v, "op")?;
        if !matches!(op, "insert" | "update" | "delete") {
            return Err(Error::Invalid);
        }
        if op != "insert" {
            string(v, "id")?;
            v["version"]
                .as_i64()
                .filter(|x| *x > 0)
                .ok_or(Error::Invalid)?;
        }
        if op != "delete" {
            let values = v["values"].as_object().ok_or(Error::Invalid)?;
            if values.is_empty() {
                return Err(Error::Invalid);
            }
            for (n, value) in values {
                if !valid(self.field(t, n, "write")?, value) {
                    return Err(Error::Invalid);
                }
            }
        } else if v.get("values").is_some() {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    fn mutate(&self, tx: &mut Transaction<'_>, v: &Value) -> Result<Value, Error> {
        let t = self.table(v, "write")?;
        let op = string(v, "op")?;
        let table = format!("data.{}", ident(&t.name));
        let projection = self.project(t, &t.columns.iter().collect::<Vec<_>>(), true);
        let mut before = None;
        let mut after = None;
        let id = v["id"].as_str();
        let version = v["version"].as_i64();
        if op != "insert" {
            let sql = format!(
                "SELECT {projection} FROM {table} WHERE _ol_id=$1::text::uuid AND _ol_version=$2 FOR UPDATE"
            );
            before = Some(parse(
                tx.query_opt(&sql, &[&id, &version])?
                    .ok_or(Error::Conflict)?,
            )?);
        }
        if op == "delete" {
            if tx
                .execute(
                    &format!("DELETE FROM {table} WHERE _ol_id=$1::text::uuid AND _ol_version=$2"),
                    &[&id, &version],
                )
                .map_err(data_error)?
                != 1
            {
                return Err(Error::Conflict);
            }
        } else {
            let names = v["values"]
                .as_object()
                .ok_or(Error::Invalid)?
                .keys()
                .map(|n| ident(n))
                .collect::<Vec<_>>()
                .join(",");
            let values = v["values"].to_string();
            let source =
                format!("SELECT {names} FROM jsonb_populate_record(NULL::{table},$1::text::jsonb)");
            let row = if op == "insert" {
                tx.query_one(
                    &format!("INSERT INTO {table} ({names}) {source} RETURNING {projection}"),
                    &[&values],
                )
                .map_err(data_error)?
            } else {
                tx.query_one(
                    &format!(
                        "UPDATE {table} SET ({names})=({source}),_ol_version=_ol_version+1
                    WHERE _ol_id=$2::text::uuid AND _ol_version=$3 RETURNING {projection}"
                    ),
                    &[&values, &id, &version],
                )
                .map_err(data_error)?
            };
            after = Some(parse(row)?);
        }
        let state = after.as_ref().or(before.as_ref()).ok_or(Error::Storage)?;
        let record = string(state, "_ol_id")?;
        let event = self.audit(tx, t, Some(record), op)?;
        tx.execute("INSERT INTO openlastro.record_history(audit_event_id,table_id,record_id,schema_version_id,operation,before_data,after_data)
            VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4::text::uuid,$5,$6::text::jsonb,$7::text::jsonb)",
            &[&event,&self.ids[&t.name],&record,&self.version,&op,&before.as_ref().map(Value::to_string),&after.as_ref().map(Value::to_string)])?;
        Ok(json!({"id":record,"version":state["_ol_version"]}))
    }
    fn batch(&self, tx: &mut Transaction<'_>, input: &Value) -> Result<Value, Error> {
        let items = input["operations"]
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= 100)
            .ok_or(Error::Invalid)?;
        for item in items {
            self.validate(item)?;
        }
        let key = string(input, "key")?;
        if key.is_empty() || key.len() > 128 {
            return Err(Error::Invalid);
        }
        let hash = plans::checksum(input);
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,1))",
            &[&format!("{}:{key}", self.actor.client)],
        )?;
        if let Some(row)=tx.query_opt("SELECT receipt::text,input_hash FROM openlastro.idempotency_keys WHERE client_id::text=$1 AND operation='batch' AND key=$2",&[&self.actor.client,&key])?{
            if row.get::<_,&str>(1)!=hash{return Err(Error::Conflict);}
            return parse(row);
        }
        let mut receipts = vec![];
        for item in items {
            receipts.push(self.mutate(tx, item)?);
        }
        let result = json!({"records":receipts,"request_id":self.request});
        tx.execute("INSERT INTO openlastro.idempotency_keys VALUES($1::text::uuid,'batch',$2,$3,$4::text::jsonb)",&[&self.actor.client,&key,&hash,&result.to_string()])?;
        Ok(result)
    }
}
impl Scope<'_> {
    fn filter(
        &self,
        t: &Table,
        v: &Value,
        depth: usize,
        args: &mut Vec<Value>,
    ) -> Result<String, Error> {
        if depth > 5 || args.len() >= 32 {
            return Err(Error::Invalid);
        }
        for (group, op) in [("all", " AND "), ("any", " OR ")] {
            if let Some(children) = v.get(group) {
                let children = children
                    .as_array()
                    .filter(|a| !a.is_empty() && a.len() <= 32)
                    .ok_or(Error::Invalid)?;
                let parts = children
                    .iter()
                    .map(|child| self.filter(t, child, depth + 1, args))
                    .collect::<Result<Vec<_>, _>>()?;
                return Ok(format!("({})", parts.join(op)));
            }
        }
        let f = self.field(t, string(v, "column")?, "read")?;
        let op = match string(v, "op")? {
            "eq" => "IS NOT DISTINCT FROM",
            "ne" => "IS DISTINCT FROM",
            "lt" => "<",
            "le" => "<=",
            "gt" => ">",
            "ge" => ">=",
            _ => return Err(Error::Invalid),
        };
        let val = v
            .get("value")
            .filter(|v| valid(f, v))
            .ok_or(Error::Invalid)?;
        let i = args.len();
        args.push(val.clone());
        let expr = if f.kind == Kind::Json {
            format!("($1::text::jsonb->{i})")
        } else {
            format!("($1::text::jsonb->>{i})::{}", crate::compiler::sql_type(f))
        };
        Ok(format!("{} {op} {expr}", ident(&f.name)))
    }
    fn query(&self, tx: &mut Transaction<'_>, input: &Value) -> Result<Value, Error> {
        let t = self.table(input, "read")?;
        let fields = input["columns"]
            .as_array()
            .filter(|a| !a.is_empty() && a.len() <= 256)
            .ok_or(Error::Invalid)?
            .iter()
            .map(|v| self.field(t, v.as_str().ok_or(Error::Invalid)?, "read"))
            .collect::<Result<Vec<_>, _>>()?;
        let limit = match input.get("limit") {
            None => 50,
            Some(v) => v
                .as_i64()
                .filter(|v| (1..=200).contains(v))
                .ok_or(Error::Invalid)?,
        };
        let mut order = vec![];
        if let Some(sort) = input.get("sort") {
            for o in sort
                .as_array()
                .filter(|a| a.len() <= 8)
                .ok_or(Error::Invalid)?
            {
                let f = self.field(t, string(o, "column")?, "read")?;
                let dir = match o.get("direction").and_then(Value::as_str).unwrap_or("ASC") {
                    "ASC" => "ASC",
                    "DESC" => "DESC",
                    _ => return Err(Error::Invalid),
                };
                order.push(format!("{} {dir}", ident(&f.name)));
            }
        }
        order.push("_ol_id".into());
        let mut args = vec![];
        let condition = match input.get("filter") {
            Some(f) => self.filter(t, f, 0, &mut args)?,
            None => "$1::text IS NOT NULL".into(),
        };
        let mut scope = input.clone();
        scope
            .as_object_mut()
            .ok_or(Error::Invalid)?
            .remove("cursor");
        let hash = plans::checksum(&json!([scope, self.version]));
        let offset: i64 = if let Some(cursor) = input.get("cursor") {
            tx.query_opt("SELECT position FROM openlastro.query_cursors WHERE id::text=$1 AND client_id::text=$2 AND query_hash=$3 AND expires_at>now()",
                &[&cursor.as_str().ok_or(Error::Invalid)?,&self.actor.client,&hash])?.ok_or(Error::Invalid)?.get(0)
        } else {
            0
        };
        let sql = format!(
            "SELECT {} FROM data.{} WHERE {condition} ORDER BY {} LIMIT $2 OFFSET $3",
            self.project(t, &fields, false),
            ident(&t.name),
            order.join(",")
        );
        let mut rows = tx
            .query(&sql, &[&json!(args).to_string(), &(limit + 1), &offset])?
            .into_iter()
            .map(parse)
            .collect::<Result<Vec<_>, _>>()?;
        let mut cursor: Option<String> = None;
        if rows.len() > limit as usize {
            rows.pop();
            cursor = Some(
                tx.query_one(
                    "INSERT INTO openlastro.query_cursors(client_id,query_hash,position)
                VALUES($1::text::uuid,$2,$3) RETURNING id::text",
                    &[&self.actor.client, &hash, &(offset + limit)],
                )?
                .get(0),
            );
        }
        self.audit(tx, t, None, "query")?;
        Ok(json!({"rows":rows,"cursor":cursor,"request_id":self.request}))
    }

    fn history(&self, tx: &mut Transaction<'_>, input: &Value) -> Result<Value, Error> {
        let t = self.table(input, "history")?;
        self.table(input, "read")?;
        let id = string(input, "id")?;
        let rows=tx.query("SELECT jsonb_build_object('before',h.before_data,'after',h.after_data,'operation',h.operation,
            'client_id',a.client_id,'credential_id',a.credential_id,'request_id',a.request_id,'at',h.occurred_at,
            'schema_version_id',h.schema_version_id)::text FROM openlastro.record_history h
            JOIN openlastro.audit_events a ON a.id=h.audit_event_id
            WHERE h.table_id::text=$1 AND h.record_id::text=$2 ORDER BY h.id LIMIT 501",&[&self.ids[&t.name],&id])?;
        if rows.is_empty() {
            return Err(Error::Hidden);
        }
        if rows.len() > 500 {
            return Err(Error::Invalid);
        }
        let mut events = vec![];
        for row in rows {
            let mut event = parse(row)?;
            for key in ["before", "after"] {
                if let Some(obj) = event[key].as_object() {
                    let mut state =
                        json!({"_ol_id":obj["_ol_id"],"_ol_version":obj["_ol_version"]});
                    for f in &t.columns {
                        if self.field(t, &f.name, "read").is_ok()
                            && let Some(value) =
                                obj.get(&self.ids[&format!("{}.{}", t.name, f.name)])
                        {
                            state[&f.name] = value.clone();
                        }
                    }
                    event[key] = state;
                }
            }
            events.push(event);
        }
        self.audit(tx, t, Some(id), "history")?;
        Ok(json!({"events":events,"request_id":self.request}))
    }
}

pub fn execute(
    db: &mut Client,
    targets: &Destinations,
    actor: &Identity,
    system: &str,
    action: &str,
    input: &Value,
) -> Result<Value, Error> {
    let mut catalog = db.transaction()?;
    let row=catalog.query_opt("SELECT s.current_version_id::text,v.definition::text,v.checksum,d.connection_ref,
        s.installation_id::text,d.id::text,dep.id::text,coalesce(current_setting('openlastro.request_id',true),gen_random_uuid()::text)
        FROM catalog.systems s JOIN catalog.databases d ON d.system_id=s.id
        JOIN catalog.schema_versions v ON v.id=s.current_version_id JOIN catalog.schema_deployments dep ON dep.schema_version_id=v.id
        WHERE s.id::text=$1 AND s.status='active' AND EXISTS(SELECT FROM catalog.effective_permissions p
            WHERE p.object_id=s.id AND p.client_id::text=$2 AND p.code IN ('discover_system','manage_system'))
        FOR SHARE OF s",&[&system,&actor.client])?.ok_or(Error::Hidden)?;
    if catalog
        .query_opt(
            "SELECT id FROM catalog.schema_versions WHERE system_id::text=$1 AND status='applying'",
            &[&system],
        )?
        .is_some()
    {
        return Err(Error::Conflict);
    }
    let (model, ids, _) = plans::decode(row.get(1), row.get(2))?;
    let scope = Scope {
        actor,
        model: &model,
        ids: &ids,
        version: row.get(0),
        request: row.get(7),
    };
    let mut local = targets.records(row.get(3)).map_err(|_| Error::Storage)?;
    let mut tx = local.transaction()?;
    tx.batch_execute("SET LOCAL search_path=pg_catalog; SET LOCAL TIME ZONE 'UTC'; SET LOCAL statement_timeout='10s'")?;
    let check = tx
        .query_opt(
            "SELECT d.physical_checksum FROM openlastro.database_identity i
        JOIN openlastro.schema_deployments d ON d.id=i.head_id
        WHERE i.installation_id::text=$1 AND i.system_id::text=$2 AND i.database_id::text=$3
        AND d.id::text=$4 AND d.schema_version_id::text=$5 AND d.checksum=$6
        AND NOT has_schema_privilege('data','CREATE')",
            &[
                &row.get::<_, &str>(4),
                &system,
                &row.get::<_, &str>(5),
                &row.get::<_, &str>(6),
                &scope.version,
                &row.get::<_, &str>(2),
            ],
        )?
        .ok_or(Error::Conflict)?;
    if inspect(&mut tx)? != check.get::<_, &str>(0) {
        return Err(Error::Conflict);
    }
    let result = match action {
        "batch" => scope.batch(&mut tx, input),
        "query" => scope.query(&mut tx, input),
        "history" => scope.history(&mut tx, input),
        _ => Err(Error::Invalid),
    };
    if let Ok(value) = result {
        tx.commit()?;
        catalog.commit()?;
        Ok(value)
    } else {
        tx.rollback()?;
        catalog.execute(
            "INSERT INTO audit.audit_events(request_id,client_id,credential_id,action,outcome)
            VALUES($1::text::uuid,$2::text::uuid,$3::text::uuid,$4,$5)",
            &[
                &scope.request,
                &actor.client,
                &actor.credential,
                &action,
                &if matches!(result, Err(Error::Hidden)) {
                    "denied"
                } else {
                    "failed"
                },
            ],
        )?;
        catalog.commit()?;
        result
    }
}
