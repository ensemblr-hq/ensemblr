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
//! - A Shell's poller looks at the PTY's foreground job every
//!   [`FOREGROUND_POLL`] and names the program that leads it while it
//!   isn't the Shell's own (`bun`, `vim`): the dock's tab shows it.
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

mod emulator;
mod frames;
mod handler;
mod listen;
mod pty;
mod serialize;
mod strings;
mod sync;

use std::ffi::OsString;
use std::fmt;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TrySendError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use ensemblr_core::terminal::{
    CellPx, Frame, GridSize, Input, MAX_PASTE, Mods, Palette, Redactor, ScrollOp, Secret, SelectOp,
    SpawnFailure, TerminalId, TerminalState,
};
use portable_pty::MasterPty;
use rustix::process::Signal;
use tokio::sync::watch;

use emulator::{Changed, Emulator};

/// The most bytes of rows a frame carries, roughly as encoded; the rows
/// past it go in the next frame. Keeps every frame well under the wire's
/// 16 MiB, whatever a program draws.
pub const FRAME_BUDGET: usize = 2 * 1024 * 1024;

/// How long a stopped terminal's process group gets after `SIGTERM` or
/// `SIGHUP` before `SIGKILL`.
pub const STOP_GRACE: Duration = Duration::from_secs(3);

/// What to start, and how.
pub struct SpawnSpec {
    /// Its id, kept across restarts for a Shell.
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

impl fmt::Debug for SpawnSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpawnSpec")
            .field("id", &self.id)
            .field("program", &self.program)
            .field("cwd", &self.cwd)
            .field("env_entries", &self.env.len())
            .field("size", &self.size)
            .field("scrollback_bytes", &self.scrollback_bytes)
            .field("read_only", &self.read_only)
            .field("detect_port", &self.detect_port)
            .field("history_bytes", &self.history.as_ref().map(Vec::len))
            .field("redactor", &self.redactor)
            .finish()
    }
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
    /// The program a Shell runs in its foreground, when it isn't the Shell.
    pub command: Option<String>,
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

/// How many writes may wait for a terminal's writer.
const WRITER_QUEUE: usize = 64;
/// How many input bytes may wait for the writer: one largest paste and keys.
pub(crate) const WRITER_BYTES: usize = 2 * MAX_PASTE;
/// The most bytes the writer hands the PTY at once.
const WRITE_CHUNK: usize = 32 * 1024;
/// How much the reader takes from the PTY at once.
const READ_CHUNK: usize = 64 * 1024;
/// How long the exit waits for the reader to drain what the program wrote.
const DRAIN: Duration = Duration::from_millis(200);
/// How often a Shell's foreground job is looked at: one `ioctl`, and the
/// leader's name read only when the job changed.
pub const FOREGROUND_POLL: Duration = Duration::from_millis(500);
/// Grace for a submitted line once the shell owns the foreground.
const SUBMITTED_LINE_LIMIT: Duration = Duration::from_secs(5);
/// A submitted line stays held while a foreground job can still read it.
const SUBMITTED_TO_JOB: u64 = u64::MAX;

/// One running terminal. Cheap to clone: clones share it.
#[derive(Clone)]
pub struct Terminal {
    id: TerminalId,
    inner: Arc<Inner>,
}

