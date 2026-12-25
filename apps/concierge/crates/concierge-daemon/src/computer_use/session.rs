//! One tool call, and the consent, kill switch, overlay and session the
//! first call of a turn sets up before it.

use std::sync::Arc;

use concierge_computer_use::{Armed, Driver, ToolCall, ToolFailure, ToolOutput};
use concierge_core::TaskId;
use concierge_protocol::Update;
use tokio::sync::{oneshot, watch};
use tokio::time::timeout;

use super::{Active, Broker, Inner, NO_HOST, Phase, broadcast, end};
use crate::registry::Registry;

/// Why a call fails while another Task holds the only session.
const BUSY: &str = "Another Task is using Computer use. Only one can at a time.";
/// Why a session stops when the kill switch fires.
const KILLED: &str = "Stopped by the kill switch.";
/// Why a session stops when its kill switch can no longer fire.
const SWITCH_LOST: &str = "Computer use stopped because its kill switch stopped working.";
/// What a Task's history says when the kill switch stopped it.
const KILLED_NOTICE: &str = "The kill switch stopped Computer use and the turn.";
/// What a Task's history says when the kill switch was lost.
const SWITCH_LOST_NOTICE: &str =
    "Computer use stopped, and the turn with it, because its kill switch stopped working.";

/// What the first look at a Task found.
enum Begun {
    /// A session runs.
    Running(Arc<Active>),
    /// The hosts were asked; the answer arrives here.
    Asking {
        request: String,
        answered: oneshot::Receiver<bool>,
    },
}

impl Broker {
    /// Runs `call` for `task`, first setting up the session if this turn
    /// has none.
    pub(crate) async fn call(
        &self,
        registry: &Arc<Registry>,
        task: TaskId,
        call: &ToolCall,
    ) -> Result<ToolOutput, ToolFailure> {
        let active = self.session(registry, task).await?;
        run(&active, call).await
    }

    /// The Task's session, after consent, the kill switch and the overlay
    /// if it has none yet.
    async fn session(
        &self,
        registry: &Arc<Registry>,
        task: TaskId,
    ) -> Result<Arc<Active>, ToolFailure> {
        let (request, answered) = match self.begin(task)? {
            Begun::Running(active) => return Ok(active),
            Begun::Asking { request, answered } => (request, answered),
        };
        match timeout(self.setup.consent_patience, answered).await {
            Ok(Ok(true)) => {}
            Ok(Ok(false) | Err(_)) => return Err(self.why_over(task)),
            Err(_) => {
                return Err(self.fail_start(
                    task,
                    &request,
                    "Nobody answered the Computer use prompt in time, so Computer use stays off \
                     for this turn.",
                ));
            }
        }
        // Claude's pointer could finish a sign-in left waiting in the
        // browser, as another account (ADR 0050).
        registry.cancel_sign_in().await;
        let armed = match self.setup.kill_switch.arm().await {
            Ok(armed) => armed,
            Err(error) => {
                let reason =
                    format!("Computer use couldn't start. Try again. (kill switch: {error})");
                return Err(self.fail_start(task, &request, &reason));
            }
        };
        let kill_switch = armed.trigger().map(str::to_owned);
        let shown = self.show_overlay(task, &request, kill_switch.clone())?;
        if !matches!(
            timeout(self.setup.overlay_patience, shown).await,
            Ok(Ok(()))
        ) {
            return Err(self.fail_start(
                task,
                &request,
                "The Concierge app didn't show the Computer use overlay, so Computer use didn't \
                 start.",
            ));
        }
        let session = match self.setup.backend.start_session().await {
            Ok(session) => session,
            Err(error) => return Err(self.fail_start(task, &request, &error.to_string())),
        };
        let active = Arc::new(Active {
            driver: tokio::sync::Mutex::new(Driver::new(session)),
            kill_switch,
            ended: watch::channel(None).0,
        });
        if !self.activate(task, &request, &active) {
            Arc::clone(&active).close("Computer use stopped before it started.".to_owned());
            return Err(self.why_over(task));
        }
        watch_kill_switch(Arc::clone(registry), task, armed, Arc::clone(&active));
        Ok(active)
    }

    /// The running session, or a consent question sent to the hosts.
    fn begin(&self, task: TaskId) -> Result<Begun, ToolFailure> {
        let mut inner = self.lock();
        match inner.tasks.get(&task) {
            Some(Phase::Active(active)) => return Ok(Begun::Running(Arc::clone(active))),
            Some(Phase::Over(reason)) => return Err(ToolFailure::new(reason.clone())),
            Some(Phase::Asking { .. } | Phase::Starting { .. } | Phase::Showing { .. }) => {
                return Err(ToolFailure::new(
                    "Computer use is still starting for this Task; wait for it, then try again.",
                ));
            }
            None => {}
        }
        // A question waiting for another Task counts: one session at a
        // time, and the user is asked about one at a time.
        let busy = inner.tasks.values().any(|phase| {
            matches!(
                phase,
                Phase::Active(_)
                    | Phase::Asking { .. }
                    | Phase::Starting { .. }
                    | Phase::Showing { .. }
            )
        });
        if busy {
            return Err(ToolFailure::new(BUSY));
        }
        inner.hosts.retain(|host| !host.is_closed());
        if inner.hosts.is_empty() {
            return Err(ToolFailure::new(NO_HOST));
        }
        let request = Self::next_request().map_err(ToolFailure::new)?;
        let (answer, answered) = oneshot::channel();
        inner.tasks.insert(
            task,
            Phase::Asking {
                request: request.clone(),
                answer,
            },
        );
        broadcast(
            &mut inner,
            &Update::ComputerUseConsent {
                task,
                request: request.clone(),
            },
        );
        Ok(Begun::Asking { request, answered })
    }

