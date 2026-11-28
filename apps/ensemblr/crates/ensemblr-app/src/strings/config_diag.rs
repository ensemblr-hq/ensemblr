//! What a `settings.toml` diagnostic says under the Repository panes'
//! rows (phase 15, Builder A; ADR 0115): what is wrong, as [`problem`]
//! words it. Values are written as the file holds them, JSON quotes and
//! all, since that file is where they get fixed. A `config.json` row's
//! sentence is `strings::settings_rows::diagnostic`'s.

use ensemblr_core::config::spec::Kind;
use ensemblr_core::{DiagnosticCode, Format, ValueKind};
use serde_json::Value;

use crate::strings::{tr, tr_with};

/// What a `settings.toml` diagnostic says under a Repository pane's row.
pub(crate) fn toml_text(code: &DiagnosticCode) -> String {
    tr_with(
        "config-diag-ignored",
        &[("problem", problem(code, None).into())],
    )
}

/// What is wrong, as the end of a sentence; `kind` is the setting's, when
/// the key is one.
pub(crate) fn problem(code: &DiagnosticCode, kind: Option<Kind>) -> String {
    match code {
        DiagnosticCode::Unparseable { line, column } => tr_with(
            "config-diag-unparseable",
            &[("line", (*line).into()), ("column", (*column).into())],
        ),
        DiagnosticCode::UnsupportedSchemaVersion { found } => tr_with(
            "config-diag-unsupported-schema-version",
            &[("version", json(found).into())],
        ),
        DiagnosticCode::UnknownKey => tr("config-diag-unknown-key").to_owned(),
        DiagnosticCode::WrongType { expected } => value_kind(*expected).to_owned(),
        DiagnosticCode::InvalidValue => match kind {
            Some(Kind::Choice(choices)) => tr_with(
                "config-diag-expected-choice",
                &[("choices", one_of(choices).into())],
            ),
            _ => tr("config-diag-invalid-value").to_owned(),
        },
        DiagnosticCode::MissingRequired { key } => tr_with(
            "config-diag-missing-required",
            &[("key", key.as_str().into())],
        ),
        DiagnosticCode::EmptyValue => tr("config-diag-empty-value").to_owned(),
        DiagnosticCode::RunScriptWithoutCommand => {
            tr("config-diag-run-script-without-command").to_owned()
        }
        DiagnosticCode::SecondDefault => tr("config-diag-second-default").to_owned(),
        DiagnosticCode::OutOfRange { min, max } => tr_with(
            "config-diag-out-of-range",
            &[
                ("min", min.to_string().into()),
                ("max", max.to_string().into()),
            ],
        ),
        DiagnosticCode::BadFormat { format } => self::format(*format).to_owned(),
        DiagnosticCode::LockedWithoutValue => tr("config-diag-locked-without-value").to_owned(),
        DiagnosticCode::ToolNotMcp => tr("config-diag-tool-not-mcp").to_owned(),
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
        Some((last, rest)) => tr_with(
            "config-diag-choice-list",
            &[
                ("rest", rest.join(", ").into()),
                ("last", last.as_str().into()),
            ],
        ),
    }
}

/// What a value of `kind` is expected to look like, as a whole clause.
fn value_kind(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::String => tr("config-diag-expected-string"),
        ValueKind::Boolean => tr("config-diag-expected-boolean"),
        ValueKind::Number => tr("config-diag-expected-number"),
        ValueKind::Array => tr("config-diag-expected-array"),
        ValueKind::Table => tr("config-diag-expected-table"),
    }
}

/// What a value of `format` is expected to look like, as a whole clause.
fn format(format: Format) -> &'static str {
    match format {
        Format::Uri => tr("config-diag-format-uri"),
        Format::DateTime => tr("config-diag-format-date-time"),
        Format::EnvName => tr("config-diag-format-env-name"),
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