/// What a terminal's threads and its handles share.
pub(crate) struct Inner {
    id: TerminalId,
    read_only: bool,
    /// The grid and its watchers. Never held across a wait.
    emu: Mutex<Emulator>,
    /// Taken after `emu` when both are.
    status: Mutex<Status>,
    /// Signalled when the process has ended, and when the reader has.
    ended: Condvar,
    /// The reader runs: something still holds the PTY, in the program's
    /// group unless it left it.
    reading: AtomicBool,
    /// The program's process has been reaped: its group's id may be
    /// someone else's now, so nothing is signalled. Held while signalling.
    reaped: Mutex<bool>,
    on_status: OnStatus,
    master: Mutex<Box<dyn MasterPty + Send>>,
    /// The program's process group: its own pid, after `setsid`.
    group: Option<i32>,
    /// Origin for monotonic timestamps in `submitted_until`.
    started: Instant,
    /// Pending line's deadline since `started`, zero, or `SUBMITTED_TO_JOB`.
    submitted_until: AtomicU64,
    /// Submitted-line grace in nanoseconds, replaceable by clock-free tests.
    submitted_line_limit: AtomicU64,
    /// Foreground observation interval; tests can hold the poller out of a handoff.
    foreground_poll: Duration,
    exit: watch::Sender<TerminalState>,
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
    pub fn spawn(spec: SpawnSpec, on_status: OnStatus) -> Result<Self, SpawnError> {
        Self::spawn_with_timing(spec, on_status, SUBMITTED_LINE_LIMIT, FOREGROUND_POLL)
    }

    /// Starts `spec` with `on_status`, submitted-line `grace` and foreground `poll` timing.
    ///
    /// # Errors
    /// Returns the PTY, executable or thread-start error when a terminal cannot start.
    fn spawn_with_timing(
        spec: SpawnSpec,
        on_status: OnStatus,
        grace: Duration,
        poll: Duration,
    ) -> Result<Self, SpawnError> {
        let size = spec.size.clamp();
        let opened = pty::open(&spec, size)?;
        let SpawnSpec {
            id,
            scrollback_bytes,
            read_only,
            detect_port,
            history,
            redactor,
            ..
        } = spec;
        let mut emulator = Emulator::new(size, scrollback_bytes, redactor, read_only, detect_port);
        if let Some(history) = history {
            emulator.preload(&history);
        }
        let (input, queued) = mpsc::sync_channel(WRITER_QUEUE);
        emulator.writer = Some(input);
        let group = opened
            .child
            .process_id()
            .and_then(|pid| i32::try_from(pid).ok());
        let inner = Arc::new(Inner {
            id,
            read_only,
            emu: Mutex::new(emulator),
            status: Mutex::new(Status::default()),
            ended: Condvar::new(),
            reading: AtomicBool::new(true),
            reaped: Mutex::new(false),
            on_status,
            master: Mutex::new(opened.master),
            group,
            started: Instant::now(),
            submitted_until: AtomicU64::new(0),
            submitted_line_limit: AtomicU64::new(
                u64::try_from(grace.as_nanos()).unwrap_or(u64::MAX),
            ),
            foreground_poll: poll,
            exit: watch::channel(TerminalState::Running).0,
        });
        let started = inner.start_threads(opened.reader, opened.writer, opened.child, queued);
        if let Err(error) = started {
            pty::signal(group, Signal::KILL);
            return Err(SpawnError::Pty(error.to_string()));
        }
        Ok(Self { id, inner })
    }

    /// Its id.
    #[must_use]
    pub const fn id(&self) -> TerminalId {
        self.id
    }

    /// Its status now.
    #[must_use]
    pub fn status(&self) -> Status {
        lock(&self.inner.status).clone()
    }

    /// Whether a program other than the login shell owns this PTY's foreground now.
    #[must_use]
    pub fn has_foreground_job(&self) -> bool {
        self.inner
            .foreground()
            .is_some_and(|leader| Some(leader) != self.inner.group)
    }

    /// Whether a foreground job or a recently submitted line could be stopped by Restart.
    #[must_use]
    pub fn has_restart_work(&self) -> bool {
        self.has_foreground_job()
            || self.inner.submitted_until.load(Ordering::Relaxed)
                > self.inner.elapsed_nanos(Duration::ZERO)
    }

    /// A watcher for a client that shows it at `size`, whose first frame is
    /// full. The terminal takes `size` (the last resize wins among
    /// clients); `on_dirty` hears of every change after. Dropping the
    /// watcher stops it; with none left, the grid's damage is never read.
    #[must_use]
    pub fn watch(&self, size: GridSize, cell: CellPx, on_dirty: OnDirty) -> Watcher {
        self.resize(size, cell);
        let slot = lock(&self.inner.emu).watch(on_dirty);
        Watcher {
            terminal: self.id,
            inner: Arc::downgrade(&self.inner),
            slot,
        }
    }

