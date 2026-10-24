//! The Ensemblr daemon's terminals (phase 9, ADR 0114): a PTY each, opened
//! with `portable-pty`, whose output feeds an `alacritty_terminal` grid the
//! daemon owns. Closing the app stops none of them.
//!
//! - A reader thread per terminal takes the PTY's output through its
//!   [`Redactor`](ensemblr_core::terminal::Redactor), parses it into the
//!   grid and runs the detectors: the password prompt on a script's cursor
//!   line, the address a run script listens on, the window title. It only
//!   marks the terminal dirty; nothing is encoded for a terminal nobody
//!   watches, so a hidden one costs its parsing and nothing more.
//! - A client that shows a terminal holds a [`Watcher`], and its
//!   connection's flusher asks it for a frame when it flushes: the rows
//!   that changed since that watcher's last frame, folded from the grid's
//!   damage, within [`FRAME_BUDGET`] bytes, the rest owed to the next one.
//!   A slow client gets fewer, larger frames, never a queue.
//! - A writer thread per terminal takes input, already encoded against
//!   the grid's modes (`ensemblr_core::terminal::encode`), through a
//!   bounded queue.
//! - The exit comes from waiting on the child, not from the reader's end
//!   of file, so a script that leaves a background process holding the
//!   PTY still ends.
//!
//! No async runtime: [`Terminal::exited`] is a `tokio::sync::watch`, which
//! needs none. No unsafe code: signals go through rustix.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::terminal::{
    CellPx, Frame, GridSize, Input, Mods, Palette, Redactor, ScrollOp, Secret, SelectOp,
    SpawnFailure, TerminalId, TerminalState,
};
use tokio::sync::watch;

/// The most bytes of rows a frame carries, roughly as encoded; the rows
/// past it go in the next frame. Keeps every frame well under the wire's
/// 16 MiB, whatever a program draws.
pub const FRAME_BUDGET: usize = 2 * 1024 * 1024;

/// How long a stopped terminal's process group gets after `SIGTERM` or
/// `SIGHUP` before `SIGKILL`.
pub const STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(3);

/// What to start, and how.
#[derive(Debug)]
pub struct SpawnSpec {
    /// Its id, kept across restarts for a Shell or a Terminal agent.
    pub id: TerminalId,
    /// What to run.
    pub program: Program,
    /// Where: the worktree.
    pub cwd: PathBuf,
    /// The environment, over the daemon's own: `Some` sets a variable,
    /// `None` removes it. The daemon's terminal environment builder makes
    /// it, never phase 4's `spawn::command`, whose quieting variables
    /// mustn't reach a terminal.
    pub env: Vec<(OsString, Option<OsString>)>,
    /// Its first size: [`GridSize::DEFAULT`] until someone shows it.
    pub size: GridSize,
    /// The scrollback, in bytes of cells (`config.json`'s megabytes).
    pub scrollback_bytes: usize,
    /// A script: input is refused and the password prompt detector runs.
    pub read_only: bool,
    /// A run script: the listening address detector runs.
    pub detect_port: bool,
    /// Saved scrollback, as ANSI text, fed to the grid before the child's
    /// first output.
    pub history: Option<Vec<u8>>,
    /// What to take out of the output: [`Redactor::none`] until phase 14.
    pub redactor: Redactor,
}

/// The program a terminal runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Program {
    /// The user's login shell, started as one (`argv[0]` `-zsh`).
    LoginShell {
        /// The shell.
        shell: PathBuf,
    },
    /// A repository's script, `[shell, "-c", command]`, under a POSIX shell.
    Script {
        /// The shell.
        shell: PathBuf,
        /// The script.
        command: String,
    },
    /// A program and its arguments: a Terminal agent.
    Argv(Vec<OsString>),
}

/// What a terminal's status line shows: the dock's tab mark and title, a
/// script's prompt, a run's port.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// Whether it runs.
    pub state: TerminalState,
    /// The title its program set, on one line of at most 80 characters.
    pub title: Option<String>,
    /// The password prompt a script waits at.
    pub prompt: Option<String>,
    /// The port a run script listens on, the first one it printed.
    pub port: Option<u16>,
}

/// Called on the reader's thread whenever a terminal's [`Status`] changes.
pub type OnStatus = Arc<dyn Fn(TerminalId, &Status) + Send + Sync>;

/// Called, from any thread, when a watcher's terminal has something new for
/// it: the watcher's flusher should ask for a frame. Cheap and never
/// blocking.
pub type OnDirty = Arc<dyn Fn() + Send + Sync>;

/// How to stop a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopHow {
    /// `SIGTERM` to its process group, `SIGKILL` after [`STOP_GRACE`]:
    /// Stop and Restart.
    Term,
    /// `SIGHUP`, then `SIGKILL` after [`STOP_GRACE`]: closing a Shell, and
    /// the daemon stopping.
    Hangup,
}

/// Why a terminal didn't start.
#[derive(Debug, thiserror::Error)]
pub enum SpawnError {
    /// The shell to run it in isn't there.
    #[error("no shell at {}", shell.display())]
    ShellMissing {
        /// The shell.
        shell: PathBuf,
    },
    /// The system wouldn't open a PTY.
    #[error("couldn't open a PTY: {0}")]
    Pty(String),
    /// The program couldn't be started.
    #[error("couldn't start the program: {0}")]
    Exec(String),
}

impl SpawnError {
    /// The code the protocol carries for it.
    #[must_use]
    pub const fn failure(&self) -> SpawnFailure {
        match self {
            Self::ShellMissing { .. } => SpawnFailure::ShellMissing,
            Self::Pty(_) => SpawnFailure::PtyUnavailable,
            Self::Exec(_) => SpawnFailure::ExecFailed,
        }
    }
}

