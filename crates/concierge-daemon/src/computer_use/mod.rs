//! Computer use on the daemon's side: the broker that holds every session,
//! its consent, its overlay and its kill switch (ADR 0008, ADR 0022).
//!
//! `claude` reaches the broker only through `concierge-computer-use-mcp`,
//! which the daemon attaches to a Task that holds the Grant and which
//! forwards each tool call over a private socket with a per-launch token
//! ([`launch`], [`listener`]). The broker then, for the first call of each
//! turn:
//!
//! 1. refuses unless a UI is registered to host the overlay;
//! 2. asks the hosts for consent, and waits; no answer, a long wait or the
//!    turn ending denies;
//! 3. arms the kill switch, or fails closed;
//! 4. asks the hosts for the overlay and waits up to three seconds for one
//!    to say it is on screen, or fails closed;
//! 5. only then starts the backend's session.
//!
//! The session ends with the turn, with `StopComputerUse`, with the kill
//! switch, which also interrupts the turn, and when the last host leaves.

pub(crate) mod launch;
pub(crate) mod listener;
mod session;

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use concierge_computer_use::{
    Backend, Driver, KillSwitch, UnavailableBackend, UnavailableKillSwitch,
};
use concierge_core::TaskId;
use concierge_protocol::{
    ComputerUseState, ConsentRequest, Failure, FailureKind, OverlayInfo, RequestId, Update,
};
use subtle::ConstantTimeEq as _;
use tokio::sync::{oneshot, watch};

use crate::config::ComputerUseSetup;
use crate::connection::{ConnectionId, Subscriber};

/// What a call is told when no UI can show the overlay.
pub(crate) const NO_HOST: &str = "Computer use needs the Concierge app open to show its overlay.";
/// Why a session stops when the user stops it.
const STOPPED_BY_USER: &str = "The user stopped Computer use for this turn.";
/// Why a session stops when its Task is interrupted.
const INTERRUPTED: &str = "The Task was interrupted, so Computer use stopped for this turn.";
/// Why a session stops when the last host leaves.
const HOST_GONE: &str = "The Concierge app closed, so Computer use stopped for this turn.";
/// What a connection that doesn't host the prompt is told when it answers.
const NOT_A_HOST: &str = "Only the Concierge app that shows the Computer use prompt and overlay \
    can answer them.";
/// Why a widening change is refused while a session runs.
pub(crate) const NO_WIDENING: &str = "Computer use is running, so no Task's Access level, \
    Approval mode or Grants can be widened until it stops. Stop Computer use first.";
/// Why an answer to another Task's permission prompt is refused while a
/// session runs.
pub(crate) const NO_OTHER_ANSWERS: &str = "Computer use is running for another Task, so only \
    that Task's permission prompts and questions can be answered until it stops. Stop Computer \
    use first.";

/// Holds every Task's Computer use for the daemon.
pub(crate) struct Broker {
    setup: ComputerUseSetup,
    /// The socket `concierge-computer-use-mcp` connects to.
    socket: PathBuf,
    inner: Mutex<Inner>,
}

impl fmt::Debug for Broker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Broker")
            .field("socket", &self.socket)
            .field("mcp", &self.setup.mcp)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Inner {
    /// The UIs registered to host the consent prompt and the overlay.
    hosts: Vec<Subscriber>,
    /// The token of every running `claude` that has the MCP server, and
    /// its Task.
    launches: Vec<(String, TaskId)>,
    /// Where each Task's Computer use stands this turn. A Task that isn't
    /// here hasn't used it this turn.
    tasks: HashMap<TaskId, Phase>,
}

/// Where a Task's Computer use stands in its turn.
enum Phase {
    /// Waiting for the user's consent to `request`.
    Asking {
        request: String,
        answer: oneshot::Sender<bool>,
    },
    /// Allowed under `request`; the kill switch, the overlay or the
    /// backend is being set up. `overlay` says whether the hosts were told
    /// to show it, and `kill_switch` names the keys once it is bound.
    Starting {
        request: String,
        overlay: bool,
        kill_switch: Option<String>,
    },
    /// Waiting for a host to say the overlay is on screen.
    Showing {
        request: String,
        shown: oneshot::Sender<()>,
        kill_switch: Option<String>,
    },
    /// A session runs.
    Active(Arc<Active>),
    /// Refused or stopped for the rest of the turn, and why.
    Over(String),
}

/// A running session.
pub(crate) struct Active {
    driver: tokio::sync::Mutex<Driver>,
    /// The kill switch's keys, as the desktop describes them.
    kill_switch: Option<String>,
    /// Gets why the session ended, which fails the call in flight.
    ended: watch::Sender<Option<String>>,
}

impl Broker {
    /// A broker that starts sessions with `setup` and tells
    /// `concierge-computer-use-mcp` to reach it at `socket`.
    pub(crate) fn new(setup: ComputerUseSetup, socket: PathBuf) -> Self {
        Self {
            setup,
            socket,
            inner: Mutex::default(),
        }
    }