    /// Takes input: encoded against the modes the grid has now, scrolled
    /// to the bottom first for a key, text or a paste.
    /// Keeps submission and delivery ordered under the existing grid lock.
    ///
    /// # Errors
    ///
    /// An [`InputError`] when it runs a script, has ended, is busy, or the
    /// text is too large.
    pub fn input(&self, input: Input) -> Result<(), InputError> {
        if self.inner.read_only {
            return Err(InputError::ReadOnly);
        }
        if let Input::Text(text) | Input::Paste(text) = &input
            && text.len() > MAX_PASTE
        {
            return Err(InputError::TooLarge);
        }
        let mut emu = lock(&self.inner.emu);
        let can_submit = match &input {
            Input::Text(_) | Input::Key { .. } => true,
            Input::Paste(_) => !emu.modes().bracketed_paste,
            Input::Mouse(_) | Input::Focus(_) => false,
        };
        let mut bytes = Vec::new();
        emu.encode(input, &mut bytes);
        let submission = (can_submit && bytes.iter().any(|byte| matches!(byte, b'\r' | b'\n')))
            .then(|| {
                let master = lock(&self.inner.master);
                let until = if master
                    .process_group_leader()
                    .is_some_and(|leader| Some(leader) != self.inner.group)
                {
                    SUBMITTED_TO_JOB
                } else {
                    self.inner.submission_deadline()
                };
                let prior = self.inner.submitted_until.swap(until, Ordering::Relaxed);
                (until, prior)
            });
        let result = send(&emu, bytes, WRITER_BYTES);
        if result.is_err()
            && let Some((until, prior)) = submission
        {
            self.inner.replace_submission(until, prior);
        }
        result
    }

    /// Resizes the grid, which reflows, and the PTY, whose foreground
    /// process gets `SIGWINCH`. The size is clamped; an unchanged one, cell
    /// pixels included, does nothing.
    pub fn resize(&self, size: GridSize, cell: CellPx) {
        let size = size.clamp();
        // Held through the PTY's resize, so two clients' resizes reach the
        // grid and the PTY in the same order.
        let mut emu = lock(&self.inner.emu);
        if !emu.resize(size, cell) {
            return;
        }
        let pty = pty::pty_size(size, cell.width, cell.height);
        if let Err(error) = lock(&self.inner.master).resize(pty) {
            tracing::debug!(%error, "couldn't resize a terminal's PTY");
        }
        drop(emu);
    }

    /// Scrolls the screen through the history.
    pub fn scroll(&self, scroll: ScrollOp) {
        lock(&self.inner.emu).scroll(scroll);
    }

    /// The wheel over cell (`line`, `col`), `lines` notches (positive goes
    /// back), with `mods` held: mouse reports for a program that asked and no
    /// Shift held, arrow keys on the alternate screen in alternate-scroll
    /// mode, scrolling otherwise. A read-only terminal takes no input, so it
    /// always scrolls, whatever its program asked for.
    pub fn wheel(&self, lines: i32, line: u16, col: u16, mods: Mods) {
        let mut emu = lock(&self.inner.emu);
        if self.inner.read_only {
            emu.scroll(ScrollOp::Lines(lines));
            return;
        }
        let mut bytes = Vec::new();
        emu.wheel(lines, (line, col), mods, &mut bytes);
        let _unsent = send(&emu, bytes, WRITER_BYTES);
    }

    /// Changes the selection.
    pub fn select(&self, op: SelectOp) {
        lock(&self.inner.emu).select(op);
    }

    /// The selected text, from the grid and its history; `None` with no
    /// selection, or one over 8 MiB, which is logged.
    #[must_use]
    pub fn copy(&self) -> Option<String> {
        lock(&self.inner.emu).copy()
    }

