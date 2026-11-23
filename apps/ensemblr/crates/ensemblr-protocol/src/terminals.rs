//! Terminals on the wire (phase 9, ADR 0114): the requests behind
//! [`crate::Request::Terminal`], their answers behind
//! [`crate::Response::Terminal`], the codes behind
//! [`crate::Failure::Terminal`], and the dock a Workspace's detail carries.
//!
//! Each nests in its shared enum under a tag of its own, which no field
//! takes: `{"type":"terminal","request":"stop","terminal":"…"}`,
//! `{"type":"terminal","answer":"copied","text":"…"}`,
//! `{"code":"terminal","problem":"conflict","holder":"…"}`.
//!
//! A client follows a terminal it shows with [`TerminalRequest::Subscribe`]
//! and gets [`crate::Update::TerminalFrame`]s, the changed rows coalesced to
//! at most one per frame, until it unsubscribes. A terminal it doesn't show
//! costs it one [`TerminalInfo`] in the detail.

use ensemblr_core::{WorkspaceId, WorktreeId};
use ensemblr_core::terminal::{
    CellPx, Frame, GridSize, Input, Mods, Palette, ScrollOp, Secret, SelectOp, SpawnFailure,
    TerminalFont, TerminalId, TerminalKind, TerminalState,
};
use serde::{Deserialize, Serialize};

/// A request about terminals. The comment on each names the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case")]
pub enum TerminalRequest {
    /// Start a terminal in a live Workspace →
    /// [`TerminalResponse::Started`].
    Start {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What to start.
        start: StartTerminal,
        /// The Child worktree a Shell, a command or the setup script runs
        /// in; `None` for the root worktree. The Run slot stays in the
        /// root.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<WorktreeId>,
    },
    /// Stop a terminal; with `close`, also take its tab away →
    /// `Done`. Script tabs stay: closing one only stops it.
    Stop {
        /// The terminal.
        terminal: TerminalId,
        /// Remove the tab too.
        #[serde(default)]
        close: bool,
    },
    /// A Workspace's terminals → [`TerminalResponse::List`].
    List {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// Follow a terminal on screen at `size` → [`TerminalResponse::Subscribed`]
    /// with a full frame, then `terminal_frame` updates.
    Subscribe {
        /// The terminal.
        terminal: TerminalId,
        /// The grid the client has room for.
        size: GridSize,
        /// One cell's size in pixels.
        cell: CellPx,
        /// The colours it draws in, for a program that asks.
        palette: Option<Palette>,
    },
    /// Act on a terminal → `Done`, or [`TerminalResponse::Copied`] for
    /// `copy` and [`TerminalResponse::Answered`] for `answer_prompt`.
    Op {
        /// The terminal.
        terminal: TerminalId,
        /// What to do.
        op: TerminalOp,
    },
    /// The last `lines` lines as text, with SGR when `ansi` →
    /// [`TerminalResponse::Text`]: the CLI's snapshot, and phase 12's
    /// `read_terminal_output`.
    Read {
        /// The terminal.
        terminal: TerminalId,
        /// Keep the SGR sequences.
        #[serde(default)]
        ansi: bool,
        /// How many lines, from the end; at most 10 000.
        lines: u32,
    },
}

/// What to start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StartTerminal {
    /// Another Shell.
    Shell,
    /// Another Shell, with `line` typed at it and a return after: the
    /// composer's `!` (ADR 0188). Its tab comes to the front in the apps
    /// showing its Workspace. A blank line is refused as an invalid
    /// `line`.
    Command {
        /// The command, as the user wrote it after the `!`.
        line: String,
    },
    /// The setup script, even when its fingerprint is unchanged.
    Setup,
    /// A run script: the default when `script` is `None`. One already
    /// running is refused with `conflict`, unless `restart`, which stops it
    /// first.
    Run {
        /// Its name.
        script: Option<String>,
        /// Replace the one running.
        #[serde(default)]
        restart: bool,
    },
}

/// Something to do to a terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum TerminalOp {
    /// Type, paste, click or focus: a Shell only.
    Input {
        /// What.
        input: Input,
    },
    /// The client has room for another size now.
    Resize {
        /// The grid.
        size: GridSize,
        /// One cell's size in pixels.
        cell: CellPx,
    },
    /// Scroll through the history.
    Scroll {
        /// How.
        scroll: ScrollOp,
    },
    /// The wheel over a cell; the daemon decides what it means.
    Wheel {
        /// Notches; positive goes back.
        lines: i32,
        /// The cell's line on screen.
        line: u16,
        /// Its column.
        col: u16,
        /// The modifiers held.
        #[serde(default)]
        mods: Mods,
    },
    /// Change the selection.
    Select {
        /// How.
        select: SelectOp,
    },
    /// The selected text → [`TerminalResponse::Copied`].
    Copy,
    /// Answer a script's password prompt → [`TerminalResponse::Answered`].
    /// The connection's log names the variant only.
    AnswerPrompt {
        /// The password.
        value: Secret,
    },
}

