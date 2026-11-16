//! The control server's life in the daemon (Builder A): started once the
//! store is open and before Sessions resume, on `127.0.0.1:0`, answering
//! through `super::dispatch::dispatcher`; a new port and new tokens on every
//! daemon start. Its status answers `ControlRequest::Status`, the bench's
//! dispatch histogram included.
//!
//! The tokens live in one [`Registry`] for the daemon's run: a Session's
//! is minted as its Harness starts (`super::launch::decorate`) and goes
//! when the process ends; a Workspace's terminals share one, minted at its
//! first shell and gone when it is archived or deleted.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use ensemblr_control::registry::Registry;
use ensemblr_control::server::{self as control, Config, Running};
use ensemblr_control::{Dispatch, Tree};
use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::TerminalId;
use ensemblr_protocol::{ControlResponse, ControlStatus, Response};

use crate::shared::Shared;
use crate::state::lock;

/// The running server, its tokens and its counters.
#[derive(Debug, Default)]
pub(crate) struct Server {
    /// The server while it listens.
    live: Mutex<Option<Live>>,
    /// Every live token.
    registry: Arc<Registry>,
    /// What each terminal was typed through `write_terminal` since its
    /// last submitted line, for the heavy check.
    pub(super) typed: Mutex<HashMap<TerminalId, String>>,
    /// The terminals the control layer started, by the Workspace and the
    /// tree whose budget they spend: the guardrail's count of what a tree
    /// holds open, and whether it holds no control token (a Manager's or
    /// Leaf's shell), the only kind a sub-agent may type into.
    pub(super) started: Mutex<HashMap<TerminalId, (WorkspaceId, Tree, bool)>>,
    /// The daemon, for the guardrails' counts that read the terminals.
    daemon: OnceLock<Weak<Shared>>,
    /// This run's id, in each Workspace's terminal tree.
    run: OnceLock<String>,
}

/// What a listening server is reached through.
struct Live {
    running: Running,
    dispatch: Arc<dyn Dispatch>,
}

impl fmt::Debug for Live {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Live")
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

/// Where a process reaches the server, and the dispatcher that knows each
/// caller's audience.
#[derive(Clone)]
pub(crate) struct Endpoint {
    /// `http://127.0.0.1:<port>`.
    pub(crate) url: String,
    /// The daemon's answer to the server.
    pub(crate) dispatch: Arc<dyn Dispatch>,
}

/// Starts the server, with the deadline `config.json` sets.
pub(crate) fn started(shared: &Arc<Shared>) {
    let server = &shared.control.server;
    if server.daemon.set(Arc::downgrade(shared)).is_err() {
        tracing::debug!("the control server was started already");
        return;
    }
    let deadline = shared.state.user_config().control.dispatch_timeout_ms;
    let config = Config {
        deadline: Duration::from_millis(deadline),
        ..Config::default()
    };
    let dispatch = super::dispatch::dispatcher(shared);
    match control::start(config, Arc::clone(&server.registry), Arc::clone(&dispatch)) {
        Ok(running) => {
            let port = running.port();
            tracing::info!(port, "the control server listens");
            *lock(&server.live) = Some(Live { running, dispatch });
            super::bridge::listening_on(shared, port);
        }
        Err(error) => {
            tracing::error!(%error, "the control server didn't start: agents get no control tools");
        }
    }
}

/// Stops it, and every call in flight.
pub(crate) fn stopping(shared: &Shared) {
    lock(&shared.control.server.live).take();
}

/// `ControlRequest::Status` → `Control(Status)`.
pub(crate) fn status(shared: &Shared) -> Response {
    let server = &shared.control.server;
    let live = lock(&server.live);
    let running = live.as_ref().map(|live| &live.running);
    Response::Control(ControlResponse::Status {
        status: ControlStatus {
            port: running.map(Running::port),
            origins: u32::try_from(server.registry.len()).unwrap_or(u32::MAX),
            dispatched: running.map_or(0, Running::dispatched),
            dispatch_p99_us: running.map_or(0, Running::dispatch_p99_us),
        },
    })
}

/// Where the server listens, while it does.
pub(crate) fn endpoint(shared: &Shared) -> Option<Endpoint> {
    lock(&shared.control.server.live)
        .as_ref()
        .map(|live| Endpoint {
            url: live.running.url(),
            dispatch: Arc::clone(&live.dispatch),
        })
}

/// Every live token.
pub(crate) fn registry(shared: &Shared) -> &Registry {
    &shared.control.server.registry
}

/// This daemon run's id: a Workspace's terminals spend their budget in
/// `ws:<workspaceId>:<runId>`, so a restart starts it again.
pub(crate) fn run_id(shared: &Shared) -> &str {
    shared
        .control
        .server
        .run
        .get_or_init(|| uuid::Uuid::now_v7().simple().to_string())
}

/// The daemon itself, while it runs.
pub(crate) fn daemon(shared: &Shared) -> Option<Arc<Shared>> {
    shared.control.server.daemon.get().and_then(Weak::upgrade)
}
