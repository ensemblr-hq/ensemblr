//! The engine (ADR 0250): a task the daemon starts with itself, with no app
//! attached, that ticks and runs what is due.
//!
//! It re-decides ADR 0021 for `every`. Any number of missed ticks fire once,
//! at the first tick after the daemon starts or the Machine wakes (cause
//! `catch-up`). A clock that went back fires nothing and moves the last-fired
//! time back to now. A tick that falls due while one of the Project's runs is
//! queued or running is skipped, logged and consumed: the last-fired time
//! moves to now, so it isn't retried at once. One run of a Project holds it
//! against every other automation of that Project.
//!
//! The due rule itself is [`ensemblr_core::automation::interval::decide`].

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_core::automation::interval::{Decision, decide};
use ensemblr_core::automation::state::{AutomationState, state_of};
use ensemblr_core::{AutomationName, ProjectId};
use tokio::task::JoinSet;
use tokio::time::{Instant, MissedTickBehavior};

use super::run::{self, Mode, Refused};
use super::store::{self, Enabled};
use super::{checkout, view};
use crate::shared::Shared;

/// How often the engine looks at the Projects with an automation turned on.
/// The shortest `every` is a minute, so half a minute never lets a firing
/// run a whole tick late.
pub(crate) const TICK: Duration = Duration::from_secs(30);

/// Marks the runs a stopped daemon left queued or running `cancelled`, then
/// starts the loop on the daemon's runtime, when there is one.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
pub(super) fn start(shared: &Arc<Shared>) {
    sweep(shared);
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        let task = runtime.spawn(run_loop(Arc::downgrade(shared), TICK));
        shared.automations.track(task);
    }
}

/// Cancels the runs whose jobs died with the last daemon: no job is left, so
/// they must not hold their Projects.
pub(super) fn sweep(shared: &Shared) {
    let now = shared.automations.now();
    match store::cancel_stale(&mut shared.state.store(), now) {
        Ok(projects) => {
            for project in projects {
                tracing::info!(%project, "an automation run was left by a stopped daemon: cancelled");
            }
        }
        Err(error) => tracing::warn!(%error, "couldn't cancel the automation runs a stopped daemon left"),
    }
}

/// Ticks every `tick` until the daemon is gone. The first tick comes one
/// `tick` after it starts.
///
/// # Arguments
///
/// * `shared` - the daemon's state, weak so the loop alone never keeps it open.
/// * `tick` - the time between ticks.
pub(super) async fn run_loop(shared: Weak<Shared>, tick: Duration) {
    let mut ticks = tokio::time::interval_at(Instant::now() + tick, tick);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut running = JoinSet::new();
    loop {
        ticks.tick().await;
        let Some(shared) = shared.upgrade() else {
            return;
        };
        while running.try_join_next().is_some() {}
        let now = shared.automations.now();
        spawn_ticks(&shared, now, &mut running);
    }
}

/// Looks at every Project with an automation turned on and runs what is due
/// at `now`, in milliseconds since the Unix epoch, and returns when every
/// Project's tick is over. The Projects tick concurrently, so one stuck on a
/// fetch delays no other.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `now` - the time.
pub(crate) async fn tick_once(shared: &Arc<Shared>, now: i64) {
    let mut ticks = JoinSet::new();
    spawn_ticks(shared, now, &mut ticks);
    while ticks.join_next().await.is_some() {}
}

/// Starts one task into `ticks` for each Project with an automation turned
/// on whose last tick is over; a Project still in its last tick, stuck on a
/// fetch say, is left to it, so its fetches don't pile up.
fn spawn_ticks(shared: &Arc<Shared>, now: i64, ticks: &mut JoinSet<()>) {
    let projects = match store::enabled_projects(&shared.state.store()) {
        Ok(projects) => projects,
        Err(error) => {
            tracing::warn!(%error, "couldn't read which Projects have automations on");
            return;
        }
    };
    for project in projects {
        if !shared.automations.claim_tick(project) {
            tracing::info!(%project, "its last tick is still going: this one is left out");
            continue;
        }
        let claim = Claim {
            shared: Arc::clone(shared),
            project,
        };
        ticks.spawn(async move {
            project_tick(&claim.shared, project, now).await;
        });
    }
}