/// The answer to a [`TerminalRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum TerminalResponse {
    /// A terminal started, or was already running and now runs again.
    Started {
        /// It, as it is now.
        info: TerminalInfo,
    },
    /// A Workspace's terminals, in the dock's order.
    List {
        /// The terminals.
        terminals: Vec<TerminalInfo>,
    },
    /// A terminal subscription opened.
    Subscribed {
        /// Its first frame: the whole screen.
        frame: Box<Frame>,
    },
    /// The selected text; `None` when nothing is selected.
    Copied {
        /// The text.
        text: Option<String>,
    },
    /// Whether the prompt took the answer: `false` when it had closed
    /// first, and nothing was sent.
    Answered {
        /// Whether it did.
        answered: bool,
    },
    /// A terminal's text.
    Text {
        /// The text.
        text: String,
    },
}

/// Why a terminal request failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum TerminalFailure {
    /// No such terminal.
    #[error("no terminal {terminal}")]
    UnknownTerminal {
        /// The id asked for.
        terminal: TerminalId,
    },
    /// One of that kind runs already in the Workspace: a setup or a run
    /// script.
    #[error("terminal {holder} already runs one")]
    Conflict {
        /// The terminal holding the slot.
        holder: TerminalId,
    },
    /// No layer sets a setup script.
    #[error("no setup script is configured")]
    NoSetupScript,
    /// `.ensemblr/settings.toml` has no run scripts.
    #[error("no run scripts are configured")]
    NoRunScripts,
    /// No run script has that name.
    #[error("no run script {name:?}")]
    UnknownRunScript {
        /// The name asked for.
        name: String,
    },
    /// The run script's `available_in` leaves this Machine out.
    #[error("{name:?} isn't available on this machine")]
    NotAvailableLocally {
        /// Its name.
        name: String,
    },
    /// A script's terminal takes no typing.
    #[error("the terminal is read only")]
    ReadOnly,
    /// The terminal's process has ended.
    #[error("the terminal's process has ended")]
    Exited,
    /// The terminal can't take more input yet.
    #[error("the terminal is busy")]
    Busy,
    /// The paste is over the limit, so none of it was sent.
    #[error("the paste is over {limit} bytes")]
    PasteTooLarge {
        /// The limit, in bytes.
        limit: u32,
    },
    /// The terminal's process didn't start.
    #[error("the terminal didn't start ({failure:?})")]
    SpawnFailed {
        /// Why.
        failure: SpawnFailure,
    },
}

/// One terminal, as the dock shows it while it isn't on screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalInfo {
    /// Its id.
    pub id: TerminalId,
    /// What it runs.
    pub kind: TerminalKind,
    /// Whether it runs.
    pub state: TerminalState,
    /// The title its program set: one line of at most 80 characters.
    pub title: Option<String>,
    /// The password prompt a script waits at.
    pub prompt: Option<String>,
    /// The port a run script listens on.
    pub port: Option<u16>,
    /// It came back after a daemon restart: the history above the rule is
    /// the last run's.
    pub restored: bool,
    /// The program a Shell runs in its foreground now (`bun`, `vim`), when
    /// it isn't the Shell itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The Child worktree it runs in; `None` for the root worktree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<WorktreeId>,
}

/// A program that runs in a Workspace's dock, as its summary carries it
/// for the sidebar's row: a Run script, or what a Shell runs in its
/// foreground. The setup script isn't one: the row says it already.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Running {
    /// A Run script.
    RunScript {
        /// Its name, the `[scripts.run.<name>]` key.
        script: String,
        /// The port it listens on, once one is seen.
        port: Option<u16>,
    },
    /// A Shell's foreground program.
    Shell {
        /// The Shell's place among the Workspace's Shells, from 1.
        ordinal: u16,
        /// The program (`bun`, `vim`).
        command: String,
    },
}

/// A Workspace's dock, in its detail.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dock {
    /// Its terminals, in the dock's order: setup, the run scripts', then
    /// the Shells as they started.
    pub terminals: Vec<TerminalInfo>,
    /// The font they draw in, from `config.json`.
    pub font: TerminalFont,
}
