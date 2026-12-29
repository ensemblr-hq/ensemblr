//! Repository-scoped confirmations, without waiting for unrelated Projects.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::{Held, Pick, for_repository, stopped, stopping};
use futures_util::future::join_all;

use super::{allowed, allowed_project, ask};
use crate::automation::{charge, pickup, store};
use crate::fleet::requests;
use crate::shared::Shared;
use crate::{compute_queue, leftovers};

/// How often work and tracker markers are checked again.
const POLL: Duration = Duration::from_secs(30);

/// Settles each repository of `shared` independently until daemon shutdown.
pub(in crate::fleet) async fn run(shared: Arc<Shared>) {
    loop {
        ask(&shared).await;
        let left = leftovers_remain(&shared).await;
        let (owed, published) = tokio::join!(settle(&shared), pickup::takes::before_stop(&shared));
        if let Err(error) = published {
            tracing::warn!(%error, "could not refresh pickup publications");
        }
        let published = shared
            .fleet
            .list()
            .takes
            .values()
            .any(|(_, sources)| !sources.is_empty());
        let unasked = allowed(&shared) == Err(Held::Unasked);
        tokio::select! {
            () = shared.fleet.runner.settle.notified() => {}
            () = tokio::time::sleep(POLL), if left || owed || unasked || published => {}
        }
    }
}

/// Retries leftover groups of `shared`, returning whether any remain.
async fn leftovers_remain(shared: &Arc<Shared>) -> bool {
    let shared = Arc::clone(shared);
    tokio::task::spawn_blocking(move || leftovers::retry_automations(&shared))
        .await
        .unwrap_or(true)
}

/// Returns the exact debt of this Machine for `repository` in `shared`.
fn owes(shared: &Shared, repository: Option<&str>) -> Option<(MachineKey, Pick)> {
    let me = shared.fleet.secret()?.public();
    let list = shared.fleet.list();
    let scope = for_repository(&list, repository);
    stopping(&scope)
        .into_iter()
        .find(|(machine, _)| *machine == me)
        .or_else(|| {
            repository
                .and_then(|repository| list.repositories.get(repository))
                .filter(|duties| duties.get(me).is_none())
                .map(|_| {
                    (
                        me,
                        Pick {
                            revision: 0,
                            by: me,
                        },
                    )
                })
        })
}

/// Whether `repository` in `shared` has running or unknown automation work, a
/// pickup Session at work included. It asks no tracker.
pub(super) fn is_running(shared: &Shared, repository: Option<&str>) -> bool {
    let Ok(projects) = charge::charged(shared, repository) else {
        return true;
    };
    store::unfinished(&shared.state.store()).map_or(true, |runs| {
        runs.iter().any(|(project, _)| projects.contains(project))
    }) || leftovers::automations_left_for(shared, &projects)
        || pickup::working(shared, Some(&projects))
}

/// Settles all scopes of `shared` concurrently and returns whether polling remains needed.
pub(super) async fn settle(shared: &Arc<Shared>) -> bool {
    let repositories: Vec<_> = std::iter::once(None)
        .chain(shared.fleet.list().repositories.keys().cloned().map(Some))
        .collect();
    let pending = join_all(
        repositories
            .iter()
            .map(|repository| settle_repository(shared, repository.as_deref())),
    )
    .await;
    pending.into_iter().any(|pending| pending)
}

/// Pays `repository`'s debt in `shared` only after that repository's work drains.
/// Returns whether its debt remains, including unreadable tracker state.
async fn settle_repository(shared: &Arc<Shared>, repository: Option<&str>) -> bool {
    let Some(owed) = owes(shared, repository) else {
        return false;
    };
    cancel_waiting(shared, repository).await;
    let Ok(projects) = charge::charged(shared, repository) else {
        return true;
    };
    if is_running(shared, repository) || pickup::holds_an_issue(shared, Some(&projects)).await {
        return true;
    }
    let _turn = shared.fleet.change.lock().await;
    if owes(shared, repository) != Some(owed) || is_running(shared, repository) {
        return true;
    }
    let (me, pick) = owed;
    let mut list = shared.fleet.list();
    match pickup::takes::augment(shared, &mut list) {
        Ok(true) => {}
        Ok(false) => return true,
        Err(error) => {
            tracing::warn!(%error, "could not verify pickup sources before confirming stop");
            return true;
        }
    }
    let next = stopped(&list, repository, me, pick);
    let idle = || !is_running(shared, repository);
    match requests::commit_if(shared, next, idle).await {
        Ok(paid) => !paid,
        Err(failure) => {
            tracing::warn!(%failure, "couldn't confirm that this Machine stopped repository automations");
            true
        }
    }
}

/// Cancels queued jobs of `repository` in `shared` only when their own permission fails now.
async fn cancel_waiting(shared: &Arc<Shared>, repository: Option<&str>) {
    let (Ok(projects), Ok(runs)) = (
        charge::charged(shared, repository),
        store::unfinished(&shared.state.store()),
    ) else {
        return;
    };
    for (project, run) in runs {
        if !projects.contains(&project) {
            continue;
        }
        let gate = shared.automations.gate(project);
        let _held = gate.lock().await;
        if allowed_project(shared, project).is_err_and(|held| held != Held::Unasked)
            && let Some(job) = shared.automations.job_of(run)
        {
            compute_queue::cancel_unspawned(shared, job);
        }
    }
}
