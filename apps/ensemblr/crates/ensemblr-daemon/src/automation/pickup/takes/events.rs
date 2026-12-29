//! When domains are resolved, when old work is polled, and what is dropped once
//! no work needs it.

use std::time::Duration;

use ensemblr_core::AutomationRef;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::{for_repository, stopping};
use futures_util::FutureExt as _;
use tokio::sync::Notify;

use super::{
    Arc, PickedSession, ProjectId, Shared, StoreError, approvals, at_work, captures, charge,
    commit, hold, lock, picked_sessions, refresh, resolved, runner, store,
};

/// The pause after a first failed refresh. Each further one doubles it.
const FIRST_PAUSE: Duration = Duration::from_secs(1);

/// The longest pause between two refreshes of one Project.
const LONGEST_PAUSE: Duration = Duration::from_secs(300);

/// Marks Project domains dirty after a configuration or account event in
/// `shared`, and has what no work needs any more dropped.
pub(crate) fn changed(shared: &Shared) {
    lock(&shared.automations.takes_dirty).extend(shared.state.records().projects.keys().copied());
    shared.automations.wake_engine();
}

/// Refreshes `project` after an event in `shared`, retrying with a growing pause.
/// An event while that goes on ends the pause and has it refreshed once more.
pub(crate) fn schedule(shared: &Arc<Shared>, project: ProjectId) {
    let event = Arc::new(Notify::new());
    {
        let mut refreshing = lock(&shared.automations.takes_refreshing);
        if let Some(going) = refreshing.get(&project) {
            going.notify_one();
            return;
        }
        refreshing.insert(project, Arc::clone(&event));
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        let mut pause = FIRST_PAUSE;
        while !settled(&shared, project, &event).await {
            pause = rest(pause, &event).await;
        }
        poll(&shared, project);
    });
}

/// Refreshes `project` once, and again for each `event` that came meanwhile.
/// Returns whether it is done, which takes it off the ones going on.
async fn settled(shared: &Arc<Shared>, project: ProjectId, event: &Notify) -> bool {
    loop {
        let refreshed = refresh(shared, project).await;
        if let Err(error) = &refreshed {
            tracing::warn!(%project, %error, "couldn't refresh pickup source publication");
        }
        let done = matches!(refreshed, Ok(true))
            || !shared.state.records().projects.contains_key(&project);
        let mut refreshing = lock(&shared.automations.takes_refreshing);
        if event.notified().now_or_never().is_none() {
            if done {
                refreshing.remove(&project);
            }
            return done;
        }
    }
}

/// Waits for `pause` or an `event`, whichever comes first.
/// Returns the pause after the next failure.
async fn rest(pause: Duration, event: &Notify) -> Duration {
    tokio::select! {
        () = tokio::time::sleep(pause) => (pause * 2).min(LONGEST_PAUSE),
        () = event.notified() => FIRST_PAUSE,
    }
}

/// Polls old work only for debts or pending withdrawals in `shared`, drops what
/// no work needs and publishes the rest, without waiting for a tracker.
/// Returns whether all old work could be attributed.
/// # Errors
/// Returns publication-storage failures.
pub(crate) async fn before_stop(shared: &Arc<Shared>) -> Result<bool, StoreError> {
    let projects: Vec<_> = shared.state.records().projects.keys().copied().collect();
    for project in projects {
        poll(shared, project);
    }
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    tidy(shared, &turn)?;
    commit(shared, &turn).await
}

/// Asks in a task of its own whether `project`'s old work in `shared` still holds
/// an issue, if anything waits for that, and withdraws what is verified drained.
fn poll(shared: &Arc<Shared>, project: ProjectId) {
    if !needs_drain(shared, project) || !lock(&shared.automations.takes_draining).insert(project) {
        return;
    }
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        if let Err(error) = drain(&shared, project).await {
            tracing::warn!(%project, %error, "couldn't withdraw drained pickup sources");
        }
        lock(&shared.automations.takes_draining).remove(&project);
    });
}

/// Withdraws `project`'s work in `shared` once no tracker says an issue is held.
/// # Errors
/// Returns publication-storage failures.
async fn drain(shared: &Arc<Shared>, project: ProjectId) -> Result<(), StoreError> {
    let sessions = picked_sessions(shared)
        .into_iter()
        .filter(|picked| picked.project == project)
        .map(|picked| picked.session)
        .collect::<Vec<_>>();
    if hold::holds_an_issue(shared, Some(&[project])).await {
        return Ok(());
    }
    let turn = Arc::clone(&shared.fleet.change).lock_owned().await;
    lock(&shared.automations.pickup_drained).extend(sessions);
    tidy(shared, &turn)?;
    commit(shared, &turn).await.map(drop)
}

