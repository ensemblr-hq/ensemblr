//! Concierge's machine-wide update exchange over its authenticated Bridge connection.

use std::sync::Arc;
use std::time::Duration;

use concierge_protocol::{EnsemblrState, UpdatePolicy, UpdateRestart, UpdateState};
use ensemblr_bridge::ops::EXCHANGE_UPDATES;
use ensemblr_bridge::updates::{
    ExchangeUpdates, UpdateDecision, UpdateExchange, UpdateIntent, UpdatePlan, UpdateReport,
    UpdateStatus, receipt_path,
};
use ensemblr_update::daemon::PairGate;
use tokio::sync::watch;

use super::{Bridge, client};
use crate::registry::{Registry, Shared};

const POLL: Duration = Duration::from_secs(2);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Submits a local restart or quit to Ensemblr when it is installed.
pub(crate) async fn request(shared: &Shared, intent: UpdateIntent) -> Option<UpdateRestart> {
    let bridge = &shared.ensemblr;
    if !installed(shared, bridge) {
        return None;
    }
    let exchange = send(shared, Some(intent), None).await;
    let disposition = match exchange.and_then(|answer| answer.decision) {
        Some(UpdateDecision::Accepted) => UpdateRestart::Accepted,
        Some(UpdateDecision::Stale) => UpdateRestart::Stale,
        Some(UpdateDecision::TurnsRunning { count }) => UpdateRestart::TurnsRunning { count },
        Some(UpdateDecision::Waiting) | None => UpdateRestart::PeerWaiting,
    };
    Some(disposition)
}

/// Follows Ensemblr hints and plans irrespective of which Task, if any, is the Bridge Task.
pub(super) async fn run(registry: Arc<Registry>, mut stopping: watch::Receiver<bool>) {
    let shared = &registry.shared;
    if shared.updates.worker.snapshot().policy != UpdatePolicy::SelfUpdating {
        return;
    }
    let bridge = &shared.ensemblr;
    let Some(data) = bridge
        .data_dir
        .as_deref()
        .or_else(|| bridge.file.as_deref()?.parent())
    else {
        return;
    };
    let mut timer = tokio::time::interval(POLL);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut latest_hint = None;
    let mut applied: Option<(UpdateReport, PairGate)> = None;
    loop {
        tokio::select! {
            biased;
            _ = stopping.changed() => break,
            _ = timer.tick() => {}
        }
        if let Some((report, gate)) = &applied
            && report.applied
            && gate.committed()
        {
            shared.updates.worker.finish_pair(gate);
        }
        let report = applied.as_ref().map(|(report, _)| report.clone());
        let request = shared
            .updates
            .worker
            .deferred_pair()
            .map(|version| UpdateIntent {
                version,
                force: false,
                defer: false,
            });
        let Some(exchange) = send(shared, request, report).await else {
            continue;
        };
        let hint = exchange.status.ready;
        if hint != latest_hint && hint.is_some() && hint != status(shared).ready {
            shared.updates.worker.check_soon();
        }
        latest_hint = hint;
        if let Some(plan) = exchange.plan
            && applied
                .as_ref()
                .is_none_or(|(report, _)| report.id != plan.id)
        {
            let Some(receipt) = receipt_path(data, &plan.id) else {
                continue;
            };
            let gate = PairGate::new(receipt, &plan);
            let report = apply(&registry, plan, gate.clone()).await;
            applied = Some((report, gate));
        }
    }
}

/// Applies the reviewed version locally and reports whether the paired operation can finish.
async fn apply(registry: &Arc<Registry>, plan: UpdatePlan, gate: PairGate) -> UpdateReport {
    let installed = crate::updates::install(registry, plan.intent, Some(gate)).await;
    UpdateReport {
        id: plan.id,
        applied: installed == UpdateRestart::Accepted,
    }
}

/// Exchanges versions and a plan over the endpoint already checked for the exact app version.
async fn send(
    shared: &Shared,
    request: Option<UpdateIntent>,
    report: Option<UpdateReport>,
) -> Option<UpdateExchange> {
    let endpoint = shared.ensemblr.link().endpoint?;
    let args = ExchangeUpdates {
        status: status(shared),
        request,
        report,
    };
    client::invoke(&endpoint, EXCHANGE_UPDATES, &args, REQUEST_TIMEOUT)
        .await
        .ok()
}

/// Reports Concierge's currently staged version and the turns a restart would interrupt.
fn status(shared: &Shared) -> UpdateStatus {
    let snapshot = shared.updates.worker.snapshot();
    UpdateStatus {
        enabled: snapshot.automatic_updates,
        ready: match snapshot.state {
            UpdateState::Ready { version } if snapshot.automatic_updates => Some(version),
            _ => None,
        },
        turns_running: shared.busy_tasks(),
    }
}

/// Distinguishes standalone Concierge from an offline or version-mismatched peer.
fn installed(shared: &Shared, bridge: &Bridge) -> bool {
    bridge.file.is_some()
        && (bridge.link().state != EnsemblrState::NotInstalled
            || cfg!(target_os = "macos")
                && (std::path::Path::new("/Applications/Ensemblr.app").is_dir()
                    || shared
                        .layout
                        .home()
                        .join("Applications/Ensemblr.app")
                        .is_dir()))
}
