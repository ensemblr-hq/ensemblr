//! Ensemblr's update controls and coordinator for paired installs.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_bridge::updates::{
    ExchangeUpdates, UpdateDecision, UpdateExchange, UpdateIntent, UpdatePlan, UpdateReceipt,
    UpdateStatus, receipt_path,
};
use ensemblr_core::config::{patch::ConfigChange, spec::SettingId};
use ensemblr_protocol::{Failure, Response, UpdateRequest, UpdateRestart, UpdateState};
use ensemblr_update::daemon::PairGate;

use crate::shared::Shared;

const PEER_FRESHNESS: Duration = Duration::from_secs(10);
const PAIR_WINDOW: Duration = Duration::from_secs(40);

#[derive(Debug, Default)]
pub(crate) struct Pairing {
    peer: Option<(UpdateStatus, Instant)>,
    pending: Option<(UpdatePlan, Instant)>,
}

/// Answers a machine-local update request.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    request: UpdateRequest,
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
        UpdateRequest::Restart { version, force } => Response::UpdateRestart(
            restart(
                shared,
                UpdateIntent {
                    version,
                    force,
                    defer: false,
                },
            )
            .await,
        ),
        UpdateRequest::Defer { version } => Response::UpdateRestart(
            restart(
                shared,
                UpdateIntent {
                    version,
                    force: false,
                    defer: true,
                },
            )
            .await,
        ),
    })
}

/// Starts a coordinated install when Concierge is installed, otherwise installs locally.
async fn restart(shared: &Arc<Shared>, intent: UpdateIntent) -> UpdateRestart {
    let snapshot = shared.updates.snapshot();
    if !snapshot.automatic_updates || snapshot.state == UpdateState::Unsupported {
        return UpdateRestart::Unavailable;
    }
    let mut pair = shared.update_pair.lock().await;
    if pair.peer.is_none() && !concierge_installed() {
        return install(shared, intent, None).await;
    }
    match pair.propose(shared, intent) {
        UpdateDecision::Accepted => UpdateRestart::Accepted,
        UpdateDecision::TurnsRunning { count } => UpdateRestart::TurnsRunning { count },
        UpdateDecision::Waiting => UpdateRestart::PeerWaiting,
        UpdateDecision::Stale => UpdateRestart::Stale,
    }
}

/// Installs or defers the reviewed version, checking for active work under the install gate.
async fn install(
    shared: &Arc<Shared>,
    intent: UpdateIntent,
    gate: Option<PairGate>,
) -> UpdateRestart {
    let state = Arc::clone(shared);
    shared
        .updates
        .install(intent.version, intent.defer, gate, move || {
            let count = state.agent.modes.running_turns();
            if !intent.force && count > 0 {
                return Err(UpdateRestart::TurnsRunning { count });
            }
            Ok(|_| {})
        })
        .await
}

/// Exchanges readiness over the Bridge and settles a matching Concierge report once.
pub(crate) async fn exchange(shared: &Arc<Shared>, exchange: ExchangeUpdates) -> UpdateExchange {
    let mut pair = shared.update_pair.lock().await;
    if let Some(version) = &exchange.status.ready
        && pair
            .peer
            .as_ref()
            .and_then(|(status, _)| status.ready.as_ref())
            != Some(version)
        && status(shared).ready.as_ref() != Some(version)
    {
        shared.updates.check_soon();
    }
    let enabled = exchange.status.enabled;
    pair.peer = Some((exchange.status, Instant::now()));
    pair.expire();
    if let Some(report) = exchange.report
        && pair
            .pending
            .as_ref()
            .is_some_and(|(plan, _)| plan.id == report.id)
        && let Some((plan, began)) = pair.pending.take()
        && report.applied
        && enabled
    {
        commit_pair(shared, plan, began).await;
    }
    let request = exchange.request.or_else(|| {
        shared.updates.deferred_pair().map(|version| UpdateIntent {
            version,
            force: false,
            defer: false,
        })
    });
    let decision = request.map(|intent| pair.propose(shared, intent));
    UpdateExchange {
        status: status(shared),
        plan: pair.pending.as_ref().map(|(plan, _)| plan.clone()),
        decision,
    }
}

