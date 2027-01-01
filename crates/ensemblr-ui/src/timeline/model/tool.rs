//! A tool call, as one ledger line and what it opens to.

use std::path::PathBuf;
use std::time::Duration;

use ensemblr_lang::Msg;
use gpui::SharedString;

use super::{DiffLine, Picture};

/// A tool call.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    /// What kind of tool it is: its icon and how its input opens.
    pub kind: ToolKind,
    /// The words that lead the line, in the tense of its state ("Read",
    /// "Running a command"). Under [`super::super::ToolLine::Plain`] they
    /// make one sentence with the target.
    pub verb: SharedString,
    /// The words that follow the target, when the language puts some after
    /// it. `Some` means the line is one message cut around its target
    /// (`ensemblr_lang::split_at_target`): `verb` then holds its own
    /// spacing and the line is `verb`, the target, `verb_after`. `None`
    /// means `verb` and the target, a space apart.
    pub verb_after: Option<SharedString>,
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
    /// The first line this call is about, numbered from one when known.
    pub line: Option<u32>,
    /// The picture it read, when it is an image read
    /// ([`super::super::image_read`]): its line shows the image icon and
    /// opens to the picture.
    pub image: Option<ReadImage>,
    /// Whether its command can go to the background while it runs.
    pub to_background: ToBackground,
    /// Whether the user opened it.
    pub open: bool,
}

/// Whether a running call offers to move its command to the background.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ToBackground {
    /// It doesn't.
    #[default]
    No,
    /// The user can move it.
    Offered,
    /// The user asked, and the answer is on its way.
    Asked,
}

/// How much of a call's output an opened line shows, in bytes.
pub const OUTPUT_HEAD: usize = 2_048;

/// At most `max` bytes of `text`, cut on a character boundary, and whether
/// it was cut.
#[must_use]
pub fn cut(text: &str, max: usize) -> (&str, bool) {
    let end = text.floor_char_boundary(max);
    (text.get(..end).unwrap_or_default(), end < text.len())
}

impl ToolCall {
    /// A call of `kind` that leads with `verb`, running, with nothing else
    /// known yet.
    #[must_use]
    pub fn new(kind: ToolKind, verb: impl Into<SharedString>) -> Self {
        Self {
            kind,
            verb: verb.into(),
            verb_after: None,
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
            line: None,
            image: None,
            to_background: ToBackground::No,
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
    /// An operation of the Ensemblr Control layer.
    Control {
        /// The operation family's glyph.
        icon: ControlIcon,
        /// The chat tab this operation can name.
        tab: Option<Box<ChatTab>>,
    },
    /// Starts a sub-agent.
    SubAgent,
    /// Cuts, merges back or discards a child worktree: the fork glyph.
    Worktree,
    /// Keeps the agent's task list.
    Tasks,
    /// Anything else.
    Other,
}

/// A chat tab referred to by an Ensemblr call.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChatTab {
    /// The identifier handed back when the title is pressed.
    pub id: SharedString,
    /// The title to show, if known.
    pub title: Option<SharedString>,
    /// Whether the user can focus the tab now.
    pub open: bool,
}

impl ChatTab {
    /// Makes a reference with the known `id` and possible `title`, before checking availability.
    #[must_use]
    pub fn new(id: impl Into<SharedString>, title: Option<SharedString>) -> Self {
        Self {
            id: id.into(),
            title,
            open: false,
        }
    }
}

/// The glyph associated with an Ensemblr Control operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlIcon {
    Agent,
    FollowUp,
    Wait,
    Report,
    Tab,
    Naming,
    Terminal,
    Queue,
    Workspace,
    Worktree,
    Diff,
    Review,
    PullRequest,
    Linear,
    Settings,
    Model,
    Memory,
    Concierge,
    Question,
    Plan,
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
    /// Waiting for the user to allow it: the diamond and "Waiting for you",
    /// then for how long when `duration` says.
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

/// A picture a call read, as its opened line shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadImage {
    /// The file's name, under the picture or in its placeholder.
    pub name: SharedString,
    /// What shows of it.
    pub shown: ImageShown,
    /// Whether the call's raw Details are open under the picture.
    pub details_open: bool,
}

/// What an image read shows of its picture.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageShown {
    /// Being found or read: a quiet line until it is.
    Loading,
    /// The picture, made small enough to draw.
    Picture {
        /// The picture to draw.
        picture: Picture,
        /// Where it is, for the system's viewer a click opens it in.
        path: PathBuf,
        /// Its own size in pixels, before it was made smaller.
        size: (u32, u32),
    },
    /// It can't show: a placeholder names it and says why.
    Unshown {
        /// Why, in plain words.
        reason: Why,
    },
}

/// Why a picture isn't shown: the app's own words, which follow the
/// language on screen, or the reason a daemon sent, which is text of one
/// instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// A message of the app's catalogue, read each time it is drawn.
    Said(Msg),
    /// Words that arrived as text.
    Told(SharedString),
}

impl Why {
    /// The words to draw, in the language on screen.
    #[must_use]
    pub fn text(&self) -> SharedString {
        match self {
            Self::Said(msg) => msg.get().into(),
            Self::Told(text) => text.clone(),
        }
    }
}

impl From<Msg> for Why {
    /// A message of the catalogue.
    fn from(msg: Msg) -> Self {
        Self::Said(msg)
    }
}

impl From<SharedString> for Why {
    /// Words that arrived as text.
    fn from(text: SharedString) -> Self {
        Self::Told(text)
    }
}
