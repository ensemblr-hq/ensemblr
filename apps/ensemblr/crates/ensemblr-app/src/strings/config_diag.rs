//! What each `config.json` diagnostic says under its row: "Ignored
//! `"blue"`: expected "system", "light" or "dark". Using "system"." (phase
//! 15, Builder A; ADR 0115), and what a `settings.toml` one says under the
//! Repository panes' rows. Values are written as config.json holds them,
//! JSON quotes and all, since that file is where they get fixed.

use ensemblr_client::settings::ConfigDiagnostic;
use ensemblr_core::config::spec::{Kind, SettingId};
use ensemblr_core::{DiagnosticCode, Format, ValueKind};
use serde_json::Value;

/// What `diagnostic` says: the value ignored, what the setting takes, and
/// the value used instead, which is the setting's built-in one: a value
/// that fails is ignored for every layer under it too, and the built-in is
/// what the row shows then unless the managed layer gives another (the
/// row's badge says so).
pub(crate) fn text(diagnostic: &ConfigDiagnostic) -> String {
    let spec = diagnostic.setting.and_then(SettingId::spec);
    let kind = spec.map(|spec| spec.kind);
    let code = &diagnostic.diagnostic.code;
    match (code, &diagnostic.found) {
        (
            DiagnosticCode::Unparseable { .. }
            | DiagnosticCode::UnsupportedSchemaVersion { .. }
            | DiagnosticCode::LockedWithoutValue,
            _,
        )
        | (_, None) => sentence(&problem(code, kind)),
        (code, Some(found)) => {
            let using = spec.map_or_else(
                || "Using its default.".to_owned(),
                |spec| using(&(spec.default)()),
            );
            format!("Ignored {}: {}. {using}", json(found), problem(code, kind))
        }
    }
}

/// What a `settings.toml` diagnostic says under a Repository pane's row.
pub(crate) fn toml_text(code: &DiagnosticCode) -> String {
    format!("Ignored: {}.", problem(code, None))
}

/// What is wrong, as the end of a sentence; `kind` is the setting's, when
/// the key is one.
pub(crate) fn problem(code: &DiagnosticCode, kind: Option<Kind>) -> String {
    match code {
        DiagnosticCode::Unparseable { line, column } => {
            format!("config.json doesn't parse (line {line}, column {column})")
        }
        DiagnosticCode::UnsupportedSchemaVersion { found } => format!(
            "schema version {} isn't one Ensemblr reads, so every setting uses its default",
            json(found)
        ),
        DiagnosticCode::UnknownKey => "Ensemblr doesn't know this key".to_owned(),
        DiagnosticCode::WrongType { expected } => format!("expected {}", value_kind(*expected)),
        DiagnosticCode::InvalidValue => match kind {
            Some(Kind::Choice(choices)) => format!("expected {}", one_of(choices)),
            _ => "that isn't a value this setting takes".to_owned(),
        },
        DiagnosticCode::MissingRequired { key } => format!("it needs {key}"),
        DiagnosticCode::EmptyValue => "expected some text".to_owned(),
        DiagnosticCode::RunScriptWithoutCommand => "a run script needs a command".to_owned(),
        DiagnosticCode::SecondDefault => "another run script is already the default".to_owned(),
        DiagnosticCode::OutOfRange { min, max } => {
            format!("expected a whole number from {min} to {max}")
        }
        DiagnosticCode::BadFormat { format } => format!("expected {}", self::format(*format)),
        DiagnosticCode::LockedWithoutValue => {
            "the managed settings lock this without giving it a value, so it keeps the one \
             config.json gives it"
                .to_owned()
        }
        DiagnosticCode::ToolNotMcp => "expected an MCP tool, mcp__<server>__<tool>".to_owned(),
    }
}

/// `text` with a capital and a full stop.
fn sentence(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), characters.as_str())
    })
}

/// The value used instead.
fn using(default: &Value) -> String {
    match default {
        Value::Null => "Using none.".to_owned(),
        Value::Array(items) if items.is_empty() => "Using none.".to_owned(),
        Value::Object(names) if names.is_empty() => "Using none.".to_owned(),
        value => format!("Using {}.", json(value)),
    }
}

/// `value` as config.json writes it.
fn json(value: &Value) -> String {
    value.to_string()
}

/// `choices` as a list to pick from: `"a", "b" or "c"`.
fn one_of(choices: &[&str]) -> String {
    let quoted: Vec<String> = choices
        .iter()
        .map(|choice| format!("\"{choice}\""))
        .collect();
    match quoted.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
    }
}

const fn value_kind(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::String => "text in quotes",
        ValueKind::Boolean => "true or false",
        ValueKind::Number => "a number",
        ValueKind::Array => "a list",
        ValueKind::Table => "an object",
    }
}

const fn format(format: Format) -> &'static str {
    match format {
        Format::Uri => "an address such as https://example.com",
        Format::DateTime => "a date and time such as 2026-10-24T14:02:00Z",
        Format::EnvName => "a name of letters, digits and _ that doesn't start with a digit",
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::settings::ConfigDiagnostic;
    use ensemblr_core::config::spec::SettingId;
    use ensemblr_core::{Diagnostic, DiagnosticCode, Severity, ValueKind};
    use serde_json::{Number, json};

    use super::{text, toml_text};

    fn diagnostic(
        setting: Option<SettingId>,
        found: Option<serde_json::Value>,
        code: DiagnosticCode,
    ) -> ConfigDiagnostic {
        ConfigDiagnostic {
            setting,
            found,
            diagnostic: Diagnostic {
                severity: Severity::Warning,
                path: "$.app.appearance.theme".to_owned(),
                code,
            },
        }
    }

    #[test]
    fn an_ignored_choice_lists_what_the_setting_takes_and_what_it_uses() {
        let ignored = diagnostic(
            Some(SettingId::Theme),
            Some(json!("blue")),
            DiagnosticCode::InvalidValue,
        );

        assert_eq!(
            text(&ignored),
            r#"Ignored "blue": expected "system", "light" or "dark". Using "system"."#
        );
    }

    #[test]
    fn a_number_out_of_range_says_the_range() {
        let ignored = diagnostic(
            Some(SettingId::TerminalFontSize),
            Some(json!(40)),
            DiagnosticCode::OutOfRange {
                min: Number::from(8),
                max: Number::from(24),
            },
        );

        assert_eq!(
            text(&ignored),
            "Ignored 40: expected a whole number from 8 to 24. Using 12."
        );
    }

    #[test]
    fn a_wrong_type_with_no_default_uses_none() {
        let ignored = diagnostic(
            Some(SettingId::DefaultModel),
            Some(json!(3)),
            DiagnosticCode::WrongType {
                expected: ValueKind::String,
            },
        );

        assert_eq!(
            text(&ignored),
            "Ignored 3: expected text in quotes. Using none."
        );
    }

    #[test]
    fn a_problem_without_a_value_is_one_sentence() {
        let locked = diagnostic(
            Some(SettingId::Language),
            None,
            DiagnosticCode::LockedWithoutValue,
        );
        let unknown = diagnostic(None, None, DiagnosticCode::UnknownKey);

        assert!(text(&locked).starts_with("The managed settings lock this"));
        assert!(text(&locked).ends_with('.'));
        assert_eq!(text(&unknown), "Ensemblr doesn't know this key.");
        assert_eq!(
            toml_text(&DiagnosticCode::SecondDefault),
            "Ignored: another run script is already the default."
        );
    }
}