    /// Answers the password prompt a script waits at with `value` and a
    /// return, masking its echo, and clears the prompt in the same step
    /// (Ensemblr 0.2 ADR 0078). `false`, sending nothing, when no prompt is
    /// shown or the process has ended. `value` is dropped here.
    #[must_use]
    pub fn answer_prompt(&self, value: Secret) -> bool {
        let status = {
            let mut emu = lock(&self.inner.emu);
            if lock(&self.inner.status).state != TerminalState::Running || !emu.answer(&value) {
                return false;
            }
            // Under the grid's lock, so the reader's next step comes after.
            self.inner.fold(Changed {
                prompt: Some(None),
                ..Changed::default()
            })
        };
        drop(value);
        self.inner.tell(status);
        true
    }

    /// The colours a client draws in, for answering a program that asks.
    pub fn set_palette(&self, palette: Palette) {
        let mut emu = lock(&self.inner.emu);
        if emu.palette != Some(palette) {
            emu.palette = Some(palette);
            emu.redraw();
        }
    }

    /// A new scrollback size, in bytes of cells, from `config.json`.
    pub fn set_scrollback(&self, bytes: usize) {
        lock(&self.inner.emu).set_scrollback(bytes);
    }

    /// Stops its process group as `how` says, without waiting; see
    /// [`Self::exited`]. Its foreground job, which an interactive shell
    /// puts in a group of its own, gets the signal too, and `SIGKILL`
    /// follows after [`STOP_GRACE`] for what hasn't ended. A script that
    /// has exited but left a process holding the PTY is stopped too; once
    /// nothing holds it, nothing is signalled.
    pub fn stop(&self, how: StopHow) {
        if self.inner.settled() {
            return;
        }
        self.inner.signal(match how {
            StopHow::Term => Signal::TERM,
            StopHow::Hangup => Signal::HUP,
        });
        let inner = Arc::clone(&self.inner);
        let killer = thread::Builder::new()
            .name(thread_name("k", self.id))
            .spawn(move || {
                if !inner.wait_settled(STOP_GRACE) {
                    inner.signal(Signal::KILL);
                }
            });
        if let Err(error) = killer {
            tracing::warn!(%error, "couldn't time a terminal's stop; killing it now");
            self.inner.signal(Signal::KILL);
        }
    }

    /// Waits up to `timeout` for its process to end. Whether it has.
    #[must_use]
    pub fn wait(&self, timeout: Duration) -> bool {
        self.inner.wait(timeout)
    }

    /// Whether its process has ended and nothing it left holds the PTY:
    /// nothing of it runs that a stop could reach.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.inner.settled()
    }

    /// Waits up to `timeout` until it has [`settled`](Self::settled).
    /// Whether it has.
    #[must_use]
    pub fn wait_settled(&self, timeout: Duration) -> bool {
        self.inner.wait_settled(timeout)
    }

    /// Its state, which leaves [`TerminalState::Running`] once its process
    /// has ended and the reader has drained what it wrote.
    #[must_use]
    pub fn exited(&self) -> watch::Receiver<TerminalState> {
        self.inner.exit.subscribe()
    }

    /// The whole grid, history and screen, oldest line first, as ANSI text:
    /// SGR on each change of style, `\r\n` at a row's end, none after a
    /// wrapped row, so it reflows when fed to a grid of another width.
    /// Over `max_bytes`, the oldest lines go, so what a restore reads is the
    /// newest. What it holds was redacted on the way in.
    #[must_use]
    pub fn history_ansi(&self, max_bytes: usize) -> Vec<u8> {
        lock(&self.inner.emu).history_ansi(max_bytes)
    }

    /// The last `max_lines` lines of history and screen as text, with SGR
    /// when `ansi`: the CLI's snapshot and phase 12's
    /// `read_terminal_output`.
    #[must_use]
    pub fn text(&self, ansi: bool, max_lines: usize) -> String {
        lock(&self.inner.emu).text(ansi, max_lines)
    }

    /// The text of the line the cursor is on: the command line a shell's
    /// user is about to run.
    #[must_use]
    pub fn cursor_line(&self) -> String {
        lock(&self.inner.emu).cursor_line()
    }
}

