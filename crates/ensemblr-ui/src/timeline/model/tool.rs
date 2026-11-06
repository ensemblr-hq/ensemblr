//! A tool call, as one ledger line and what it opens to.

use std::path::PathBuf;
use std::time::Duration;

use gpui::SharedString;

use super::DiffLine;

/// A tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    /// What kind of tool it is: its icon and how its input opens.
    pub kind: ToolKind,
    /// The words that lead the line, in the tense of its state ("Read",
    /// "Running a command"). Under [`super::super::ToolLine::Plain`] they
    /// make one sentence with the target.
    pub verb: SharedString,
    /// What it acted on, when the line names it.
    pub target: Option<SharedString>,
    /// The tooltip over the target: a path in full.
    pub target_full: Option<SharedString>,
    /// Where it is.
    pub state: CallState,
    /// How long it ran, when known.
    pub duration: Option<Duration>,
    /// Lines added and removed, for an edit or a write.
    pub counts: Option<(usize, usize)>,
    /// Its input.
    pub input: CallInput,
    /// The start of its output, once it has one.
    pub output_head: Option<SharedString>,
    /// Whether the output was cut to [`OUTPUT_HEAD`].
    pub output_cut: bool,
    /// What its result shows beyond text, under a preset that draws it.
    pub rich: Option<RichResult>,
    /// The file it read, wrote or edited, for the app's file menu.
    pub file: Option<PathBuf>,
    /// Whether the user opened it.
    pub open: bool,
}

/// How much of a call's output an opened line shows, in bytes.
pub const OUTPUT_HEAD: usize = 2_048;

impl ToolCall {
    /// A call of `kind` that leads with `verb`, running, with nothing else
    /// known yet.
    #[must_use]
    pub fn new(kind: ToolKind, verb: impl Into<SharedString>) -> Self {
        Self {
            kind,
            verb: verb.into(),
            target: None,
            target_full: None,
            state: CallState::Running,
            duration: None,
            counts: None,
            input: CallInput::None,
            output_head: None,
            output_cut: false,
            rich: None,
            file: None,
            open: false,
        }
    }
}

/// What kind of tool a call is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolKind {
    /// Reads a file.
    Read,
    /// Writes a file.
    Write,
    /// Edits a file.
    Edit,
    /// Searches files or text.
    Search,
    /// Runs a command.
    Shell,
    /// Fetches or searches the web.
    Web,
    /// A tool an MCP server serves.
    Mcp {
        /// The server, as the app names it.
        server: SharedString,
    },
    /// Starts a sub-agent.
    SubAgent,
    /// Keeps the agent's task list.
    Tasks,
    /// Anything else.
    Other,
}

/// Where a call is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallState {
    /// Under way: the working mark in the duration's place.
    Running,
    /// Done: no mark.
    Done,
    /// Failed: the triangle, and why in its opened detail.
    Failed {
        /// Why, when the call said.
        reason: Option<SharedString>,
    },
    /// Refused before it ran, by the user or a rule: quiet, no failure of
    /// the agent's.
    Refused,
    /// Waiting for the user to allow it: the diamond and "Waiting for you".
    AwaitingApproval,
    /// Its turn ended first: a ring.
    Stopped,
}

impl CallState {
    /// Whether the call failed.
    #[must_use]
    pub const fn is_failed(&self) -> bool {
        matches!(self, Self::Failed { .. })
    }
}

/// A call's input, as an opened line shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallInput {
    /// A shell command.
    Command(SharedString),
    /// An edit or a write, as a compact −/+ diff.
    Diff(Vec<DiffLine>),
    /// A URL or a query.
    Url(SharedString),
    /// Anything else, as pretty JSON.
    Json(SharedString),
    /// Nothing to show.
    None,
}

/// What a result shows beyond text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RichResult {
    /// The file's change, as a −/+ diff.
    Diff(Vec<DiffLine>),
    /// A test run's outcome.
    Tests(TestRun),
}

/// A test run's outcome.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestRun {
    /// How many passed.
    pub passed: usize,
    /// How many failed.
    pub failed: usize,
    /// The ones that failed, by name.
    pub failures: Vec<SharedString>,
}
