//! `config.json`'s `app.linear` (phase 14): `clientId`, the Linear OAuth
//! app's client id, which overrides the one the build carries. Read from
//! the raw file, as `app.agentControl` is; the Reader notes a bad value
//! ([`read`]) and it is ignored.

use serde_json::Value;

use crate::diagnostics::{DiagnosticCode, Notes, ValueKind, child};

/// What `app.linear` sets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinearConfig {
    /// `clientId`: a non-empty string, or `None`.
    pub client_id: Option<String>,
}

impl LinearConfig {
    /// `app.linear` as `raw`, the whole `config.json`, holds it.
    #[must_use]
    pub fn from_raw(raw: &Value) -> Self {
        Self {
            client_id: raw
                .pointer("/app/linear/clientId")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_owned),
        }
    }
}

/// Notes what `app.linear`, at `path`, holds that [`LinearConfig::
/// from_raw`] ignores: another key, a `clientId` that isn't a string or is
/// empty.
pub(crate) fn read(notes: &mut Notes, path: &str, value: &Value) {
    let Some(section) = value.as_object() else {
        notes.wrong_type(path, ValueKind::Table);
        return;
    };
    for (key, value) in section {
        let path = child(path, key);
        match (key.as_str(), value.as_str()) {
            ("clientId", Some(id)) if id.trim().is_empty() => {
                notes.warn(&path, DiagnosticCode::EmptyValue);
            }
            ("clientId", Some(_)) => {}
            ("clientId", None) => notes.wrong_type(&path, ValueKind::String),
            _ => notes.unknown(&path),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::LinearConfig;
    use crate::config::parse;
    use crate::diagnostics::DiagnosticCode;

    #[test]
    fn the_client_id_is_read_trimmed_and_an_empty_one_is_none() {
        let raw = json!({"app": {"linear": {"clientId": " abc "}}});
        assert_eq!(
            LinearConfig::from_raw(&raw).client_id.as_deref(),
            Some("abc")
        );
        let empty = json!({"app": {"linear": {"clientId": ""}}});
        assert_eq!(LinearConfig::from_raw(&empty).client_id, None);
        assert_eq!(LinearConfig::from_raw(&json!({})), LinearConfig::default());
    }

    #[test]
    fn the_reader_knows_the_section_and_notes_what_it_ignores() {
        let text = r#"{ "app": { "linear": { "clientId": "", "glow": 1 } } }"#;
        let loaded = parse(text).unwrap();
        let code_at = |key: &str| {
            let path = format!("$.app.linear.{key}");
            loaded
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.path == path)
                .map(|diagnostic| diagnostic.code.clone())
        };
        assert_eq!(loaded.diagnostics.len(), 2, "{:?}", loaded.diagnostics);
        assert_eq!(code_at("glow"), Some(DiagnosticCode::UnknownKey));
        assert_eq!(code_at("clientId"), Some(DiagnosticCode::EmptyValue));
    }
}