impl fmt::Debug for Terminal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Terminal")
            .field("id", &self.id)
            .field("read_only", &self.inner.read_only)
            .finish_non_exhaustive()
    }
}

/// Queues `bytes` for the PTY, counted until the writer has written them,
/// unless that would put more than `budget` bytes in its queue. Input has
/// [`WRITER_BYTES`]; the emulator's own small answers have no limit, but
/// count, so the writer's subtraction frees only what was added.
pub(crate) fn send(emu: &Emulator, bytes: Vec<u8>, budget: usize) -> Result<(), InputError> {
    if bytes.is_empty() {
        return Ok(());
    }
    let writer = emu.writer.as_ref().ok_or(InputError::Exited)?;
    let queued = &*emu.queued;
    let len = bytes.len();
    // Callers hold the emulator's lock, so the check and the add don't race.
    if queued.load(Ordering::Acquire).saturating_add(len) > budget {
        return Err(InputError::Busy);
    }
    queued.fetch_add(len, Ordering::AcqRel);
    writer.try_send(bytes).map_err(|error| {
        subtract(queued, len);
        match error {
            TrySendError::Full(_) => InputError::Busy,
            TrySendError::Disconnected(_) => InputError::Exited,
        }
    })
}

fn subtract(queued: &AtomicUsize, len: usize) {
    let _ = queued.try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
        Some(n.saturating_sub(len))
    });
}

impl Inner {
    /// Monotonic nanoseconds since the terminal started, plus `offset`.
    fn elapsed_nanos(&self, offset: Duration) -> u64 {
        u64::try_from(self.started.elapsed().saturating_add(offset).as_nanos()).unwrap_or(u64::MAX)
    }

    /// Returns the deadline after one submission grace from now.
    fn submission_deadline(&self) -> u64 {
        self.elapsed_nanos(Duration::from_nanos(
            self.submitted_line_limit.load(Ordering::Relaxed),
        ))
    }

    /// Observes the PTY's foreground and starts held input's grace when the shell owns it.
    fn foreground(&self) -> Option<i32> {
        let master = lock(&self.master);
        let leader = master.process_group_leader();
        if leader.is_some_and(|leader| Some(leader) == self.group) {
            self.replace_submission(SUBMITTED_TO_JOB, self.submission_deadline());
        }
        leader
    }