/// Why input wasn't taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InputError {
    /// The terminal runs a script, which takes no typing.
    #[error("the terminal is read only")]
    ReadOnly,
    /// Its process has ended.
    #[error("the terminal's process has ended")]
    Exited,
    /// Its writer's queue is full.
    #[error("the terminal is busy")]
    Busy,
    /// The text is over `ensemblr_core::terminal::MAX_PASTE`.
    #[error("the paste is too large")]
    TooLarge,
}

/// One running terminal. Cheap to clone: clones share it.
#[derive(Debug, Clone)]
pub struct Terminal {
    id: TerminalId,
}

impl Terminal {
    /// Opens a PTY, starts `spec`'s program in it with its own process
    /// group and controlling terminal, and starts its reader, writer and
    /// waiter. `on_status` hears every status change.
    ///
    /// # Errors
    ///
    /// A [`SpawnError`] when the shell is missing, no PTY opens, or the
    /// program won't start.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn spawn(spec: SpawnSpec, on_status: OnStatus) -> Result<Self, SpawnError> {
        drop((spec, on_status));
        unimplemented!("phase 9, Builder A")
    }

    /// Its id.
    #[must_use]
    pub const fn id(&self) -> TerminalId {
        self.id
    }

    /// Its status now.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn status(&self) -> Status {
        unimplemented!("phase 9, Builder A")
    }

    /// A watcher for a client that shows it at `size`, whose first frame is
    /// full. The terminal takes `size` (the last resize wins among
    /// clients); `on_dirty` hears of every change after. Dropping the
    /// watcher stops it; with none left, the grid's damage is never read.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn watch(&self, size: GridSize, cell: CellPx, on_dirty: OnDirty) -> Watcher {
        drop((size, cell, on_dirty));
        unimplemented!("phase 9, Builder A")
    }

    /// Takes input: encoded against the modes the grid has now, scrolled
    /// to the bottom first for a key, text or a paste.
    ///
    /// # Errors
    ///
    /// An [`InputError`] when it runs a script, has ended, is busy, or the
    /// text is too large.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn input(&self, input: Input) -> Result<(), InputError> {
        drop(input);
        unimplemented!("phase 9, Builder A")
    }

    /// Resizes the grid, which reflows, and the PTY, whose foreground
    /// process gets `SIGWINCH`. The size is clamped; an unchanged one does
    /// nothing.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn resize(&self, size: GridSize, cell: CellPx) {
        let _ = (size, cell);
        unimplemented!("phase 9, Builder A")
    }

    /// Scrolls the screen through the history.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn scroll(&self, scroll: ScrollOp) {
        let _ = scroll;
        unimplemented!("phase 9, Builder A")
    }

    /// The wheel over a cell, `lines` notches (positive goes back): mouse
    /// reports for a program that asked and no Shift held, arrow keys on
    /// the alternate screen in alternate-scroll mode, scrolling otherwise.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn wheel(&self, lines: i32, line: u16, col: u16, mods: Mods) {
        let _ = (lines, line, col, mods);
        unimplemented!("phase 9, Builder A")
    }

    /// Changes the selection.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn select(&self, op: SelectOp) {
        let _ = op;
        unimplemented!("phase 9, Builder A")
    }

    /// The selected text, from the grid and its history; `None` with no
    /// selection, or one over 8 MiB, which is logged.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn copy(&self) -> Option<String> {
        unimplemented!("phase 9, Builder A")
    }

    /// Answers the password prompt a script waits at with `value` and a
    /// return, masking its echo, and clears the prompt in the same step
    /// (Ensemblr 0.2 ADR 0078). `false`, sending nothing, when no prompt is
    /// shown or the process has ended. `value` is dropped here.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn answer_prompt(&self, value: Secret) -> bool {
        drop(value);
        unimplemented!("phase 9, Builder A")
    }

    /// The colours a client draws in, for answering a program that asks.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn set_palette(&self, palette: Palette) {
        let _ = palette;
        unimplemented!("phase 9, Builder A")
    }

    /// A new scrollback size, in bytes of cells, from `config.json`.
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn set_scrollback(&self, bytes: usize) {
        let _ = bytes;
        unimplemented!("phase 9, Builder A")
    }

    /// Stops its process group as `how` says, without waiting; see
    /// [`Self::exited`].
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn stop(&self, how: StopHow) {
        let _ = how;
        unimplemented!("phase 9, Builder A")
    }

    /// Its state, which leaves [`TerminalState::Running`] once its process
    /// has ended and the reader has drained what it wrote.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn exited(&self) -> watch::Receiver<TerminalState> {
        unimplemented!("phase 9, Builder A")
    }

    /// The whole grid, history and screen, oldest line first, as ANSI text:
    /// SGR on each change of style, `\r\n` at a row's end, none after a
    /// wrapped row, so it reflows when fed to a grid of another width.
    /// What it holds was redacted on the way in.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn history_ansi(&self) -> Vec<u8> {
        unimplemented!("phase 9, Builder A")
    }

    /// The last `max_lines` lines of history and screen as text, with SGR
    /// when `ansi`: the CLI's snapshot and phase 12's
    /// `read_terminal_output`.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn text(&self, ansi: bool, max_lines: usize) -> String {
        let _ = (ansi, max_lines);
        unimplemented!("phase 9, Builder A")
    }
}

/// One client's view of a terminal. Dropping it unwatches.
#[derive(Debug)]
pub struct Watcher {
    terminal: TerminalId,
}

impl Watcher {
    /// What changed since this watcher's last frame, within
    /// [`FRAME_BUDGET`]; `None` when nothing did.
    #[must_use]
    #[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder A implements")]
    pub fn take_frame(&self) -> Option<Frame> {
        let _ = self.terminal;
        unimplemented!("phase 9, Builder A")
    }
}
