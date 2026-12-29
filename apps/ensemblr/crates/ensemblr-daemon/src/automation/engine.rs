//! The engine (ADR 0250): a task the daemon starts with itself, with no app
//! attached, that ticks and runs what is due.
//!
//! It re-decides ADR 0021 for `every`. Any number of missed ticks fire once,
//! at the first tick after the daemon starts, which comes at once, or the
//! Machine wakes (cause `catch-up`). A clock that went back fires nothing and
//! moves the last-fired time back to now. A tick that falls due while one of
//! the Project's runs is queued or running is skipped, logged and consumed:
//! the last-fired time moves to now, so it isn't retried at once. One run of
//! a Project holds it against every other automation of that Project.
//!
//! A tick decides on what it reads without the Project's gate, so it only
//! chooses what to try: whatever writes (a run, a skipped tick) decides again
//! under the gate, from the store as it is then. With no automation on the
//! loop sleeps until one is turned on.
//!
//! The due rule itself is [`ensemblr_core::automation::interval::decide`].

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::interval::{Decision, decide};
use ensemblr_core::automation::state::Approval;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use tokio::task::JoinSet;
use tokio::time::MissedTickBehavior;

use super::run::{self, Mode, Refused};
use super::store;
use super::{fetch, pickup, view};
use crate::fleet::runner;
use crate::integrations::links;
use crate::shared::Shared;

/// How often the engine looks at the Projects with an automation turned on.
/// The shortest `every` is a minute, so half a minute never lets a firing
/// run a whole tick late.
pub(crate) const TICK: Duration = Duration::from_secs(30);

/// How long a Project with an automation on that its verified settings don't
/// declare, or with no verified settings, waits between attempts to fetch
/// them, by the daemon's monotonic clock. The settings hold each automation's
/// `every`, so without them nothing says how soon a retry would be due. A
/// failed attempt writes nothing to the store: the list shows the fetch error,
/// and the next attempt waits this long.
const RECOVERY_RETRY: Duration = Duration::from_mins(5);

/// Marks the runs a stopped daemon left queued or running `cancelled`, then
/// starts the loop on the daemon's runtime, when there is one.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
pub(super) fn start(shared: &Arc<Shared>) {
    sweep(shared);
    pickup::takes::changed(shared);
    if store::enabled_projects(&shared.state.store()).is_ok_and(|projects| !projects.is_empty()) {
        shared.automations.wake_engine();
    }
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        let task = runtime.spawn(run_loop(Arc::downgrade(shared), TICK));
        shared.automations.track(task);
    }
}

/// Cancels the runs whose jobs died with the last daemon: no job is left, so
/// they must not hold their Projects.
pub(super) fn sweep(shared: &Shared) {
    let now = shared.automations.now();
    pickup::report::recover(shared, now);
    match store::cancel_stale(&mut shared.state.store(), now) {
        Ok(projects) => {
            for project in projects {
                tracing::info!(%project, "an automation run was left by a stopped daemon: cancelled");
            }
        }
        Err(error) => {
            tracing::warn!(%error, "couldn't cancel the automation runs a stopped daemon left");
        }
    }
}

/// Ticks every `tick` until the daemon is gone, the first at once, so a
/// Project overdue when the daemon starts fires without waiting a tick. It
/// parks while no automation is on, and wakes when one is turned on.
///
/// # Arguments
///
/// * `shared` - the daemon's state, weak so the loop alone never keeps it open.
/// * `tick` - the time between ticks.
pub(super) async fn run_loop(shared: Weak<Shared>, tick: Duration) {
    let mut ticks = tokio::time::interval(tick);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut running = JoinSet::new();
    loop {
        let Some(wake) = shared
            .upgrade()
            .map(|shared| shared.automations.wake_handle())
        else {
            return;
        };
        park(&shared, &wake).await;
        ticks.tick().await;
        let Some(shared) = shared.upgrade() else {
            return;
        };
        while running.try_join_next().is_some() {}
        let now = shared.automations.now();
        spawn_ticks(&shared, now, &mut running, false);
    }
}

