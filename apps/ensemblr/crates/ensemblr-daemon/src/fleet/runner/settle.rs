//! Stopping for a pick this Machine no longer holds (ADR 0276): it cancels its
//! runs that have no process, waits until nothing of its automations is at
//! work and then confirms, under the change lock that every start takes too.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::{Pick, stopped, stopping};

use crate::automation::store;
use crate::fleet::requests;
use crate::shared::Shared;
use crate::{compute_queue, leftovers};

/// How often an owed stop is looked at again: a Session that goes idle and an
/// issue that moves on tell nobody.
const POLL: Duration = Duration::from_secs(30);

/// Settles what is owed each time something changed, and every [`POLL`] while
/// something still is, until aborted.
pub(in crate::fleet) async fn run(shared: Arc<Shared>) {
    loop {
        let left = leftovers_remain(&shared).await;
        let owed = settle(&shared).await;
        tokio::select! {
            () = shared.fleet.runner.settle.notified() => {}
            () = tokio::time::sleep(POLL), if left || owed => {}
        }
    }
}

/// Tries again to stop what a dead daemon's runs left.
///
/// # Returns
///
/// Whether any is still unsettled.
async fn leftovers_remain(shared: &Arc<Shared>) -> bool {
    let shared = Arc::clone(shared);
    tokio::task::spawn_blocking(move || leftovers::retry_automations(&shared))
        .await
        .unwrap_or(true)
}

/// This Machine and the pick it has to stop for, if it does. One whose key
/// isn't loaded can't confirm anything, so it owes nothing yet.
fn owes(shared: &Shared) -> Option<(MachineKey, Pick)> {
    let me = shared.fleet.secret()?.public();
    stopping(&shared.fleet.list())
        .into_iter()
        .find(|(machine, _)| *machine == me)
}

/// Whether a run is queued or running here, or a dead daemon's may be. A store
/// that can't say counts as yes.
pub(super) fn is_running(shared: &Shared) -> bool {
    let unfinished = store::unfinished(&shared.state.store());
    unfinished.map_or_else(
        |error| {
            tracing::warn!(%error, "couldn't tell whether an automation is running");
            true
        },
        |runs| !runs.is_empty(),
    ) || leftovers::automations_left(shared)
}

/// Confirms the stop this Machine owes, once nothing it covers is at work.
///
/// # Returns
///
/// Whether it still owes one, to be looked at again.
async fn settle(shared: &Arc<Shared>) -> bool {
    let Some(owed) = owes(shared) else {
        return false;
    };
    cancel_waiting(shared, owed).await;
    if is_running(shared) || holds_an_issue(shared).await {
        return true;
    }
    let _turn = shared.fleet.change.lock().await;
    if owes(shared) != Some(owed) || is_running(shared) {
        return true;
    }
    let (me, pick) = owed;
    if let Err(failure) = requests::commit(shared, stopped(&shared.fleet.list(), me, pick)).await {
        tracing::warn!(%failure, "couldn't confirm that this Machine stopped its automations");
        return true;
    }
    tracing::info!("this Machine stopped its automations");
    false
}

/// Cancels the runs that have no process yet, each under its Project's gate
/// and only while this Machine still owes `owed`: a run that was permitted
/// again meanwhile is left alone. The job is looked up by the run's own id, so
/// a later run of the same automation is never the one cancelled.
async fn cancel_waiting(shared: &Arc<Shared>, owed: (MachineKey, Pick)) {
    let runs = match store::unfinished(&shared.state.store()) {
        Ok(runs) => runs,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the automation runs to cancel");
            return;
        }
    };
    for (project, run) in runs {
        let gate = shared.automations.gate(project);
        let _held = gate.lock().await;
        if owes(shared) != Some(owed) {
            return;
        }
        if let Some(job) = shared.automations.job_of(run) {
            compute_queue::cancel_unspawned(shared, job);
        }
    }
}

/// Whether a pickup of this Environment still has its Session at work on an
/// issue that is ready. No pickup can run yet, so none does.
#[expect(
    clippy::unused_async,
    reason = "the pickup engine's `holds_an_issue` reads the trackers"
)]
async fn holds_an_issue(_shared: &Arc<Shared>) -> bool {
    false
}
