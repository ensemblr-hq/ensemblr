//! The terminal service (phase 9, ADR 0114): the one way the daemon starts
//! anything a person or a script watches. The dock's Shells, the setup
//! script, run scripts and Terminal agents all start here, and phase 12's
//! control tools and compute queue go through it too, so the guardrails,
//! the queue, redaction and any later sandbox apply to every one.
//!
//! It owns, through `ensemblr-terminal`:
//!
//! - the registry of every terminal by Workspace, and the one-per-kind
//!   rules: one setup and one run script at a time in a Workspace (a second
//!   is `conflict`, naming the holder, unless it restarts), and
//!   `run_mode = "nonconcurrent"` stopping the run scripts of the Project's
//!   other Workspaces;
//! - the environment every terminal gets, never phase 4's
//!   `spawn::command`, whose quieting variables must not reach one: no
//!   inherited `ENSEMBLR_*`, `config.json`'s and the repository's variables,
//!   the worktree's login-shell `PATH` unless a layer sets `PATH` (even
//!   empty), `TERM`, a UTF-8 locale, then the five reserved variables;
//! - the setup script, which phase 4's runner hands it, and
//!   `auto_run_after_setup`;
//! - the scrollback of Shells and Terminal agents, saved `0600` under the
//!   worktree's `.context/terminals/<id>.log` when the daemon stops or the
//!   Workspace is archived, and their return after a restart;
//! - the subscriptions of the clients that show a terminal, flushed at most
//!   once per [`crate::hub::FRAME`];
//! - the compute queue's seam, which admits every start at once until
//!   phase 12.
//!
//! The functions below are what the rest of the daemon calls; Builder A
//! adds the modules behind them.

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::{CellPx, GridSize, Palette, TerminalId};
use ensemblr_protocol::{
    Failure, RequestId, Response, StartTerminal, TerminalInfo, TerminalRequest,
};

use crate::config::Config;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// Every terminal the daemon runs, by Workspace.
#[derive(Debug, Default)]
pub(crate) struct Terminals {}

impl Terminals {
    /// None yet; [`started`] brings back the ones the daemon kept.
    pub(crate) fn new(config: &Config) -> Self {
        let _ = config;
        Self::default()
    }
}

/// The answer to a terminal request but `subscribe`, which the connection's
/// subscription lane sends to [`subscribe`].
#[expect(clippy::unused_async, reason = "phase 9 step 0: Builder A implements")]
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: TerminalRequest,
) -> Result<Response, Failure> {
    let _ = (shared, request);
    Err(Failure::Unsupported)
}

/// Opens a subscription to `terminal` on screen at `size` → a full frame,
/// then the changed rows at most once per frame.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    terminal: TerminalId,
    size: GridSize,
    cell: CellPx,
    palette: Option<Palette>,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    let _ = (shared, terminal, size, cell, palette, subscriber);
    Err(Failure::Unsupported)
}

/// Ends the terminal subscription `subscription` on `connection`. Whether
/// there was one.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let _ = (shared, connection, subscription);
    false
}

/// Ends every terminal subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    let _ = (shared, connection);
}

/// Runs once the daemon's state is open: brings back each kept Shell and
/// Terminal agent of a live Workspace, its saved scrollback above a dim
/// rule and a fresh process below, under its old id.
pub(crate) fn started(shared: &Arc<Shared>) {
    let _ = shared;
}

/// Runs as the daemon stops: saves the scrollback of every Shell and
/// Terminal agent first, then hangs up every terminal and waits up to
/// `ensemblr_terminal::STOP_GRACE`.
pub(crate) fn stopping(shared: &Shared) {
    let _ = shared;
}

/// Starts a terminal in `workspace`, for a client, for the setup runner
/// and for `auto_run_after_setup`.
#[expect(dead_code, reason = "phase 9 step 0: Builder A calls it from setup")]
#[expect(clippy::unused_async, reason = "phase 9 step 0: Builder A implements")]
pub(crate) async fn start(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    start: StartTerminal,
) -> Result<TerminalInfo, Failure> {
    let _ = (shared, workspace, start);
    Err(Failure::Unsupported)
}

/// Before `workspace` is archived or deleted: saves its Shells' and
/// Terminal agents' scrollback into its `.context/`, stops every one of
/// its terminals and waits for them, and forgets them.
#[expect(
    dead_code,
    reason = "phase 9 step 0: Builder A calls it from archive and delete"
)]
#[expect(clippy::unused_async, reason = "phase 9 step 0: Builder A implements")]
pub(crate) async fn close_workspace(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let _ = (shared, workspace);
}
