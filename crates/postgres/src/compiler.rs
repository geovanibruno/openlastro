use crate::{access::Error, plans::Ids};
use openlastro_core::model::*;
use postgres::Transaction;

pub(crate) fn ident(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}
fn list(names: &[String]) -> String {
    names.iter().map(|n| ident(n)).collect::<Vec<_>>().join(",")
}
fn physical(ids: &Ids, t: &Table, name: &str) -> String {
    format!(
        "_ol_{}",
        ids[&format!("{}:{}", t.name, name)].replace('-', "")
    )
}

pub(crate) fn sql_type(f: &Field) -> String {
    match f.kind {
        Kind::Decimal => format!("numeric({},{})", f.precision.unwrap(), f.scale.unwrap()),
        Kind::Timestamp => "timestamp with time zone".into(),
        Kind::Time => "time without time zone".into(),
        Kind::Json => "jsonb".into(),
        _ => format!("{:?}", f.kind).to_ascii_lowercase(),
    }
}

pub(crate) fn compile(model: &Model, ids: &Ids, request: &Request) -> String {
    let mut ddl = String::new();
    let mut links = String::new();
    for op in &request.changes {
        let Change::CreateTable(t) = op else { continue };
        let table = format!("data.{}", ident(&t.name));
        let tech = if t.keys.iter().any(|k| k.kind == KeyKind::Primary) {
            "UNIQUE"
        } else {
            "PRIMARY KEY"
        };
        let mut fields = vec![
            format!("_ol_id uuid NOT NULL DEFAULT gen_random_uuid() {tech}"),
            "_ol_version bigint NOT NULL DEFAULT 1 CHECK(_ol_version>0)".into(),
        ];
        for f in &t.columns {
            fields.push(format!(
                "{} {} {}",
                ident(&f.name),
                sql_type(f),
                if f.nullable { "" } else { "NOT NULL" }
            ));
        }
        for k in &t.keys {
            let kind = if k.kind == KeyKind::Primary {
                "PRIMARY KEY"
            } else {
                "UNIQUE"
            };
            fields.push(format!(
                "CONSTRAINT {} {kind} ({})",
                physical(ids, t, &k.name),
                list(&k.columns)
            ));
        }
        for c in &t.checks {
            let op = match c.operator {
                Comparison::Gt => ">",
                Comparison::Ge => ">=",
                Comparison::Lt => "<",
                Comparison::Le => "<=",
                Comparison::Eq => "=",
            };
            fields.push(format!(
                "CONSTRAINT {} CHECK({} {op} {})",
                physical(ids, t, &c.name),
                ident(&c.column),
                c.value
            ));
        }
        ddl.push_str(&format!("CREATE TABLE {table} ({});", fields.join(",")));
        for ix in &t.indexes {
            let parts = ix
                .columns
                .iter()
                .map(|o| {
                    format!(
                        "{} {}",
                        ident(&o.column),
                        if o.direction == Direction::Asc {
                            "ASC"
                        } else {
                            "DESC"
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            ddl.push_str(&format!(
                "CREATE INDEX {} ON {table} ({parts});",
                physical(ids, t, &ix.name)
            ));
        }
        for r in &t.relationships {
            let target = model.active(&r.target_table).unwrap();
            let key = target.keys.iter().find(|k| k.name == r.target_key).unwrap();
            links.push_str(&format!("ALTER TABLE {table} ADD CONSTRAINT {} FOREIGN KEY ({}) REFERENCES data.{} ({}) ON DELETE RESTRICT ON UPDATE RESTRICT;",
                physical(ids,t,&r.name),list(&r.columns),ident(&target.name),list(&key.columns)));
        }
    }
    ddl + &links
}

/// Compare a deterministic projection captured inside the DDL transaction.
/// Retired tables remain in this projection.
pub(crate) fn inspect(tx: &mut Transaction<'_>) -> Result<String, Error> {
    Ok(tx.query_one("WITH facts AS (
        SELECT jsonb_build_array('table',c.relname,c.relkind,c.relrowsecurity,
            has_table_privilege(c.oid,'SELECT')) AS item FROM pg_class c
            WHERE c.relnamespace='data'::regnamespace AND c.relkind NOT IN ('i','I')
        UNION ALL SELECT jsonb_build_array('field',c.relname,a.attname,a.attnum,
            format_type(a.atttypid,a.atttypmod),a.attnotnull,pg_get_expr(d.adbin,d.adrelid))
            FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid
            LEFT JOIN pg_attrdef d ON d.adrelid=c.oid AND d.adnum=a.attnum
            WHERE c.relnamespace='data'::regnamespace AND c.relkind='r' AND a.attnum>0 AND NOT a.attisdropped
        UNION ALL SELECT jsonb_build_array('constraint',c.relname,k.conname,pg_get_constraintdef(k.oid),k.convalidated)
            FROM pg_constraint k JOIN pg_class c ON k.conrelid=c.oid WHERE c.relnamespace='data'::regnamespace
        UNION ALL SELECT jsonb_build_array('index',c.relname,pg_get_indexdef(i.indexrelid),i.indisvalid,i.indisready)
            FROM pg_index i JOIN pg_class c ON i.indrelid=c.oid WHERE c.relnamespace='data'::regnamespace
        UNION ALL SELECT jsonb_build_array('trigger',c.relname,pg_get_triggerdef(t.oid),t.tgenabled)
            FROM pg_trigger t JOIN pg_class c ON t.tgrelid=c.oid
            WHERE c.relnamespace='data'::regnamespace AND NOT t.tgisinternal
    ) SELECT encode(sha256(convert_to(coalesce(jsonb_agg(item ORDER BY item)::text,'[]'),'UTF8')),'hex') FROM facts",&[])?.get(0))
}