impl Pairing {
    /// Records an agreed version and operation id durably before asking Concierge to apply it.
    fn propose(&mut self, shared: &Shared, intent: UpdateIntent) -> UpdateDecision {
        self.expire();
        let local = status(shared);
        if local.ready.as_ref() != Some(&intent.version) {
            return UpdateDecision::Stale;
        }
        let Some((peer, seen)) = &self.peer else {
            return UpdateDecision::Waiting;
        };
        if seen.elapsed() > PEER_FRESHNESS || peer.ready.as_ref() != Some(&intent.version) {
            return UpdateDecision::Waiting;
        }
        let count = local.turns_running.saturating_add(peer.turns_running);
        if count > 0 && !intent.force {
            return UpdateDecision::TurnsRunning { count };
        }
        if let Some((pending, _)) = &self.pending {
            return if pending.intent == intent {
                UpdateDecision::Accepted
            } else {
                UpdateDecision::Waiting
            };
        }
        let id = uuid::Uuid::now_v7().simple().to_string();
        let receipt = UpdateReceipt::pending(id.clone());
        if !write_receipt(shared, &receipt) {
            return UpdateDecision::Waiting;
        }
        self.pending = Some((UpdatePlan { id, intent }, Instant::now()));
        UpdateDecision::Accepted
    }

    /// Releases a plan whose peer never acknowledged it. Its watchdog handles any partial swap.
    fn expire(&mut self) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(_, began)| began.elapsed() >= PAIR_WINDOW)
        {
            self.pending = None;
        }
    }
}

/// Applies Ensemblr's copy, then publishes the durable barrier for both daemons to relaunch.
async fn commit_pair(shared: &Arc<Shared>, plan: UpdatePlan, began: Instant) {
    let Some(path) = receipt_path(&shared.config.places.data_dir, &plan.id) else {
        return;
    };
    let gate = PairGate::new(path, &plan);
    let result = install(shared, plan.intent, Some(gate.clone())).await;
    if result != UpdateRestart::Accepted || began.elapsed() >= PAIR_WINDOW {
        tracing::warn!(?result, "the paired Ensemblr update could not finish");
        return;
    }
    match gate.commit() {
        Ok(true) => shared.updates.finish_pair(&gate),
        Ok(false) => tracing::warn!("the paired update expired before both installs committed"),
        Err(error) => tracing::warn!(%error, "couldn't commit the paired update receipt"),
    }
}

/// Persists the coordinator's interlock in its durable data directory.
fn write_receipt(shared: &Shared, receipt: &UpdateReceipt) -> bool {
    let Some(path) = receipt_path(&shared.config.places.data_dir, &receipt.id) else {
        return false;
    };
    let result = serde_json::to_vec(receipt)
        .map_err(std::io::Error::other)
        .and_then(|bytes| ensemblr_update::marker::write_atomic(&path, &bytes));
    if let Err(error) = result {
        tracing::warn!(%error, "couldn't persist the paired update receipt");
        return false;
    }
    true
}

/// Reports only versions actually staged and currently eligible for an update.
fn status(shared: &Shared) -> UpdateStatus {
    let snapshot = shared.updates.snapshot();
    UpdateStatus {
        enabled: snapshot.automatic_updates,
        ready: match snapshot.state {
            UpdateState::Ready { version } if snapshot.automatic_updates => Some(version),
            _ => None,
        },
        turns_running: shared.agent.modes.running_turns(),
    }
}

/// Looks for an installed Concierge before allowing Ensemblr to update alone.
fn concierge_installed() -> bool {
    let Some(home) = ensemblr_protocol::places::home() else {
        return false;
    };
    if cfg!(target_os = "macos") {
        return Path::new("/Applications/Concierge.app").is_dir()
            || home.join("Applications/Concierge.app").is_dir()
            || home
                .join("Library/Application Support/Concierge/concierge.db")
                .is_file();
    }
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    config
        .join("systemd/user/concierge-daemon.service")
        .is_file()
}
