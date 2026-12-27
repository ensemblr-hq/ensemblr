//! What's wrong with a settings file, one key at a time, as codes
//! (ADR 0115). A key with a problem is skipped and the rest loads.

use std::fmt;

use serde::{Deserialize, Serialize};

/// How bad a [`Diagnostic`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// The key was skipped; everything else loaded.
    Warning,
    /// The file, or a whole block of it, fell back to defaults.
    Error,
}

/// The type a key wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    /// A string.
    String,
    /// `true` or `false`.
    Boolean,
    /// A number.
    Number,
    /// A list.
    Array,
    /// A TOML table or a JSON object.
    Table,
}

/// What is wrong. The text is the English fallback for logs and the CLI;
/// the app writes its own (ADR 0115).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum DiagnosticCode {
    /// The file doesn't parse, so everything fell back to defaults and
    /// nothing will write to it.
    #[error("the file doesn't parse at line {line}, column {column}")]
    Unparseable {
        /// The line, from 1.
        line: u32,
        /// The column, from 1.
        column: u32,
    },
    /// `config.json` declares a `schemaVersion` other than 1, so all of it
    /// fell back to defaults.
    #[error("schema version {found} isn't supported")]
    UnsupportedSchemaVersion {
        /// What it declares.
        found: serde_json::Value,
    },
    /// The schema has no such key.
    #[error("unknown key")]
    UnknownKey,
    /// The value has the wrong type.
    #[error("expected a {expected:?} value")]
    WrongType {
        /// The type the key wants.
        expected: ValueKind,
    },
    /// The value has the right type but isn't one the key takes.
    #[error("value not allowed here")]
    InvalidValue,
    /// A block lacks a key it needs, so the block is ignored.
    #[error("missing required key {key}")]
    MissingRequired {
        /// The key.
        key: String,
    },
    /// An empty string where one is needed.
    #[error("empty value")]
    EmptyValue,
    /// A `[scripts.run.<name>]` without a command, so it was dropped.
    #[error("run script without a command")]
    RunScriptWithoutCommand,
    /// A second run script marked `default`; only the first one is.
    #[error("another run script is already the default")]
    SecondDefault,
    /// A number outside the range the key takes (phase 15).
    #[error("expected a number from {min} to {max}")]
    OutOfRange {
        /// The smallest it takes.
        min: serde_json::Number,
        /// The largest it takes.
        max: serde_json::Number,
    },
    /// A string that isn't in the format the key takes (phase 15).
    #[error("expected {format}")]
    BadFormat {
        /// The format.
        format: Format,
    },
    /// `managed.locked` locks a key `managed.values` gives no value, so the
    /// key keeps `app`'s value, locked (phase 15).
    #[error("locked without a managed value")]
    LockedWithoutValue,
    /// A read-only tool that isn't an MCP tool, `mcp__<server>__<tool>`
    /// (phase 15).
    #[error("not an MCP tool name")]
    ToolNotMcp,
}

/// The format a string key takes (phase 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// An absolute URI.
    Uri,
    /// An RFC 3339 date and time.
    DateTime,
    /// A variable name: `^[A-Za-z_][A-Za-z0-9_]*$`.
    EnvName,
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Uri => "a URI",
            Self::DateTime => "a date and time",
            Self::EnvName => "a variable name",
        })
    }
}

/// One problem with one key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// How bad it is.
    pub severity: Severity,
    /// The key, as a JSON path: `$.scripts.run.dev.icon`, or `$` for the
    /// whole file.
    pub path: String,
    /// What is wrong.
    pub code: DiagnosticCode,
}

impl Diagnostic {
    /// A [`Severity::Warning`] at `path`.
    pub(crate) fn warning(path: &str, code: DiagnosticCode) -> Self {
        Self {
            severity: Severity::Warning,
            path: path.to_owned(),
            code,
        }
    }