    /// Tells the hosts to show the overlay of the start allowed under
    /// `request`, and returns where their acknowledgement arrives.
    fn show_overlay(
        &self,
        task: TaskId,
        request: &str,
        kill_switch: Option<String>,
    ) -> Result<oneshot::Receiver<()>, ToolFailure> {
        let mut inner = self.lock();
        if !is_starting(&inner, task, request) {
            return Err(over(&inner, task));
        }
        let (shown, acknowledged) = oneshot::channel();
        inner.tasks.insert(
            task,
            Phase::Showing {
                request: request.to_owned(),
                shown,
                kill_switch: kill_switch.clone(),
            },
        );
        broadcast(
            &mut inner,
            &Update::ComputerUseOverlay {
                task,
                visible: true,
                kill_switch,
            },
        );
        Ok(acknowledged)
    }

    /// Makes `active` the Task's session, unless the start allowed under
    /// `request` was ended meanwhile.
    fn activate(&self, task: TaskId, request: &str, active: &Arc<Active>) -> bool {
        let mut inner = self.lock();
        let ready = matches!(
            inner.tasks.get(&task),
            Some(Phase::Starting { request: allowed, overlay: true, .. }) if allowed == request
        );
        if !ready {
            return false;
        }
        let taken = inner
            .tasks
            .iter()
            .any(|(other, phase)| *other != task && matches!(phase, Phase::Active(_)));
        if taken {
            end(&mut inner, task, Some(BUSY));
            return false;
        }
        inner.tasks.insert(task, Phase::Active(Arc::clone(active)));
        true
    }

    /// Ends the start under `request` with `reason` for the rest of the
    /// turn, and returns the failure the call gets. A start something else
    /// ended already keeps that reason.
    fn fail_start(&self, task: TaskId, request: &str, reason: &str) -> ToolFailure {
        let mut inner = self.lock();
        let ours = match inner.tasks.get(&task) {
            Some(
                Phase::Asking { request: own, .. }
                | Phase::Starting { request: own, .. }
                | Phase::Showing { request: own, .. },
            ) => own == request,
            _ => false,
        };
        if !ours {
            return over(&inner, task);
        }
        end(&mut inner, task, Some(reason));
        ToolFailure::new(reason)
    }

    /// Why the Task's start ended, after something else ended it.
    fn why_over(&self, task: TaskId) -> ToolFailure {
        over(&self.lock(), task)
    }

    /// Ends `active` with `reason`, if it is still the Task's session.
    fn end_session(&self, task: TaskId, active: &Arc<Active>, reason: &str) -> bool {
        let mut inner = self.lock();
        let current = matches!(
            inner.tasks.get(&task),
            Some(Phase::Active(running)) if Arc::ptr_eq(running, active)
        );
        if current {
            end(&mut inner, task, Some(reason));
        }
        current
    }
}

fn is_starting(inner: &Inner, task: TaskId, request: &str) -> bool {
    matches!(
        inner.tasks.get(&task),
        Some(Phase::Starting { request: allowed, .. }) if allowed == request
    )
}

/// The failure for a Task whose start or session something else ended.
fn over(inner: &Inner, task: TaskId) -> ToolFailure {
    match inner.tasks.get(&task) {
        Some(Phase::Over(reason)) => ToolFailure::new(reason.clone()),
        _ => ToolFailure::new("The turn ended before Computer use started."),
    }
}

/// Runs `call` on `active`, failing it the moment the session ends.
async fn run(active: &Active, call: &ToolCall) -> Result<ToolOutput, ToolFailure> {
    let mut ended = active.ended.subscribe();
    let work = async {
        let mut driver = active.driver.lock().await;
        driver.run(call).await
    };
    tokio::select! {
        result = work => result,
        reason = ended.wait_for(Option::is_some) => Err(ToolFailure::new(
            reason
                .ok()
                .and_then(|reason| reason.clone())
                .unwrap_or_else(|| "The Computer use session ended.".to_owned()),
        )),
    }
}

/// Waits for the kill switch while `active` runs. When it fires, or can no
/// longer fire, the session ends, the Task's history says why, and its
/// turn is interrupted.
fn watch_kill_switch(registry: Arc<Registry>, task: TaskId, mut armed: Armed, active: Arc<Active>) {
    registry.shared.tasks.clone().spawn(async move {
        let mut ended = active.ended.subscribe();
        let fired = tokio::select! {
            fired = armed.fired() => fired,
            _ = ended.wait_for(Option::is_some) => return,
        };
        let (reason, notice) = if fired {
            (KILLED, KILLED_NOTICE)
        } else {
            (SWITCH_LOST, SWITCH_LOST_NOTICE)
        };
        if !registry
            .shared
            .computer_use
            .end_session(task, &active, reason)
        {
            return;
        }
        tracing::info!(%task, fired, "the kill switch stopped Computer use");
        let stopped = match registry.task(task).await {
            Ok(handle) => handle.computer_use_stopped(notice.to_owned()).reply().await,
            Err(failure) => Err(failure),
        };
        if let Err(failure) = stopped {
            tracing::warn!(%task, %failure, "couldn't interrupt the Task the kill switch stopped");
        }
    });
}