    /// Updates a submission from `expected` to `next` if no other thread has changed it.
    fn replace_submission(&self, expected: u64, next: u64) {
        let _replaced = self.submitted_until.compare_exchange(
            expected,
            next,
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }

    fn start_threads(
        self: &Arc<Self>,
        reader: Box<dyn Read + Send>,
        writer: Box<dyn Write + Send>,
        child: Box<dyn portable_pty::Child + Send + Sync>,
        queued: Receiver<Vec<u8>>,
    ) -> std::io::Result<()> {
        let (drained, read_done) = mpsc::channel::<()>();
        let counted = Arc::clone(&lock(&self.emu).queued);
        thread::Builder::new()
            .name(thread_name("w", self.id))
            .spawn(move || write_loop(writer, &queued, &counted))?;
        let inner = Arc::clone(self);
        thread::Builder::new()
            .name(thread_name("r", self.id))
            .spawn(move || inner.read_loop(reader, drained))?;
        let inner = Arc::clone(self);
        thread::Builder::new()
            .name(thread_name("x", self.id))
            .spawn(move || inner.wait_loop(child, &read_done))?;
        if !self.read_only {
            let inner = Arc::clone(self);
            thread::Builder::new()
                .name(thread_name("f", self.id))
                .spawn(move || inner.foreground_loop())?;
        }
        Ok(())
    }

    /// Names the program in the PTY's foreground while the Shell runs: the
    /// leader of its foreground group, unless that is the Shell's own.
    fn foreground_loop(&self) {
        let mut seen = self.group;
        while !self.wait(self.foreground_poll) {
            let leader = self.foreground();
            if leader == seen {
                continue;
            }
            seen = leader;
            let command = leader
                .filter(|leader| Some(*leader) != self.group)
                .and_then(pty::process_name);
            let status = {
                let mut status = lock(&self.status);
                let changed = status.state == TerminalState::Running && status.command != command;
                if changed {
                    status.command = command;
                }
                changed.then(|| status.clone())
            };
            self.tell(status);
        }
    }

    /// Waits for the program to end, and says so once the reader has
    /// drained what it wrote. Its process stays unreaped until nothing
    /// holds the PTY, so its group's id can't go to another group while
    /// [`Self::signal`] may still reach what it left.
    fn wait_loop(
        &self,
        child: Box<dyn portable_pty::Child + Send + Sync>,
        read_done: &Receiver<()>,
    ) {
        let (state, unreaped) = if let Some(state) = self.group.and_then(pty::wait_exit) {
            (state, Some(child))
        } else {
            *lock(&self.reaped) = true;
            (pty::wait(child), None)
        };
        // What it wrote last, unless something it left holds the PTY.
        let _drained = read_done.recv_timeout(DRAIN);
        self.exited(state);
        if let Some(child) = unreaped {
            self.until_settled();
            let mut reaped = lock(&self.reaped);
            *reaped = true;
            let _state = pty::wait(child);
        }
    }

    /// Feeds the grid until the PTY's end: `EOF` on macOS, `EIO` on Linux
    /// once every process holding it is gone.
    fn read_loop(self: &Arc<Self>, mut reader: Box<dyn Read + Send>, drained: mpsc::Sender<()>) {
        let _reading = Reading(self);
        let mut buffer = vec![0; READ_CHUNK];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => self.step(|emu| emu.feed(buffer.get(..read).unwrap_or_default())),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        self.step(Emulator::finish);
        drop(drained);
    }

    /// Ends a synchronized update whose time is up.
    pub(crate) fn sync_due(self: &Arc<Self>, now: Instant) {
        self.step(|emu| emu.sync_due(now));
    }

    /// Runs `work` on the grid and takes what it changed into the status
    /// under the same lock, then tells the sync timer and `on_status`,
    /// holding neither.
    fn step(self: &Arc<Self>, work: impl FnOnce(&mut Emulator) -> Changed) {
        let (sync, status) = {
            let mut emu = lock(&self.emu);
            let changed = work(&mut emu);
            (changed.sync, self.fold(changed))
        };
        if let Some(at) = sync {
            sync::arm(at, Arc::downgrade(self));
        }
        self.tell(status);
    }

    /// Takes `changed` into the status: the new status, if it changed.
    /// Called with the grid's lock held, so steps land in order.
    fn fold(&self, changed: Changed) -> Option<Status> {
        let mut status = lock(&self.status);
        let before = status.clone();
        if let Some(title) = changed.title {
            status.title = title;
        }
        if let Some(prompt) = changed.prompt
            && status.state == TerminalState::Running
        {
            status.prompt = prompt;
        }
        if changed.port.is_some() {
            status.port = changed.port;
        }
        (*status != before).then(|| status.clone())
    }

    /// Tells `on_status` of a new status, with no lock held.
    fn tell(&self, status: Option<Status>) {
        if let Some(status) = status {
            (self.on_status)(self.id, &status);
        }
    }

    /// The process ended as `state` says: input goes nowhere, the prompt goes,
    /// and every waiter hears of it. The signal goes out under the status
    /// lock, so whoever reads the status as ended finds it sent already.
    fn exited(&self, state: TerminalState) {
        let status = {
            let mut emu = lock(&self.emu);
            emu.writer = None;
            emu.prompt = None;
            let mut status = lock(&self.status);
            status.state = state;
            status.prompt = None;
            status.command = None;
            self.exit.send_replace(state);
            status.clone()
        };
        self.ended.notify_all();
        self.tell(Some(status));
    }

    /// Waits up to `timeout` for the process to end.
    fn wait(&self, timeout: Duration) -> bool {
        let status = lock(&self.status);
        let (status, _) = self
            .ended
            .wait_timeout_while(status, timeout, |status| {
                status.state == TerminalState::Running
            })
            .unwrap_or_else(PoisonError::into_inner);
        status.state != TerminalState::Running
    }

    /// Whether the process has ended and nothing holds the PTY.
    fn settled(&self) -> bool {
        lock(&self.status).state != TerminalState::Running && !self.reading.load(Ordering::Acquire)
    }

    /// Waits up to `timeout` until [`Self::settled`].
    fn wait_settled(&self, timeout: Duration) -> bool {
        let status = lock(&self.status);
        let (status, _) = self
            .ended
            .wait_timeout_while(status, timeout, |status| self.unsettled(status))
            .unwrap_or_else(PoisonError::into_inner);
        !self.unsettled(&status)
    }

    /// Waits until [`Self::settled`], however long.
    fn until_settled(&self) {
        let status = lock(&self.status);
        let _settled = self
            .ended
            .wait_while(status, |status| self.unsettled(status))
            .unwrap_or_else(PoisonError::into_inner);
    }

    fn unsettled(&self, status: &Status) -> bool {
        status.state == TerminalState::Running || self.reading.load(Ordering::Acquire)
    }

    /// Sends `signal` to the program's group and to the PTY's foreground
    /// job's, unless the program has been reaped.
    fn signal(&self, signal: Signal) {
        let reaped = lock(&self.reaped);
        if *reaped {
            return;
        }
        let foreground = lock(&self.master).process_group_leader();
        let mut groups: Vec<i32> = self.group.into_iter().chain(foreground).collect();
        groups.dedup();
        pty::signal(groups, signal);
        drop(reaped);
    }
}

/// Clears [`Inner::reading`] as the reader ends, however it ends.
struct Reading<'a>(&'a Inner);

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        let _status = lock(&self.0.status);
        self.0.reading.store(false, Ordering::Release);
        self.0.ended.notify_all();
    }
}