    /// A [`Severity::Error`] at `path`.
    pub(crate) fn error(path: &str, code: DiagnosticCode) -> Self {
        Self {
            severity: Severity::Error,
            path: path.to_owned(),
            code,
        }
    }
}

/// The path of `key` inside `parent`: `$.git.branch_prefix`, or
/// `$.scripts.run["my.script"]` for a key that isn't a bare word.
#[must_use]
pub fn child(parent: &str, key: &str) -> String {
    let bare = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '$'));
    if bare {
        format!("{parent}.{key}")
    } else {
        format!("{parent}[{}]", serde_json::Value::from(key))
    }
}

/// The path of item `index` of the list at `parent`.
pub(crate) fn item(parent: &str, index: usize) -> String {
    format!("{parent}[{index}]")
}

/// `value` as a line or column number, saturating.
pub(crate) fn position(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Whether `name` is a variable name a shell takes, `[A-Za-z_][A-Za-z0-9_]*`:
/// the one rule for config.json's and settings.toml's environments.
#[must_use]
pub fn is_variable_name(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

/// Whether `text` is an absolute URI: a scheme, `:` and more, without
/// whitespace. The one rule for both settings files.
pub(crate) fn is_uri(text: &str) -> bool {
    let scheme_ok = text.split_once(':').is_some_and(|(scheme, rest)| {
        let mut letters = scheme.chars();
        letters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && letters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            && !rest.is_empty()
    });
    scheme_ok && !text.chars().any(char::is_whitespace)
}

/// A value in a settings file, TOML or JSON, as [`Notes`] reads it.
pub(crate) trait Node {
    /// The value, if it is a string.
    fn text(&self) -> Option<&str>;
    /// The value, if it is a boolean.
    fn flag(&self) -> Option<bool>;
    /// Each item as [`Node::text`] sees it, if the value is a list.
    fn texts(&self) -> Option<Vec<Option<&str>>>;
}

/// What a reader of a settings file noted: one diagnostic per key it
/// skipped, in the order it read them.
#[derive(Debug, Default)]
pub(crate) struct Notes(pub(crate) Vec<Diagnostic>);

impl Notes {
    /// The string at `path`, or a diagnostic.
    pub(crate) fn string(&mut self, path: &str, node: &impl Node) -> Option<String> {
        let text = node.text().map(str::to_owned);
        self.typed(path, text, ValueKind::String)
    }

    /// The boolean at `path`, or a diagnostic.
    pub(crate) fn boolean(&mut self, path: &str, node: &impl Node) -> Option<bool> {
        self.typed(path, node.flag(), ValueKind::Boolean)
    }

    /// The list of strings at `path`; one item that isn't a string and the
    /// whole key is skipped, with a diagnostic at that item.
    pub(crate) fn strings(&mut self, path: &str, node: &impl Node) -> Option<Vec<String>> {
        let items = self.typed(path, node.texts(), ValueKind::Array)?;
        if let Some(bad) = items.iter().position(Option::is_none) {
            self.wrong_type(&item(path, bad), ValueKind::String);
            return None;
        }
        Some(items.into_iter().flatten().map(str::to_owned).collect())
    }

    /// `value`, or a [`DiagnosticCode::WrongType`] when it is `None`.
    fn typed<T>(&mut self, path: &str, value: Option<T>, expected: ValueKind) -> Option<T> {
        if value.is_none() {
            self.wrong_type(path, expected);
        }
        value
    }

    pub(crate) fn wrong_type(&mut self, path: &str, expected: ValueKind) {
        self.warn(path, DiagnosticCode::WrongType { expected });
    }

    pub(crate) fn unknown(&mut self, path: &str) {
        self.warn(path, DiagnosticCode::UnknownKey);
    }

    pub(crate) fn warn(&mut self, path: &str, code: DiagnosticCode) {
        self.0.push(Diagnostic::warning(path, code));
    }

    pub(crate) fn error(&mut self, path: &str, code: DiagnosticCode) {
        self.0.push(Diagnostic::error(path, code));
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.code)
    }
}