    /// A broker that never starts a session, for a daemon put together
    /// without one.
    pub(crate) fn unavailable() -> Self {
        const WHY: &str = "Computer use isn't set up in this daemon.";
        let setup = ComputerUseSetup {
            backend: Arc::new(UnavailableBackend::new(WHY)) as Arc<dyn Backend>,
            kill_switch: Arc::new(UnavailableKillSwitch::new(WHY)) as Arc<dyn KillSwitch>,
            mcp: None,
            ..ComputerUseSetup::default()
        };
        Self::new(setup, PathBuf::new())
    }

    /// The socket the MCP server reaches the daemon on.
    pub(crate) fn socket(&self) -> &Path {
        &self.socket
    }

    /// `concierge-computer-use-mcp`, or `None` when it isn't installed.
    pub(crate) fn mcp(&self) -> Option<&Path> {
        self.setup.mcp.as_deref()
    }

    /// Whether the backend can run a session on this desktop, or why not.
    pub(crate) async fn availability(&self) -> Result<(), String> {
        self.setup.backend.availability().await
    }

    /// Registers `subscriber` as an overlay host, and returns what waits
    /// and shows now.
    pub(crate) fn subscribe_host(&self, subscriber: Subscriber) -> ComputerUseState {
        let mut inner = self.lock();
        inner.hosts.push(subscriber);
        let mut state = ComputerUseState::default();
        for (task, phase) in &inner.tasks {
            match phase {
                Phase::Asking { request, .. } => state.consents.push(ConsentRequest {
                    task: *task,
                    request: request.clone(),
                }),
                Phase::Showing { kill_switch, .. }
                | Phase::Starting {
                    overlay: true,
                    kill_switch,
                    ..
                } => state.overlays.push(OverlayInfo {
                    task: *task,
                    kill_switch: kill_switch.clone(),
                }),
                Phase::Active(active) => state.overlays.push(OverlayInfo {
                    task: *task,
                    kill_switch: active.kill_switch.clone(),
                }),
                Phase::Starting { .. } | Phase::Over(_) => {}
            }
        }
        state
    }

    /// Ends an overlay host's registration. When it was the last, every
    /// session stops: nothing would show its overlay.
    pub(crate) fn unsubscribe_host(&self, connection: ConnectionId, subscription: RequestId) {
        let mut inner = self.lock();
        inner
            .hosts
            .retain(|host| !host.is(connection, subscription) && !host.is_closed());
        if inner.hosts.is_empty() {
            let tasks: Vec<TaskId> = inner.tasks.keys().copied().collect();
            for task in tasks {
                end(&mut inner, task, Some(HOST_GONE));
            }
        }
    }

