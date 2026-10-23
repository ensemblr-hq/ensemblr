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

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.code)
    }
}
