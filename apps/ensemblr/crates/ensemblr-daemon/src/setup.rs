//! The setup checks (phase 15 §1.4, §2.3, Builder B): one task per check,
//! run at the daemon's start in the background, on a recheck, and never on
//! a timer (ADR 0108). Harness checks map phase 6's cached readiness and
//! probe again on a recheck; command checks run through `spawn::command`
//! with a 10 s timeout and keep their output, trimmed, for the bundle only.
//! Subscribers get each check's moves, coalesced at 50 ms. `report` in
//! `ensemblr_core::setup` gives the roles and the verdict.
//!
//! The shell check waits for phase 9's capture, and the keyring and Linear
//! checks for phase 14's services: until those land they stay `Pending`,
//! with no fix. `gh auth status` runs only once `gh --version` passed.

mod accounts;
mod checks;
mod fix_jobs;
mod fix_runs;
mod fixes;
mod gh_archive;
mod git_identity;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{self as rules, Check, CheckId, CheckState, Program, Role, SetupReport};
use ensemblr_protocol::settings::{SettingsResponse, SettingsUpdate};
use ensemblr_protocol::{Failure, RequestId, Response, Update};
use tokio::runtime::Handle;

use crate::config::Config;
use crate::outbox::{ConnectionId, Delivery, Subscriber};
use crate::shared::Shared;

pub(crate) use checks::Outcome;

/// How long a check's moves wait to go out together.
const COALESCE: Duration = Duration::from_millis(50);

/// The checks' state: each check as it is now, their kept output, the
/// subscribers.
#[derive(Debug)]
pub(crate) struct Service {
    inner: Mutex<Inner>,
}

#[derive(Debug)]
struct Inner {
    /// Every check, in the order the app shows them.
    checks: Vec<Check>,
    /// Each check's last run, so an older run's answer is dropped.
    runs: BTreeMap<CheckId, u64>,
    /// What each check's command printed, trimmed: the bundle's only.
    output: BTreeMap<CheckId, String>,
    /// The subscriptions, each with whether it has heard the latest.
    followers: Vec<Follower>,
    /// A flush is on its way.
    planned: bool,
    /// The Installs and Sign-ins, one slot for each program.
    fixes: BTreeMap<Program, fix_runs::Slot>,
    /// The start the last slot was made for.
    token: u64,
}

#[derive(Debug)]
struct Follower {
    subscriber: Subscriber,
    dirty: bool,
}

impl Service {
    /// The service for a daemon run with `config`; it runs nothing yet.
    pub(crate) fn new(config: &Config) -> Self {
        let checks = order(config)
            .into_iter()
            .map(|id| Check {
                id,
                state: CheckState::Pending,
                role: Role::Needed,
                fixes: Vec::new(),
                facts: Vec::new(),
                checked_at_ms: None,
            })
            .collect();
        Self {
            inner: Mutex::new(Inner {
                checks,
                runs: BTreeMap::new(),
                output: BTreeMap::new(),
                followers: Vec::new(),
                planned: false,
                fixes: BTreeMap::new(),
                token: 0,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The checks this daemon has, in the order the app shows them: the
/// keyring on Linux only, the fake Harness only when it runs.
fn order(config: &Config) -> Vec<CheckId> {
    let mut ids = vec![
        CheckId::Config,
        CheckId::Store,
        CheckId::Root,
        CheckId::Shell,
    ];
    if cfg!(target_os = "linux") {
        ids.push(CheckId::Keyring);
    }
    ids.extend([CheckId::Git, CheckId::GhInstalled, CheckId::GhSignedIn]);
    ids.extend([HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi].map(CheckId::Harness));
    if config.fake.is_some() {
        ids.push(CheckId::Harness(HarnessId::Fake));
    }
    ids.push(CheckId::Linear);
    ids
}

/// Starts every check in the background, once the daemon's state is open.
pub(crate) fn start(shared: &Arc<Shared>) {
    run(shared, None, false);
}

/// Opens a setup subscription → `SetupSubscribed`, then `setup_changed`
/// updates.
///
/// # Errors
///
/// None: every daemon has its checks.
#[expect(
    clippy::unnecessary_wraps,
    reason = "settings_ops' subscription lane takes every owner's answer as a Result"
)]
pub(crate) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Result<Response, Failure> {
    let mut inner = shared.settings.setup.lock();
    inner.followers.push(Follower {
        subscriber,
        dirty: false,
    });
    let report = report_of(&inner);
    Ok(Response::Settings(SettingsResponse::SetupSubscribed {
        report,
    }))
}

/// Ends `subscription` on `connection`, if it is a setup subscription.
/// Whether it was.
pub(crate) fn unsubscribe(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let mut inner = shared.settings.setup.lock();
    // A subscription's id is its connection's own: one follower at most.
    let at = inner
        .followers
        .iter()
        .position(|follower| follower.subscriber.is(connection, subscription));
    at.map(|at| inner.followers.remove(at)).is_some()
}

/// Ends every setup subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Arc<Shared>, connection: ConnectionId) {
    shared
        .settings
        .setup
        .lock()
        .followers
        .retain(|follower| follower.subscriber.connection() != connection);
}

/// Runs the checks again, all or `only` these → `Done`; the results go
/// out on the subscriptions. The Harnesses are probed again.
///
/// # Errors
///
/// None: a check that can't run says so in its state.
#[expect(
    clippy::unnecessary_wraps,
    clippy::needless_pass_by_value,
    reason = "settings_ops hands every request over whole and takes a Result"
)]
pub(crate) fn recheck(
    shared: &Arc<Shared>,
    only: Option<Vec<CheckId>>,
) -> Result<Response, Failure> {
    // "Check again" also means "read config.json again", in case a fix the
    // watcher missed has landed.
    if only.is_none() {
        crate::user_config::reload(shared);
    }
    run(shared, only.as_deref(), true);
    Ok(Response::Done)
}

