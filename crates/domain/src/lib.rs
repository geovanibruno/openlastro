//! Logical identifiers shared by model planning and storage.

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Name(String);

impl Name {
    pub fn parse(value: &str) -> Option<Self> {
        let valid = value.len() <= 63
            && value.starts_with(|c: char| c.is_ascii_lowercase())
            && !value.ends_with('_')
            && !value.contains("__")
            && value
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        valid.then(|| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ambiguous_reserved_and_overlong_names() {
        for name in ["", "_ol_id", "A", "1x", "a__b", "a_", "a.b", "a\"b", "é"] {
            assert_eq!(Name::parse(name), None);
        }
        assert!(Name::parse(&"a".repeat(64)).is_none());
        assert!(Name::parse(&"a".repeat(63)).is_some());
        assert_eq!(Name::parse("line_2").unwrap().as_str(), "line_2");
    }
}
