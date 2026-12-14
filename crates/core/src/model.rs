//! Logical schema input. Physical identifiers and object IDs are never accepted.
use openlastro_domain::Name;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    CreateTable(Table),
    RetireTable(String),
    RetireColumn { table: String, column: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Field>,
    #[serde(default)]
    pub keys: Vec<Key>,
    #[serde(default)]
    pub indexes: Vec<Index>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
    #[serde(default)]
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(default)]
    pub nullable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precision: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<i32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Boolean,
    Integer,
    Bigint,
    Decimal,
    Text,
    Uuid,
    Date,
    Time,
    Timestamp,
    Json,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Key {
    #[serde(default)]
    pub name: String,
    pub kind: KeyKind,
    pub columns: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum KeyKind {
    Primary,
    Unique,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Index {
    #[serde(default)]
    pub name: String,
    pub columns: Vec<Order>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub column: String,
    #[serde(default)]
    pub direction: Direction,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum Direction {
    #[default]
    Asc,
    Desc,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Relationship {
    #[serde(default)]
    pub name: String,
    pub columns: Vec<String>,
    pub target_table: String,
    pub target_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Check {
    #[serde(default)]
    pub name: String,
    pub column: String,
    pub operator: Comparison,
    pub value: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Comparison {
    Gt,
    Ge,
    Lt,
    Le,
    Eq,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Model {
    pub tables: Vec<Table>,
    pub retired_tables: Vec<String>,
    pub retired_columns: Vec<(String, String)>,
}

impl Table {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.columns.iter().find(|f| f.name == name)
    }
    fn members<'a>(&self, names: impl Iterator<Item = &'a str>) -> bool {
        let mut seen = HashSet::new();
        for name in names {
            if !seen.insert(name) || self.field(name).is_none() {
                return false;
            }
        }
        !seen.is_empty() && seen.len() <= 32
    }

    fn normalize(&mut self, path: &str, errors: &mut Vec<String>) {
        let mut names = HashSet::new();
        if self.columns.is_empty() || self.columns.len() > 256 {
            errors.push(format!("{path}.columns: invalid_count"));
        }
        for (i, f) in self.columns.iter().enumerate() {
            if Name::parse(&f.name).is_none() || !names.insert(&f.name) {
                errors.push(format!("{path}.columns[{i}].name: invalid_or_duplicate"));
            }
            let valid = match (f.kind, f.precision, f.scale) {
                (Kind::Decimal, Some(p), Some(s)) => {
                    (1..=1000).contains(&p) && (0..=p).contains(&s)
                }
                (Kind::Decimal, _, _) => false,
                (_, None, None) => true,
                _ => false,
            };
            if !valid {
                errors.push(format!(
                    "{path}.columns[{i}]: decimal_requires_precision_and_scale_only"
                ));
            }
        }
        let mut labels = HashSet::new();
        let mut assign = |name: &mut String, kind: &str, i: usize| {
            if name.is_empty() {
                *name = format!("{kind}_{}", i + 1);
            }
            if Name::parse(name).is_none() || !labels.insert(name.clone()) {
                errors.push(format!("{path}.{kind}[{i}].name: invalid_or_duplicate"));
            }
        };
        for (i, k) in self.keys.iter_mut().enumerate() {
            assign(&mut k.name, "key", i);
        }
        for (i, k) in self.indexes.iter_mut().enumerate() {
            assign(&mut k.name, "index", i);
        }
        for (i, k) in self.checks.iter_mut().enumerate() {
            assign(&mut k.name, "check", i);
        }
        for (i, k) in self.relationships.iter_mut().enumerate() {
            assign(&mut k.name, "relationship", i);
        }
        let mut primary = false;
        for (i, k) in self.keys.iter().enumerate() {
            if !self.members(k.columns.iter().map(String::as_str))
                || (k.kind == KeyKind::Primary
                    && (std::mem::replace(&mut primary, true)
                        || k.columns
                            .iter()
                            .any(|n| self.field(n).is_none_or(|f| f.nullable))))
            {
                errors.push(format!("{path}.keys[{i}]: invalid_key"));
            }
        }
        for (i, idx) in self.indexes.iter().enumerate() {
            if !self.members(idx.columns.iter().map(|o| o.column.as_str())) {
                errors.push(format!("{path}.indexes[{i}]: invalid_members"));
            }
        }
        for (i, c) in self.checks.iter().enumerate() {
            if !self
                .field(&c.column)
                .is_some_and(|f| matches!(f.kind, Kind::Integer | Kind::Bigint | Kind::Decimal))
            {
                errors.push(format!("{path}.checks[{i}]: numeric_column_required"));
            }
        }
    }
}

impl Model {
    pub fn active(&self, name: &str) -> Option<&Table> {
        self.tables
            .iter()
            .find(|t| t.name == name && !self.retired_tables.contains(&t.name))
    }
    pub fn expand(&self, request: Request) -> Result<(Self, Request), Vec<String>> {
        if request.changes.is_empty() || request.changes.len() > 64 {
            return Err(vec!["changes: invalid_count".into()]);
        }
        self.validate(request)
    }
    pub fn validate_export(tables: &[Table]) -> Result<(), Vec<String>> {
        Self::default()
            .validate(Request {
                changes: tables.iter().cloned().map(Change::CreateTable).collect(),
            })
            .map(|_| ())
    }
    fn validate(&self, mut request: Request) -> Result<(Self, Request), Vec<String>> {
        let mut next = self.clone();
        let mut errors = Vec::new();
        for (i, op) in request.changes.iter_mut().enumerate() {
            let path = format!("changes[{i}]");
            match op {
                Change::CreateTable(t) => {
                    if Name::parse(&t.name).is_none()
                        || next.tables.iter().any(|x| x.name == t.name)
                    {
                        errors.push(format!("{path}.name: invalid_or_reserved"));
                    }
                    t.normalize(&path, &mut errors);
                    next.tables.push(t.clone());
                }
                Change::RetireTable(n) => {
                    if self.active(n).is_none() || next.active(n).is_none() {
                        errors.push(format!("{path}: unavailable"));
                    } else {
                        next.retired_tables.push(n.clone());
                    }
                }
                Change::RetireColumn { table, column } => {
                    let pair = (table.clone(), column.clone());
                    let safe = self.active(table).is_some_and(|t| {
                        t.field(column).is_some_and(|f| f.nullable)
                            && !t.keys.iter().any(|k| k.columns.contains(column))
                            && !t
                                .indexes
                                .iter()
                                .any(|x| x.columns.iter().any(|o| &o.column == column))
                            && !t.checks.iter().any(|c| &c.column == column)
                    });
                    if !safe || next.retired_columns.contains(&pair) || next.active(table).is_none()
                    {
                        errors.push(format!("{path}: unsafe_retirement"));
                    } else {
                        next.retired_columns.push(pair);
                    }
                }
            }
        }
        for t in &next.tables {
            for r in &t.relationships {
                let target = next.active(&r.target_table);
                let key = target.and_then(|t| t.keys.iter().find(|k| k.name == r.target_key));
                let valid = next.active(&t.name).is_some()
                    && t.members(r.columns.iter().map(String::as_str))
                    && key.is_some_and(|k| {
                        k.columns.len() == r.columns.len()
                            && r.columns.iter().zip(&k.columns).all(|(a, b)| {
                                let source = t.field(a);
                                let dest = target.and_then(|table| table.field(b));
                                !next.retired_columns.contains(&(t.name.clone(), a.clone()))
                                    && source.zip(dest).is_some_and(|(x, y)| {
                                        (x.kind, x.precision, x.scale)
                                            == (y.kind, y.precision, y.scale)
                                    })
                            })
                    });
                if !valid {
                    errors.push(format!(
                        "{}.relationships.{}: incompatible_key",
                        t.name, r.name
                    ));
                }
            }
        }
        if errors.is_empty() {
            Ok((next, request))
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    fn plan(tables: Vec<Value>) -> Result<Model, Vec<String>> {
        let request = Request {
            changes: tables
                .into_iter()
                .map(|t| Change::CreateTable(serde_json::from_value(t).unwrap()))
                .collect(),
        };
        Model::default().expand(request).map(|p| p.0)
    }
    #[test]
    fn equivalent_defaults() {
        let compact = json!({"name":"categories","columns":[{"name":"label","type":"text"}],"indexes":[{"columns":[{"column":"label"}]}]});
        let explicit = json!({"name":"categories","columns":[{"name":"label","type":"text","nullable":false}],"indexes":[{"name":"index_1","columns":[{"column":"label","direction":"ASC"}]}],"keys":[],"checks":[],"relationships":[]});
        assert_eq!(plan(vec![compact]).unwrap(), plan(vec![explicit]).unwrap());
    }
    #[test]
    fn rejects_raw_input_and_groups_issues() {
        assert!(
            serde_json::from_value::<Table>(
                json!({"name":"categories","columns":[],"sql":"invalid"})
            )
            .is_err()
        );
        let bad = json!({"name":"transactions","columns":[{"name":"amount","type":"decimal"},{"name":"amount","type":"integer"}],"indexes":[{"columns":[{"column":"other"}]}]});
        assert_eq!(plan(vec![bad]).unwrap_err().len(), 3);
    }
    #[test]
    fn verifies_ordered_types() {
        let parent = json!({"name":"accounts","columns":[{"name":"code","type":"text"},{"name":"number","type":"integer"}],"keys":[{"kind":"primary","columns":["code","number"]}]});
        let mut child = json!({"name":"transactions","columns":[{"name":"a","type":"text"},{"name":"b","type":"integer"}],"relationships":[{"columns":["a","b"],"target_table":"accounts","target_key":"key_1"}]});
        assert!(plan(vec![child.clone(), parent.clone()]).is_ok());
        child["relationships"][0]["columns"] = json!(["b", "a"]);
        assert!(plan(vec![child, parent]).is_err());
    }
}