    /// Answers the consent question `request` of `task`, for the host on
    /// `from`. Only a connection that hosts the prompt may answer it.
    pub(crate) fn answer(
        &self,
        from: ConnectionId,
        task: TaskId,
        request: &str,
        allow: bool,
    ) -> Result<(), Failure> {
        let mut inner = self.lock();
        require_host(&inner, from)?;
        let asked = matches!(
            inner.tasks.get(&task),
            Some(Phase::Asking { request: asked, .. }) if asked == request
        );
        if !asked {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "No Computer use consent {request} is waiting for that Task; it was \
                     answered or withdrawn."
                ),
            ));
        }
        let next = if allow {
            Phase::Starting {
                request: request.to_owned(),
                overlay: false,
                kill_switch: None,
            }
        } else {
            Phase::Over("The user didn't allow Computer use for this turn.".to_owned())
        };
        if let Some(Phase::Asking { answer, .. }) = inner.tasks.insert(task, next) {
            // The call that asked may have given up already; then the
            // phase above is what stands.
            let _gone = answer.send(allow);
        }
        broadcast(
            &mut inner,
            &Update::ComputerUseConsentResolved {
                task,
                request: request.to_owned(),
            },
        );
        Ok(())
    }

    /// The host on `from` says `task`'s overlay is on screen. Saying it
    /// again, or with nothing waiting, changes nothing. Only a connection
    /// that hosts the overlay may say it.
    pub(crate) fn overlay_shown(&self, from: ConnectionId, task: TaskId) -> Result<(), Failure> {
        let mut inner = self.lock();
        require_host(&inner, from)?;
        let Some(Phase::Showing {
            request,
            kill_switch,
            ..
        }) = inner.tasks.get(&task)
        else {
            return Ok(());
        };
        let next = Phase::Starting {
            request: request.clone(),
            overlay: true,
            kill_switch: kill_switch.clone(),
        };
        if let Some(Phase::Showing { shown, .. }) = inner.tasks.insert(task, next) {
            let _gone = shown.send(());
        }
        Ok(())
    }

    /// Refuses a change that would widen what any Task may do while a
    /// Computer use session runs: Claude's pointer could make it in the
    /// Concierge app itself. Lowering and stopping are always allowed.
    pub(crate) fn refuse_widening(&self) -> Result<(), Failure> {
        if self.running().is_some() {
            return Err(Failure::new(FailureKind::InvalidRequest, NO_WIDENING));
        }
        Ok(())
    }

    /// Refuses an answer to a permission prompt or Questions of `task`
    /// while another Task's Computer use session runs. The session's own Task may still
    /// answer: its pending tool call can't act until it is answered.
    pub(crate) fn refuse_permission_answer(&self, task: TaskId) -> Result<(), Failure> {
        match self.running() {
            Some(running) if running != task => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_OTHER_ANSWERS))
            }
            _ => Ok(()),
        }
    }

    /// The Task whose session runs, if one does.
    fn running(&self) -> Option<TaskId> {
        self.lock()
            .tasks
            .iter()
            .find(|(_, phase)| matches!(phase, Phase::Active(_)))
            .map(|(task, _)| *task)
    }

    /// Stops `task`'s Computer use for the rest of its turn, if it uses it.
    pub(crate) fn stop(&self, task: TaskId) {
        let mut inner = self.lock();
        if inner.tasks.contains_key(&task) {
            end(&mut inner, task, Some(STOPPED_BY_USER));
        }
    }

    /// `task` was interrupted: whatever it has going ends for the rest of
    /// the turn.
    pub(crate) fn interrupted(&self, task: TaskId) {
        let mut inner = self.lock();
        if inner.tasks.contains_key(&task) {
            end(&mut inner, task, Some(INTERRUPTED));
        }
    }

    /// `task`'s turn ended: its session closes, and the next turn asks for
    /// consent again.
    pub(crate) fn turn_ended(&self, task: TaskId) {
        let mut inner = self.lock();
        end(&mut inner, task, None);
    }

    /// Remembers `token` as the launch of `task`'s `claude`.
    pub(crate) fn register(&self, token: String, task: TaskId) {
        self.lock().launches.push((token, task));
    }

    /// Forgets `token`. When `task` has no launch left, its session ends:
    /// the `claude` that used it is gone.
    pub(crate) fn unregister(&self, token: &str, task: TaskId) {
        let mut inner = self.lock();
        inner.launches.retain(|(known, _)| known != token);
        if !inner.launches.iter().any(|(_, other)| *other == task) {
            end(&mut inner, task, None);
        }
    }

    /// The Task whose launch `token` is, if it names `task`. Every token
    /// is compared in constant time.
    pub(crate) fn launch_of(&self, task: &str, token: &str) -> Option<TaskId> {
        let inner = self.lock();
        let mut found = None;
        for (known, owner) in &inner.launches {
            if bool::from(known.as_bytes().ct_eq(token.as_bytes())) {
                found = Some(*owner);
            }
        }
        found.filter(|owner| owner.to_string() == task)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A consent request id nobody can guess.
    fn next_request() -> Result<String, String> {
        launch::new_token().map(|token| format!("cu-{token}"))
    }
}

/// Refuses `from` unless it hosts the consent prompt and the overlay.
fn require_host(inner: &Inner, from: ConnectionId) -> Result<(), Failure> {
    if inner
        .hosts
        .iter()
        .any(|host| host.connection() == from && !host.is_closed())
    {
        return Ok(());
    }
    Err(Failure::new(FailureKind::InvalidRequest, NOT_A_HOST))
}

/// Sends `update` to every host, and drops the ones that have gone.
fn broadcast(inner: &mut Inner, update: &Update) {
    inner.hosts.retain(|host| host.send(update.clone()));
}

/// Ends whatever `task` has going: a question is withdrawn, a session
/// closes and its overlay goes. With `reason`, the rest of the turn fails
/// with it; without, the Task starts afresh.
fn end(inner: &mut Inner, task: TaskId, reason: Option<&str>) {
    let previous = match reason {
        Some(reason) => inner.tasks.insert(task, Phase::Over(reason.to_owned())),
        None => inner.tasks.remove(&task),
    };
    let why = reason.unwrap_or("The turn ended, so Computer use stopped.");
    match previous {
        Some(Phase::Asking { request, .. }) => {
            broadcast(inner, &Update::ComputerUseConsentResolved { task, request });
        }
        Some(Phase::Showing { .. } | Phase::Starting { overlay: true, .. }) => {
            broadcast(inner, &hidden(task));
        }
        Some(Phase::Active(active)) => {
            active.close(why.to_owned());
            broadcast(inner, &hidden(task));
        }
        Some(Phase::Starting { .. } | Phase::Over(_)) | None => {}
    }
}

/// The update that takes `task`'s overlay away.
const fn hidden(task: TaskId) -> Update {
    Update::ComputerUseOverlay {
        task,
        visible: false,
        kill_switch: None,
    }
}

impl Active {
    /// Fails the call in flight with `reason`, then lets go of held keys
    /// and closes the backend's session once the call has let go of it.
    /// Without a current runtime, as while the daemon winds down, a thread
    /// of its own does that.
    fn close(self: Arc<Self>, reason: String) {
        self.ended.send_replace(Some(reason.clone()));
        let stop = async move {
            self.driver.lock().await.stop(reason).await;
        };
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(stop);
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("computer-use-close".to_owned())
            .spawn(move || {
                match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime.block_on(stop),
                    Err(error) => tracing::warn!(%error, "couldn't close a Computer use session"),
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't close a Computer use session");
        }
    }
}
