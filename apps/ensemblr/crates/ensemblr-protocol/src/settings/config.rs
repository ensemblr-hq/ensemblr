//! `config.json` as the daemon reads it, and what the app says of itself
//! for the diagnostics bundle.

use std::path::PathBuf;

use ensemblr_core::Diagnostic;
use ensemblr_core::config::resolve::Resolved;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::root::RootInfo;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where the file stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FileState {
    /// There is none: every setting is its built-in value, and the first
    /// write creates it.
    Missing,
    /// It parsed.
    Parsed,
    /// It doesn't parse: the values are the last good copy's, and nothing
    /// writes until it is fixed (ADR 0107).
    Unparseable {
        /// The line, from 1.
        line: u32,
        /// The column, from 1.
        column: u32,
    },
}

/// One problem with one key, with the setting it is about and the value
/// that was ignored, so the app can say "Ignored `"blue"`".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigDiagnostic {
    /// The setting, when the key is one.
    pub setting: Option<SettingId>,
    /// The value ignored, when there was one.
    pub found: Option<Value>,
    /// The problem, at its JSON path.
    pub diagnostic: Diagnostic,
}

/// `config.json` and the root, as they are now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigSnapshot {
    /// Goes up with every change the daemon publishes.
    pub revision: u64,
    /// The file.
    pub path: PathBuf,
    /// Where it stands.
    pub file: FileState,
    /// When the values were last read from a file that parsed, in ms since
    /// the epoch; `None` while there never was one.
    pub last_good_at_ms: Option<u64>,
    /// Every setting, in `SettingId::ALL`'s order.
    pub values: Vec<Resolved>,
    /// Every problem, in the file's order.
    pub diagnostics: Vec<ConfigDiagnostic>,
    /// The root directory.
    pub root: RootInfo,
}

/// What the app says of itself in the diagnostics bundle. No names, no
/// paths but its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppFacts {
    /// Its version.
    pub version: String,
    /// The display server: `wayland`, `x11` or `macos`.
    pub display: Option<String>,
    /// Its chrome: `linux-csd`, `linux-ssd` or `mac`.
    pub chrome: String,
    /// The window's scale, in percent.
    pub scale_percent: u16,
    /// The window's width, in pixels.
    pub window_width: u32,
    /// Its height.
    pub window_height: u32,
    /// Motion is reduced.
    pub reduce_motion: bool,
    /// Contrast is increased.
    pub increase_contrast: bool,
    /// The colour palette in use.
    pub palette: String,
}