/// Returns once an automation may be on. Holds the daemon's state only for
/// the checks, never while it sleeps.
///
/// # Arguments
///
/// * `shared` - the daemon's state, weak.
/// * `wake` - what [`super::Automations::wake_engine`] notifies.
async fn park(shared: &Weak<Shared>, wake: &tokio::sync::Notify) {
    loop {
        match shared.upgrade() {
            Some(shared) if shared.automations.engine_wanted() => return,
            Some(_) => {}
            None => return,
        }
        wake.notified().await;
    }
}

/// Looks at every Project with an automation turned on and runs what is due
/// at `now`, in milliseconds since the Unix epoch, and returns when every
/// Project's tick is over. The Projects tick concurrently, so one stuck on a
/// fetch delays no other.
///
/// Only tests and the daemon's test seam call it, and they want their tick
/// to happen: a Project whose tick the engine's own loop holds, woken by a
/// turn-on say, is waited for instead of left out, which production's loop
/// does so fetches don't pile up.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `now` - the time.
pub(crate) async fn tick_once(shared: &Arc<Shared>, now: i64) {
    let mut ticks = JoinSet::new();
    spawn_ticks(shared, now, &mut ticks, true);
    while ticks.join_next().await.is_some() {}
}

/// Starts one task into `ticks` for each Project with an automation turned
/// on whose last tick is over; a Project still in its last tick, stuck on a
/// fetch say, is left to it, so its fetches don't pile up, unless `wait` says
/// to wait for that tick and then tick.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `now` - the time the ticks decide at, in milliseconds since the Unix
///   epoch.
/// * `ticks` - the set the tasks start in.
/// * `wait` - whether a Project whose last tick is going waits for it.
fn spawn_ticks(shared: &Arc<Shared>, now: i64, ticks: &mut JoinSet<()>, wait: bool) {
    shared.automations.engine_idle();
    let dirty = std::mem::take(&mut *crate::state::lock(&shared.automations.takes_dirty));
    for project in dirty {
        pickup::takes::schedule(shared, project);
    }
    let projects = match store::enabled_projects(&shared.state.store()) {
        Ok(projects) => projects,
        Err(error) => {
            tracing::warn!(%error, "couldn't read which Projects have automations on");
            shared.automations.wake_engine();
            return;
        }
    };
    if !projects.is_empty() {
        shared.automations.wake_engine();
    }
    for project in projects {
        if wait {
            let shared = Arc::clone(shared);
            ticks.spawn(async move {
                let claim = claim_waiting(&shared, project).await;
                project_tick(&claim.shared, project, now, true).await;
            });
            continue;
        }
        if !shared.automations.claim_tick(project) {
            tracing::info!(%project, "its last tick is still going: this one is left out");
            continue;
        }
        let claim = Claim {
            shared: Arc::clone(shared),
            project,
        };
        ticks.spawn(async move {
            project_tick(&claim.shared, project, now, false).await;
        });
    }
}

/// How long [`claim_waiting`] sleeps between looks at a claim that is held.
const CLAIM_POLL: Duration = Duration::from_millis(10);

/// Claims `project`'s tick, waiting for the one that holds it to end.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
///
/// # Returns
///
/// The claim, given back when it is dropped.
async fn claim_waiting(shared: &Arc<Shared>, project: ProjectId) -> Claim {
    while !shared.automations.claim_tick(project) {
        tokio::time::sleep(CLAIM_POLL).await;
    }
    Claim {
        shared: Arc::clone(shared),
        project,
    }
}

/// A Project's claim on its tick, given back when the tick ends or is
/// dropped.
struct Claim {
    shared: Arc<Shared>,
    project: ProjectId,
}

impl Drop for Claim {
    /// Gives the Project's tick claim back.
    fn drop(&mut self) {
        self.shared.automations.release_tick(self.project);
    }
}

