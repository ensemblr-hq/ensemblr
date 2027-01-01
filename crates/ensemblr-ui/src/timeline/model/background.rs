//! How a background task ended, as one ledger line and what it opens to.

use std::time::Duration;

use gpui::SharedString;

/// A background task that ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundEnd {
    /// The glyph of its kind, an asset's path.
    pub icon: &'static str,
    /// What ended and how ("The shell command failed").
    pub label: SharedString,
    /// What the task was called, on one line: cut where the line is narrow.
    pub name: Option<SharedString>,
    /// The tooltip over the line, for a name cut short: the name whole.
    pub name_full: SharedString,
    /// The task's id, under the name in the tooltip.
    pub task: SharedString,
    /// Whether it failed: the line takes the failed ink.
    pub failed: bool,
    /// Why it failed, on one line, under the line while it is closed.
    pub reason: Option<SharedString>,
    /// Its exit code, in words, at the line's end: on a failed line, and on
    /// any other once it is open.
    pub exit: Option<SharedString>,
    /// How long it ran, when known.
    pub duration: Option<Duration>,
    /// The command it ran, when known.
    pub command: Option<SharedString>,
    /// What it reported, when that says more than the line.
    pub report: Option<SharedString>,
    /// The end of what it printed, when it printed anything that was kept.
    pub output: Option<SharedString>,
    /// What to know about the output: that earlier output was cut, that
    /// there was none, or that none was kept.
    pub output_note: Option<SharedString>,
    /// Whether the user opened it.
    pub open: bool,
}