/// The report as it is now: the checks with their roles and the verdict,
/// and the Installs and Sign-ins under way.
fn report_of(inner: &Inner) -> SetupReport {
    SetupReport {
        runs: fix_runs::runs(inner),
        ..rules::report(inner.checks.clone())
    }
}

/// Starts an Install or a Sign-in → `Done`, then its run in the report.
///
/// # Errors
///
/// `invalid_request` for one the daemon doesn't run or a second for a
/// program.
pub(crate) fn start_fix(
    shared: &Arc<Shared>,
    program: Program,
    kind: rules::FixKind,
    way: rules::Way,
) -> Result<Response, Failure> {
    fix_runs::start(shared, program, kind, way)
}

/// Stops a program's run, or clears its failure → `Done`.
///
/// # Errors
///
/// None.
pub(crate) fn stop_fix(shared: &Arc<Shared>, program: Program) -> Result<Response, Failure> {
    fix_runs::stop(shared, program)
}

/// Every check as it is now, with the roles, and what each one's command
/// printed: the diagnostics bundle's.
pub(crate) fn snapshot(shared: &Shared) -> (SetupReport, BTreeMap<CheckId, String>) {
    let inner = shared.settings.setup.lock();
    (report_of(&inner), inner.output.clone())
}

/// One task for each group of checks `only` names, or for every group;
/// `probe` asks the Harnesses again rather than waiting for the start's
/// probe.
fn run(shared: &Arc<Shared>, only: Option<&[CheckId]>, probe: bool) {
    let Ok(runtime) = Handle::try_current() else {
        return;
    };
    let wanted = |id: &CheckId| only.is_none_or(|only| only.contains(id));
    for group in checks::Group::ALL {
        let ids: Vec<CheckId> = shared
            .settings
            .setup
            .lock()
            .checks
            .iter()
            .map(|check| check.id)
            .filter(|id| group.holds(*id))
            .collect();
        if !ids.iter().any(wanted) {
            continue;
        }
        let runs = begin(shared, &ids);
        let weak = Arc::downgrade(shared);
        runtime.spawn(async move {
            let Some(shared) = weak.upgrade() else {
                return;
            };
            for (id, outcome) in group.run(&shared, &ids, probe).await {
                finish(&shared, id, runs.get(&id).copied(), outcome);
            }
        });
    }
}

/// Marks `ids` running, as a new run each: the run numbers.
fn begin(shared: &Arc<Shared>, ids: &[CheckId]) -> BTreeMap<CheckId, u64> {
    let mut inner = shared.settings.setup.lock();
    let mut runs = BTreeMap::new();
    for id in ids {
        let run = inner.runs.get(id).map_or(1, |run| run + 1);
        inner.runs.insert(*id, run);
        runs.insert(*id, run);
        if let Some(check) = inner.checks.iter_mut().find(|check| check.id == *id) {
            check.state = CheckState::Running;
        }
    }
    changed(shared, &mut inner);
    runs
}

/// What run `run` of check `id` found, unless a newer run started since.
fn finish(shared: &Arc<Shared>, id: CheckId, run: Option<u64>, outcome: Outcome) {
    let mut inner = shared.settings.setup.lock();
    if inner.runs.get(&id).copied() != run {
        return;
    }
    let Outcome {
        state,
        fixes,
        facts,
        output,
    } = outcome;
    let finished = !matches!(state, CheckState::Pending | CheckState::Running);
    if let Some(check) = inner.checks.iter_mut().find(|check| check.id == id) {
        *check = Check {
            id,
            state,
            role: check.role,
            fixes,
            facts,
            checked_at_ms: if finished { Some(now_ms()) } else { None },
        };
    }
    match output {
        Some(output) => inner.output.insert(id, output),
        None => inner.output.remove(&id),
    };
    changed(shared, &mut inner);
}

/// Every subscriber has something new to hear.
fn changed(shared: &Arc<Shared>, inner: &mut Inner) {
    for follower in &mut inner.followers {
        follower.dirty = true;
    }
    plan(Arc::downgrade(shared), inner);
}

/// Plans one flush [`COALESCE`] from now, unless one is planned or nobody
/// waits for one.
fn plan(shared: Weak<Shared>, inner: &mut Inner) {
    if inner.planned || !inner.followers.iter().any(|follower| follower.dirty) {
        return;
    }
    let Ok(runtime) = Handle::try_current() else {
        return;
    };
    inner.planned = true;
    runtime.spawn(async move {
        tokio::time::sleep(COALESCE).await;
        if let Some(shared) = shared.upgrade() {
            flush(&shared);
        }
    });
}

/// Sends every subscriber that hasn't heard it the report as it is now; a
/// full queue tries again at the next flush, and a gone one is forgotten.
fn flush(shared: &Arc<Shared>) {
    let mut inner = shared.settings.setup.lock();
    inner.planned = false;
    let report = report_of(&inner);
    inner.followers.retain_mut(|follower| {
        if !follower.dirty {
            return true;
        }
        let update = Update::Settings(SettingsUpdate::SetupChanged {
            report: report.clone(),
        });
        match follower.subscriber.send(update) {
            Delivery::Sent => {
                follower.dirty = false;
                true
            }
            Delivery::Full => true,
            Delivery::Closed => false,
        }
    });
    plan(Arc::downgrade(shared), &mut inner);
}

/// Now, in ms since the epoch.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}