/// Every write on the channel was counted by [`send`]; the subtraction
/// saturates all the same.
fn write_loop(
    mut writer: Box<dyn Write + Send>,
    queued: &Receiver<Vec<u8>>,
    counted: &AtomicUsize,
) {
    for bytes in queued {
        for chunk in bytes.chunks(WRITE_CHUNK) {
            if writer.write_all(chunk).is_err() {
                return;
            }
        }
        subtract(counted, bytes.len());
        if writer.flush().is_err() {
            return;
        }
    }
}

/// `ens-pty-<role>-<the id's first eight characters>`.
fn thread_name(role: &str, id: TerminalId) -> String {
    let id = id.to_string();
    format!("ens-pty-{role}-{}", id.get(..8).unwrap_or(&id))
}

/// One client's view of a terminal. Dropping it unwatches.
pub struct Watcher {
    terminal: TerminalId,
    inner: Weak<Inner>,
    slot: u64,
}

impl Watcher {
    /// What changed since this watcher's last frame, within
    /// [`FRAME_BUDGET`]; `None` when nothing did.
    #[must_use]
    pub fn take_frame(&self) -> Option<Frame> {
        let inner = self.inner.upgrade()?;
        lock(&inner.emu).take_frame(self.slot)
    }

    /// The last frame never reached the client: the next one is full.
    pub fn resync(&self) {
        if let Some(inner) = self.inner.upgrade() {
            lock(&inner.emu).resync(self.slot);
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        if let Some(inner) = self.inner.upgrade() {
            lock(&inner.emu).unwatch(self.slot);
        }
    }
}

impl fmt::Debug for Watcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Watcher")
            .field("terminal", &self.terminal)
            .finish_non_exhaustive()
    }
}

/// `mutex`'s guard, poisoned or not: every section leaves its state whole.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
