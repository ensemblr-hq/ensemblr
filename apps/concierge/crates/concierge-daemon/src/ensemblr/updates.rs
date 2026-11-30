//! Concierge's update hints over its authenticated Bridge connection.

use std::sync::Arc;
use std::time::Duration;

use concierge_protocol::{UpdatePolicy, UpdateRestart};
use ensemblr_bridge::ops::EXCHANGE_UPDATES;
use ensemblr_bridge::updates::ExchangeUpdates;
use tokio::sync::watch;

use super::client;
use crate::registry::{Registry, Shared};

const POLL: Duration = Duration::from_secs(2);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

/// Offers the version chosen by Concierge's user in one bounded exchange.
pub(crate) async fn publish(shared: &Shared, version: String) {
    if let Some(answer) = send(shared, Some(version)).await
        && let Some(available) = answer.available
    {
        shared.updates.worker.receive_available_hint(available);
    }
}

/// Polls the Bridge for updates irrespective of which Task, if any, is the Bridge Task.
pub(super) async fn run(registry: Arc<Registry>, mut stopping: watch::Receiver<bool>) {
    let shared = &registry.shared;
    if shared.updates.worker.snapshot().policy != UpdatePolicy::SelfUpdating {
        return;
    }
    let mut timer = tokio::time::interval(POLL);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            biased;
            _ = stopping.changed() => break,
            _ = timer.tick() => {}
        }
        let answer = tokio::select! {
            biased;
            _ = stopping.changed() => break,
            answer = send(shared, None) => answer,
        };
        if let Some(answer) = answer {
            receive(&registry, answer);
        }
    }
}

/// Handles each authenticated hint once using the ordinary local install admission.
fn receive(registry: &Arc<Registry>, hints: ExchangeUpdates) {
    let updates = &registry.shared.updates.worker;
    if let Some(available) = hints.available {
        updates.receive_available_hint(available);
    }
    if let Some(version) = hints
        .restarting
        .and_then(|version| updates.receive_restart_hint(version))
    {
        let registry = Arc::clone(registry);
        tokio::spawn(async move {
            if let UpdateRestart::TurnsRunning { .. } =
                crate::updates::install(&registry, version.clone(), false, false, false).await
            {
                let _deferred =
                    crate::updates::install(&registry, version, false, true, false).await;
            }
        });
    }
}

/// Exchanges version-only data over the existing same-version Bridge.
async fn send(shared: &Shared, restarting: Option<String>) -> Option<ExchangeUpdates> {
    let endpoint = shared.ensemblr.link().endpoint?;
    let args = ExchangeUpdates {
        available: shared.updates.worker.available_hint(),
        restarting,
    };
    let answer: ExchangeUpdates = tokio::time::timeout(
        REQUEST_TIMEOUT,
        client::invoke(&endpoint, EXCHANGE_UPDATES, &args, REQUEST_TIMEOUT),
    )
    .await
    .ok()?
    .ok()?;
    answer.check().ok()?;
    Some(answer)
}
