//! Ensemblr's update controls and version hints over the Bridge.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_bridge::updates::ExchangeUpdates;
use ensemblr_core::config::{patch::ConfigChange, spec::SettingId};
use ensemblr_protocol::{Failure, Response, UpdateRequest, UpdateRestart};
use ensemblr_update::daemon::{DesktopProcess, InstallAction, check_approval};
use tokio::sync::{Mutex, oneshot};
use tokio::time::Instant;

use crate::shared::Shared;

const PEER_FRESHNESS: Duration = Duration::from_secs(5);
const HINT_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub(crate) struct Hints {
    last_poll: Option<Instant>,
    outgoing: Option<(String, oneshot::Sender<()>)>,
}

impl Hints {
    /// Records the peer's poll and acknowledges the version collected in its reply.
    fn poll(&mut self) -> Option<String> {
        self.last_poll = Some(Instant::now());
        self.outgoing.take().map(|(version, ack)| {
            let _sent = ack.send(());
            version
        })
    }
}

/// Answers a machine-local update request from the identified `desktop`, if any.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    request: UpdateRequest,
    desktop: Option<DesktopProcess>,
) -> Result<Response, Failure> {
    Ok(match request {
        UpdateRequest::Watch { after } => {
            Response::UpdateSnapshot(shared.updates.watch(after.as_deref()).await)
        }
        UpdateRequest::SetAutomatic { enabled } => {
            crate::user_config::patch(
                shared,
                vec![ConfigChange {
                    id: SettingId::AutomaticUpdates,
                    value: Some(enabled.into()),
                }],
            )
            .await?;
            Response::Done
        }
        UpdateRequest::Check => Response::UpdateSnapshot(shared.updates.check_now().await),
        UpdateRequest::Restart { version, approved } => Response::UpdateRestart(
            install(
                shared,
                version,
                InstallAction::Restart { approved, desktop },
            )
            .await,
        ),
        UpdateRequest::Defer { version } => {
            Response::UpdateRestart(install(shared, version, InstallAction::Defer).await)
        }
    })
}

/// Installs or defers a verified local update, optionally sharing the user's choice.
async fn install(shared: &Arc<Shared>, version: String, action: InstallAction) -> UpdateRestart {
    let state = Arc::clone(shared);
    let hints = Arc::clone(shared);
    let hint_version = version.clone();
    shared
        .updates
        .install(
            version,
            action,
            move |approved| approve_restart(&state, approved),
            async move {
                if matches!(action, InstallAction::Restart { .. }) {
                    publish(&hints.update_hints, hint_version).await;
                }
            },
        )
        .await
}

/// Lets the restart or Bridge hint proceed if `approved` covers this Machine's work.
/// An admitted Ensemblr restart needs no completion callback beyond the shared updater.
pub(crate) fn approve_restart(shared: &Shared, approved: u32) -> Result<fn(bool), UpdateRestart> {
    check_approval(approved, interrupted_by_restart(shared))?;
    Ok(|_| {})
}

/// Counts running turns, Dock work and unfinished compute jobs on this Machine.
fn interrupted_by_restart(shared: &Shared) -> usize {
    shared.agent.modes.running_turns()
        + crate::terminals::interrupted_by_restart(shared)
        + crate::compute_queue::interrupted_by_restart(shared)
}

/// Offers a restart hint to a recent poller and bounds the time spent waiting for collection.
async fn publish(state: &Mutex<Hints>, version: String) {
    let received = {
        let mut hints = state.lock().await;
        if hints
            .last_poll
            .is_none_or(|last| last.elapsed() > PEER_FRESHNESS)
        {
            return;
        }
        let (ack, received) = oneshot::channel();
        hints.outgoing = Some((version, ack));
        received
    };
    let _collected = tokio::time::timeout(HINT_TIMEOUT, received).await;
    state.lock().await.outgoing = None;
}

/// Collects any outgoing hint and schedules independently eligible incoming work.
pub(crate) async fn exchange(shared: &Arc<Shared>, hints: ExchangeUpdates) -> ExchangeUpdates {
    let restarting = shared.update_hints.lock().await.poll();
    if let Some(available) = hints.available {
        shared.updates.receive_available_hint(available);
    }
    if let Some(version) = hints
        .restarting
        .and_then(|version| shared.updates.receive_restart_hint(version))
    {
        let shared = Arc::clone(shared);
        tokio::spawn(async move {
            let _answer = install(&shared, version, InstallAction::Hint).await;
        });
    }
    ExchangeUpdates {
        available: shared.updates.available_hint(),
        restarting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn no_peer_or_a_stale_poll_cannot_hold_up_a_restart() {
        let hints = Mutex::new(Hints::default());
        let start = Instant::now();
        publish(&hints, "0.3.1".into()).await;
        assert_eq!(start.elapsed(), Duration::ZERO);

        assert_eq!(hints.lock().await.poll(), None);
        tokio::time::advance(PEER_FRESHNESS + Duration::from_millis(1)).await;
        let start = Instant::now();
        publish(&hints, "0.3.1".into()).await;
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_recent_peer_has_at_most_three_seconds_to_collect_a_hint() {
        let hints = Mutex::new(Hints::default());
        assert_eq!(hints.lock().await.poll(), None);
        let start = Instant::now();
        publish(&hints, "0.3.1".into()).await;
        assert_eq!(start.elapsed(), HINT_TIMEOUT);
        assert_eq!(hints.lock().await.poll(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn collecting_a_hint_releases_the_restart_without_waiting_for_peer_work() {
        let hints = Mutex::new(Hints::default());
        assert_eq!(hints.lock().await.poll(), None);
        let start = Instant::now();
        let ((), polled) = tokio::join!(publish(&hints, "0.3.1".into()), async {
            hints.lock().await.poll()
        });
        assert_eq!(polled.as_deref(), Some("0.3.1"));
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert_eq!(hints.lock().await.poll(), None);
    }
}
