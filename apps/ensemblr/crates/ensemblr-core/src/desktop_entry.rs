//! The `.desktop` files Open in finds its editors, terminals and file
//! managers from on Linux (phase 15 §1.12; Ensemblr 0.2 ADR 0028; the
//! freedesktop Desktop Entry specification): parsed, classified, and their
//! `Exec` line expanded for one path. The daemon reads the files and
//! launches; this is the pure part.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// What an Open in target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    /// A text editor or an IDE.
    Editor,
    /// A terminal emulator.
    Terminal,
    /// A file manager.
    FileManager,
}

/// The `[Desktop Entry]` group of one file, the keys Open in reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    /// `Name`, unlocalized.
    pub name: String,
    /// `Exec`, as written.
    pub exec: String,
    /// `Icon`: a theme icon's name or an absolute path.
    pub icon: Option<String>,
    /// `Categories`.
    pub categories: Vec<String>,
    /// `NoDisplay=true`.
    pub no_display: bool,
    /// `Hidden=true`.
    pub hidden: bool,
    /// `TryExec`.
    pub try_exec: Option<String>,
    /// `Terminal=true`: it runs inside a terminal.
    pub terminal: bool,
}

/// The entry `text` holds, if it is an application entry Open in can use.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder B writes the parser"
)]
pub fn parse(text: &str) -> Option<DesktopEntry> {
    let _ = text;
    unimplemented!("phase 15, Builder B")
}

/// What `entry` is, by its categories: `TextEditor`, `IDE` or
/// `Development` an editor, `TerminalEmulator` a terminal, `FileManager` a
/// file manager; anything else none.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder B writes the classes"
)]
pub fn classify(entry: &DesktopEntry) -> Option<TargetKind> {
    let _ = entry;
    unimplemented!("phase 15, Builder B")
}

/// `exec`'s argv to open `path`: `%f %F %u %U` become the path, `%i`
/// `--icon <icon>` when there is one, `%c` the name, `%k` the file's
/// location, `%%` a percent sign; a line with no file code gets the path
/// appended.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder B writes the expansion"
)]
pub fn expand_exec(entry: &DesktopEntry, file: &Path, path: &Path) -> Vec<String> {
    let _ = (entry, file, path);
    unimplemented!("phase 15, Builder B")
}
