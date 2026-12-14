//! Pure expansion of new table definitions. Authorization precedes catalog lookup.

use openlastro_domain::Name;
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub enum DataType {
    Text,
    Boolean,
    Integer,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Column {
    pub name: Name,
    pub data_type: DataType,
    pub nullable: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TablePlan {
    pub name: Name,
    pub columns: Vec<Column>,
    pub initial_version: i64,
    pub technical_primary_key: bool,
    pub local_history: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Issue {
    EmptyColumns,
    DuplicateColumn(usize),
}

pub fn plan_table(name: Name, columns: Vec<Column>) -> Result<TablePlan, Vec<Issue>> {
    let mut issues = Vec::new();
    if columns.is_empty() {
        issues.push(Issue::EmptyColumns);
    }
    let mut seen = HashSet::new();
    for (index, column) in columns.iter().enumerate() {
        if !seen.insert(&column.name) {
            issues.push(Issue::DuplicateColumn(index));
        }
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    Ok(TablePlan {
        name,
        columns,
        initial_version: 1,
        technical_primary_key: true,
        local_history: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label() -> Column {
        Column {
            name: Name::parse("label").unwrap(),
            data_type: DataType::Text,
            nullable: false,
        }
    }

    #[test]
    fn categories_preserves_required_text_and_adds_technical_defaults() {
        let name = Name::parse("categories").unwrap();
        let plan = plan_table(name, vec![label()]).unwrap();
        assert_eq!(plan.name.as_str(), "categories");
        assert_eq!(plan.columns, [label()]);
        assert_eq!(plan.initial_version, 1);
        assert!(plan.technical_primary_key && plan.local_history);
    }

    #[test]
    fn reports_all_duplicate_positions() {
        let name = Name::parse("categories").unwrap();
        assert_eq!(
            plan_table(name, vec![label(), label(), label()]),
            Err(vec![Issue::DuplicateColumn(1), Issue::DuplicateColumn(2)])
        );
    }
}
pub mod model;