/// A Project's claim on its tick, given back when the tick ends or is
/// dropped.
struct Claim {
    shared: Arc<Shared>,
    project: ProjectId,
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.shared.automations.release_tick(self.project);
    }
}

/// What one Project's tick works from.
struct Facts {
    enabled: BTreeMap<AutomationName, Enabled>,
    fired: BTreeMap<AutomationName, i64>,
    busy: bool,
}

/// Reads what the tick of `project` needs from the store.
fn facts(shared: &Shared, project: ProjectId) -> Option<Facts> {
    let store = shared.state.store();
    let read = || -> Result<Facts, crate::store::StoreError> {
        Ok(Facts {
            enabled: store::enabled(&store, project)?,
            fired: store::last_fired(&store, project)?,
            busy: store::active(&store, project)?.is_some(),
        })
    };
    match read() {
        Ok(facts) => Some(facts),
        Err(error) => {
            tracing::warn!(%project, %error, "couldn't read the Project's automations");
            None
        }
    }
}

/// One Project's tick: decides each turned-on automation in name order and
/// fires at most one, since a run holds the whole Project.
async fn project_tick(shared: &Arc<Shared>, project: ProjectId, now: i64) {
    let Some(facts) = facts(shared, project) else {
        return;
    };
    let mut cached = shared.automations.cached(shared, project);
    if cached.declared.is_none() && !facts.busy {
        refetch(shared, project).await;
        cached = shared.automations.cached(shared, project);
    }
    let Some(declared) = cached.declared else {
        return;
    };
    let mut names: Vec<AutomationName> = facts.enabled.keys().copied().collect();
    names.sort_by(|first, second| first.as_str().cmp(second.as_str()));
    let mut busy = facts.busy;
    for name in names {
        let (Some(automation), Some(approved)) = (declared.get(&name), facts.enabled.get(&name))
        else {
            continue;
        };
        if state_of(automation.fingerprint(), Some(approved.fingerprint), false)
            == AutomationState::Changed
        {
            continue;
        }
        let since = facts.fired.get(&name).copied().unwrap_or(approved.enabled_at);
        match decide(automation.every, since, now, busy) {
            Decision::NotDue { .. } => {}
            Decision::ClockBack => {
                tracing::info!(%project, automation = %name, "the clock went back: nothing fires");
                consume(shared, project, name, now);
            }
            Decision::Skipped => {
                tracing::info!(%project, automation = %name, "skipped: a run of this Project is still going");
                consume(shared, project, name, now);
            }
            Decision::Due { cause } => {
                busy = true;
                fire(shared, project, name, Mode::Interval { since, cause }, now).await;
            }
        }
    }
}

/// Moves `automation`'s last-fired time to `now` without a run.
fn consume(shared: &Shared, project: ProjectId, automation: AutomationName, now: i64) {
    if let Err(error) = store::set_last_fired(&mut shared.state.store(), project, automation, now) {
        tracing::warn!(%project, %error, "couldn't move an automation's last-fired time");
        return;
    }
    view::push(shared, project);
}

/// Starts the run and logs why it didn't happen.
async fn fire(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    mode: Mode,
    now: i64,
) {
    match run::start(shared, project, automation, mode, now).await {
        Ok(started) => tracing::info!(%project, %automation, run = %started.id, "an automation run was queued"),
        Err(Refused::Changed) => {
            tracing::info!(%project, %automation, "its command changed: it stays off until enabled again");
            view::push(shared, project);
        }
        Err(refused) => tracing::info!(%project, %automation, ?refused, "no automation run was started"),
    }
}

/// Makes the checkout of a Project that has automations on but no checkout,
/// under the Project's gate.
async fn refetch(shared: &Shared, project: ProjectId) {
    let gate = shared.automations.gate(project);
    let _held = gate.lock().await;
    if checkout::exists(shared, project) {
        return;
    }
    match checkout::refresh(shared, project).await {
        Ok(_) => shared.automations.put_cached(
            project,
            super::Cached {
                declared: checkout::declared(shared, project).map(Arc::new),
                fetch_error: None,
            },
        ),
        Err(error) => shared
            .automations
            .put_fetch_error(shared, project, Some(error.0)),
    }
}