/// What one Project's tick works from.
struct Facts {
    enabled: BTreeMap<AutomationName, Approval>,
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

/// One Project's tick: decides each turned-on automation in the order of
/// [`in_turn`]. A run holds the whole Project, so the ones decided after a
/// firing one are skipped. Each is decided from the store and the declarations as they are
/// when its turn comes, since the one before may have fetched or fired. On a
/// Machine that may start nothing now it fetches, fires and consumes nothing,
/// so what is overdue fires once when it may (ADR 0276).
///
/// The Workspaces the pickups are done with are archived after that, apart from
/// the tick so that a slow archive delays no run, and last a pickup another
/// block's Session is done for runs before its interval (ADR 0283).
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `now` - the time, in milliseconds since the Unix epoch.
/// * `wait` - whether the tick ends only once its archives have, as a test's
///   does.
async fn project_tick(shared: &Arc<Shared>, project: ProjectId, now: i64, wait: bool) {
    runner::ask(shared).await;
    if let Err(held) = runner::allowed_project(shared, project) {
        tracing::debug!(%project, ?held, "this Machine starts no automation now");
        return;
    }
    let Some(first) = facts(shared, project) else {
        return;
    };
    if !first.busy
        && needs_recovery(shared, project, &first)
        && shared.automations.recovery_due(project, RECOVERY_RETRY)
    {
        recover(shared, project).await;
    }
    for name in in_turn(shared, project, first.enabled.keys().copied().collect()) {
        let Some(facts) = facts(shared, project) else {
            return;
        };
        let Some(declared) = shared.automations.cached(shared, project).declared else {
            return;
        };
        let (Some(automation), Some(approved)) = (declared.get(&name), facts.enabled.get(&name))
        else {
            continue;
        };
        let picked = links::picked(shared, project);
        if !approved.approves(automation.action.fingerprint(&picked)) {
            continue;
        }
        let since = approved.since(facts.fired.get(&name).copied());
        match decide(automation.every, since, now, facts.busy) {
            Decision::NotDue { .. } => {}
            Decision::ClockBack => {
                tracing::info!(%project, automation = %name, "the clock went back: nothing fires");
                consume(shared, project, name).await;
            }
            Decision::Skipped => {
                tracing::info!(%project, automation = %name, "skipped: a run of this Project is still going");
                consume(shared, project, name).await;
            }
            Decision::Due { cause } => {
                fire(shared, project, name, Mode::Interval { cause }, now).await;
            }
        }
    }
    follow_up(shared, project, now, wait).await;
}

/// What `project`'s pickups ask of its tick at `now`, past its intervals: the
/// archives of the Workspaces they are done with, which a tick that `wait`s
/// sees through, then the run a Session brings forward and its own archive check.
async fn follow_up(shared: &Arc<Shared>, project: ProjectId, now: i64, wait: bool) {
    for archive in pickup::archive_unmarked(shared, project) {
        if wait {
            let _ran = archive.await;
        } else {
            shared.automations.track(archive);
        }
    }
    bring_forward(shared, project, now).await;
    check_finished(shared, project, now).await;
}

/// Runs, before its interval, the first pickup block of `project` for which
/// another block's Session is done since it last fired, when no run holds the
/// Project. The tick stays claimed until that run ends, so a block that falls
/// due meanwhile isn't skipped for it and fires at the next tick.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `now` - the time, in milliseconds since the Unix epoch.
async fn bring_forward(shared: &Arc<Shared>, project: ProjectId, now: i64) {
    let names = facts(shared, project).map(|facts| facts.enabled.into_keys().collect());
    for name in in_turn(shared, project, names.unwrap_or_default()) {
        let Some(ran) = handed_to(shared, project, name, now) else {
            continue;
        };
        if let Some(run) = fire(shared, project, name, Mode::HandOver { ran }, now).await {
            run_over(shared, project, run).await;
            return;
        }
    }
}

/// Runs each idle, approved pickup's archive check once after its own Session
/// ends, using the latest run to consume that end without moving its interval.
async fn check_finished(shared: &Arc<Shared>, project: ProjectId, now: i64) {
    let Some(facts) = facts(shared, project).filter(|facts| !facts.busy) else {
        return;
    };
    let latest = match store::latest(&shared.state.store(), project) {
        Ok(latest) => latest,
        Err(error) => {
            tracing::warn!(%project, %error, "couldn't read the latest runs for archive checks");
            return;
        }
    };
    for (&name, enabled) in &facts.enabled {
        let Some(declared) = shared.automations.cached(shared, project).declared else {
            continue;
        };
        let Some(block) = declared.get(&name) else {
            continue;
        };
        if !matches!(block.action, Action::Pickup { .. })
            || !enabled.approves(block.action.fingerprint(&links::picked(shared, project)))
        {
            continue;
        }
        let Some(latest) = latest.get(&name) else {
            continue;
        };
        let since = enabled.since(facts.fired.get(&name).copied());
        if !pickup::stopped_here(shared, project, name, latest, now) {
            continue;
        }
        if let Some(run) = fire(
            shared,
            project,
            name,
            Mode::ArchiveCheck { ran: since },
            now,
        )
        .await
        {
            run_over(shared, project, run).await;
        }
    }
}

/// When the pickup `name` of `project` last fired, if a run of it is to be
/// brought forward now: the Project is idle, what it declares is what was
/// approved, its interval isn't over and another block's Session is done since.
fn handed_to(shared: &Shared, project: ProjectId, name: AutomationName, now: i64) -> Option<i64> {
    let facts = facts(shared, project).filter(|facts| !facts.busy)?;
    let declared = shared.automations.cached(shared, project).declared?;
    let automation = declared.get(&name)?;
    let Action::Pickup { issues, .. } = &automation.action else {
        return None;
    };
    let approved = facts.enabled.get(&name)?;
    let since = approved.since(facts.fired.get(&name).copied());
    let waits = matches!(
        decide(automation.every, since, now, false),
        Decision::NotDue { .. }
    );
    let picked = links::picked(shared, project);
    (waits
        && approved.approves(automation.action.fingerprint(&picked))
        && pickup::stopped_elsewhere(shared, project, name, issues, since, now))
    .then_some(since)
}

/// How long [`run_over`] sleeps between looks at a run that goes on, each of
/// which reads the store.
const RUN_POLL: Duration = Duration::from_millis(250);

/// Returns once `run` of `project` no longer holds it.
async fn run_over(shared: &Shared, project: ProjectId, run: AutomationRunId) {
    while store::active(&shared.state.store(), project)
        .is_ok_and(|active| active.is_some_and(|(_, running)| running == run))
    {
        tokio::time::sleep(RUN_POLL).await;
    }
}

/// `names` in the order a tick decides them: the one whose newest run is the
/// oldest first, ones that never ran before any, ties by name. By name alone,
/// two automations of one interval would leave the second skipped for good.
fn in_turn(
    shared: &Shared,
    project: ProjectId,
    mut names: Vec<AutomationName>,
) -> Vec<AutomationName> {
    let latest = store::latest(&shared.state.store(), project).unwrap_or_else(|error| {
        tracing::warn!(%project, %error, "couldn't read the newest runs; deciding by name");
        BTreeMap::default()
    });
    let ran = |name: &AutomationName| latest.get(name).map(|run| run.queued_at);
    names.sort_by(|first, second| {
        ran(first)
            .cmp(&ran(second))
            .then_with(|| first.as_str().cmp(second.as_str()))
    });
    names
}

/// Moves `automation`'s last-fired time to the time now without a run, under
/// the Project's gate and only if it is still on and still has that to
/// consume: a Run now, a turn-off or a turn-on since the tick read the store
/// leaves it alone. The decision is made again against the clock as it reads
/// under the gate, not the tick's: a last-fired time newer than the tick's
/// clock may only be an enable that landed while the tick waited. The Fleet's
/// lock is held through the write, so a Machine that starts nothing any more
/// uses nothing up.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation whose tick is consumed.
async fn consume(shared: &Shared, project: ProjectId, automation: AutomationName) {
    let gate = shared.automations.gate(project);
    let _held = gate.lock().await;
    let Ok(_turn) = runner::turn(shared, Some(project)).await else {
        return;
    };
    let now = shared.automations.now();
    let Some(facts) = facts(shared, project) else {
        return;
    };
    let Some(approved) = facts.enabled.get(&automation) else {
        return;
    };
    let Some(declared) = shared
        .automations
        .cached(shared, project)
        .declared
        .and_then(|declared| declared.get(&automation).cloned())
    else {
        return;
    };
    let since = approved.since(facts.fired.get(&automation).copied());
    if !matches!(
        decide(declared.every, since, now, facts.busy),
        Decision::ClockBack | Decision::Skipped
    ) {
        return;
    }
    if let Err(error) = store::set_last_fired(&mut shared.state.store(), project, automation, now) {
        tracing::warn!(%project, %error, "couldn't move an automation's last-fired time");
        return;
    }
    view::push(shared, project);
}

/// Starts the run and logs why it didn't happen.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation to run.
/// * `mode` - what starts it.
/// * `now` - the time, in milliseconds since the Unix epoch.
///
/// # Returns
///
/// The run, when one was recorded.
async fn fire(
    shared: &Arc<Shared>,
    project: ProjectId,
    automation: AutomationName,
    mode: Mode,
    now: i64,
) -> Option<AutomationRunId> {
    match run::start(shared, project, automation, mode, now).await {
        Ok(started) => {
            tracing::info!(%project, %automation, run = %started.id, "an automation run was queued");
            return Some(started.id);
        }
        Err(Refused::Changed) => {
            tracing::info!(%project, %automation, "what it does or takes issues from isn't what was approved: nothing starts");
            view::push(shared, project);
        }
        Err(refused) => {
            tracing::info!(%project, %automation, ?refused, "no automation run was started");
        }
    }
    None
}

/// Whether the Project needs a recovery fetch: an automation that is on, its
/// approval not invalidated, isn't in the cached declarations, or there are
/// none.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `facts` - what the store says of the Project.
///
/// # Returns
///
/// `true` when a fetch could bring a declaration back.
fn needs_recovery(shared: &Shared, project: ProjectId, facts: &Facts) -> bool {
    let declared = shared.automations.cached(shared, project).declared;
    facts.enabled.iter().any(|(name, approved)| {
        !approved.invalidated
            && declared
                .as_ref()
                .is_none_or(|declared| !declared.contains_key(name))
    })
}

/// Tries to fetch the checkout of a Project that [`needs_recovery`], under the
/// Project's gate and no more often than [`RECOVERY_RETRY`] after the last
/// attempt, by the daemon's monotonic clock. Everything the tick read is read
/// again under the gate: since then another Machine may have been selected, the
/// Project removed, its automations turned off, a run started or new settings
/// verified. A failed attempt writes nothing to the store, no run and no state
/// row; the fetch keeps its error in memory, which the list shows.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
async fn recover(shared: &Arc<Shared>, project: ProjectId) {
    let gate = shared.automations.gate(project);
    let _held = gate.lock().await;
    if runner::allowed_project(shared, project).is_err() {
        return;
    }
    if !shared.state.records().projects.contains_key(&project) {
        return;
    }
    let Some(facts) = facts(shared, project) else {
        return;
    };
    if facts.busy
        || !needs_recovery(shared, project, &facts)
        || !shared.automations.recovery_due(project, RECOVERY_RETRY)
    {
        return;
    }
    shared.automations.recovery_tried(project);
    if let Err(error) = fetch::refresh(shared, project).await {
        tracing::info!(%project, %error, "couldn't fetch the automation checkout");
    }
}
