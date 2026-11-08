//! What a `settings.toml` diagnostic says under the Repository panes'
//! rows (phase 15, Builder A; ADR 0115): what is wrong, as [`problem`]
//! words it. Values are written as the file holds them, JSON quotes and
//! all, since that file is where they get fixed. A `config.json` row's
//! sentence is `strings::settings_rows::diagnostic`'s.

use ensemblr_core::config::spec::Kind;
use ensemblr_core::{DiagnosticCode, Format, ValueKind};
use serde_json::Value;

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
        DiagnosticCode::RunScriptWithoutCommand => "a Run script needs a command".to_owned(),
        DiagnosticCode::SecondDefault => "another Run script is already the default".to_owned(),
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
    use ensemblr_core::config::spec::{Kind, SettingId};
    use ensemblr_core::{DiagnosticCode, ValueKind};
    use serde_json::{Number, json};

    use super::{problem, toml_text};

    fn kind(id: SettingId) -> Option<Kind> {
        id.spec().map(|spec| spec.kind)
    }

    #[test]
    fn an_ignored_choice_lists_what_the_setting_takes() {
        assert_eq!(
            problem(&DiagnosticCode::InvalidValue, kind(SettingId::Theme)),
            r#"expected "system", "light" or "dark""#
        );
    }

    #[test]
    fn a_number_out_of_range_says_the_range() {
        let code = DiagnosticCode::OutOfRange {
            min: Number::from(8),
            max: Number::from(24),
        };

        assert_eq!(
            problem(&code, kind(SettingId::TerminalFontSize)),
            "expected a whole number from 8 to 24"
        );
    }

    #[test]
    fn a_wrong_type_names_the_type() {
        let code = DiagnosticCode::WrongType {
            expected: ValueKind::String,
        };

        assert_eq!(problem(&code, None), "expected text in quotes");
    }

    #[test]
    fn a_settings_toml_problem_is_one_sentence() {
        let version = DiagnosticCode::UnsupportedSchemaVersion { found: json!(2) };

        assert!(problem(&version, None).starts_with("schema version 2 isn't"));
        assert_eq!(
            toml_text(&DiagnosticCode::SecondDefault),
            "Ignored: another Run script is already the default."
        );
    }
}