/// What `read`, for whether `project` still has to stop, came to; a failure is
/// logged and counts as nothing to withdraw.
fn logged<T>(project: ProjectId, read: Result<T, StoreError>) -> Option<T> {
    read.inspect_err(|error| {
        tracing::warn!(%project, %error, "couldn't read whether pickup sources can be withdrawn");
    })
    .ok()
}

/// Whether `project` in `shared` owes a stop or has sources awaiting withdrawal.
/// A Session without a snapshot waits for none while its own pickup is on.
fn needs_drain(shared: &Shared, project: ProjectId) -> bool {
    let Some(secret) = shared.fleet.secret() else {
        return false;
    };
    let picked: Vec<_> = picked_sessions(shared)
        .into_iter()
        .filter(|picked| picked.project == project)
        .collect();
    let current = logged(project, resolved(shared))
        .and_then(|mut projects| projects.remove(&project))
        .map(|resolved| resolved.sources)
        .unwrap_or_default();
    let captured = logged(project, shared.state.store().read(captures)).unwrap_or_default();
    let off = |by: AutomationRef| {
        let enabled = approvals::enabled(&shared.state.store(), by.project);
        logged(project, enabled).is_some_and(|enabled| {
            let approval = enabled.get(&by.automation);
            approval.is_none_or(|approval| approval.invalidated || approval.moved)
        })
    };
    owes(shared, project, &picked, secret.public())
        || picked.iter().any(|picked| {
            !lock(&shared.automations.pickup_drained).contains(&picked.session)
                && (off(picked.by)
                    || captured
                        .get(&picked.session)
                        .is_some_and(|sources| !sources.is_subset(&current)))
        })
}

/// Whether the Machine `me` owes a stop for a repository that work of `project`
/// is charged to, its `picked` Sessions from before a Move included. A charge
/// that can't be read counts.
fn owes(shared: &Shared, project: ProjectId, picked: &[PickedSession], me: MachineKey) -> bool {
    let list = shared.fleet.list();
    std::iter::once(None)
        .chain(list.repositories.keys().map(|key| Some(key.as_str())))
        .filter(|scope| {
            stopping(&for_repository(&list, *scope))
                .iter()
                .any(|(machine, _)| *machine == me)
        })
        .any(|scope| {
            charge::charged(shared, scope).map_or(true, |charged| {
                charged.contains(&project)
                    || picked
                        .iter()
                        .any(|picked| charged.contains(&picked.by.project))
            })
        })
}

/// Drops under `turn` what no work of `shared` needs: the drained ids of Sessions
/// that went or work again, saved domains and snapshots, and the charges of idle
/// Projects. It asks no tracker.
/// # Errors
/// Returns failed reads or writes.
fn tidy(shared: &Shared, turn: &runner::Turn) -> Result<(), StoreError> {
    let picked = picked_sessions(shared);
    let drained = {
        let mut drained = lock(&shared.automations.pickup_drained);
        drained.retain(|session| {
            picked.iter().any(|picked| picked.session == *session) && !at_work(shared, *session)
        });
        drained.clone()
    };
    store::prune(shared, turn, &picked)?;
    let unfinished = approvals::unfinished(&shared.state.store())?;
    let charged = charge::all(shared)?.into_iter().map(|(project, _)| project);
    for project in charged.collect::<std::collections::BTreeSet<_>>() {
        let busy = unfinished.iter().any(|(own, _)| *own == project)
            || picked.iter().any(|picked| {
                (picked.project == project || picked.by.project == project)
                    && !drained.contains(&picked.session)
            })
            || crate::leftovers::automations_left_for(shared, &[project]);
        if !busy {
            charge::clear(shared, project)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn an_event_ends_a_retrys_pause_and_starts_the_next_one_short() {
        let started = tokio::time::Instant::now();
        let event = Notify::new();
        assert_eq!(rest(LONGEST_PAUSE, &event).await, LONGEST_PAUSE);
        assert_eq!(started.elapsed(), LONGEST_PAUSE);

        event.notify_one();

        assert_eq!(rest(LONGEST_PAUSE, &event).await, FIRST_PAUSE);
        assert_eq!(started.elapsed(), LONGEST_PAUSE);
    }
}
