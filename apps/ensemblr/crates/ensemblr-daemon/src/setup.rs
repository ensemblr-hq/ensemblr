//! The setup checks (phase 15 §1.4, §2.3, Builder B): one task per check,
//! run at the daemon's start in the background, on a recheck, and never on
//! a timer (ADR 0108). The ones that need the keyring also run again when
//! it answers after they failed. Harness checks map phase 6's cached readiness and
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
pub(crate) mod git_identity;

pub(crate) use fix_runs::{start as start_fix, stop as stop_fix};

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use ensemblr_core::HarnessId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::IssueLink;
use ensemblr_core::setup::{
    self as rules, Check, CheckId, CheckProblem, CheckState, Program, Role, SetupReport,
};
use ensemblr_protocol::settings::{SettingsResponse, SettingsUpdate};
use ensemblr_protocol::{Failure, RequestId, Response, Update};
use tokio::runtime::Handle;

use crate::config::Config;
use crate::outbox::{ConnectionId, Follower, Subscriber};
use crate::shared::Shared;
use crate::user_config::now_ms;

pub(crate) use checks::Outcome;

/// How long a check's moves wait to go out together.
const COALESCE: Duration = Duration::from_millis(50);

/// The checks that fail while no keyring answers: its own, and `gh`'s
/// sign-in, whose token `gh` keeps there.
const NEED_KEYRING: [CheckId; 2] = [CheckId::Keyring, CheckId::GhSignedIn];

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
    /// GitLab hosts covered by the latest scheduled check.
    gitlab_hosts: Vec<String>,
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
                relevant: true,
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
                gitlab_hosts: Vec::new(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The checks this daemon has, in the order the app shows them: the
/// keyring on Linux only, the fake Harness only when it runs.
/// Uses `config` to include the optional fake Harness and returns the check ids.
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
    ids.extend([
        CheckId::Git,
        CheckId::GhInstalled,
        CheckId::GhSignedIn,
        CheckId::GlabInstalled,
        CheckId::GlabSignedIn,
    ]);
    ids.extend(
        [
            HarnessId::ClaudeCode,
            HarnessId::Codex,
            HarnessId::Pi,
            HarnessId::Muse,
        ]
        .map(CheckId::Harness),
    );
    if config.fake.is_some() {
        ids.push(CheckId::Harness(HarnessId::Fake));
    }
    ids.extend([CheckId::Linear, CheckId::Kaneo]);
    ids
}

/// Starts every check in the background, once the daemon's state is open,
/// and follows `shared`'s keyring.
pub(crate) fn start(shared: &Arc<Shared>) {
    follow_keyring(shared);
    run(shared, None, false);
}

/// Runs the [`NEED_KEYRING`] checks of `shared` that haven't passed again
/// each time its keyring starts to answer, while the daemon lives. One
/// still running counts too, since it may have asked too early.
fn follow_keyring(shared: &Arc<Shared>) {
    let Ok(runtime) = Handle::try_current() else {
        return;
    };
    let mut changes = shared.integrations.keyring.changes();
    let weak = Arc::downgrade(shared);
    let task = runtime.spawn(async move {
        while changes.changed().await.is_ok() {
            let Some(shared) = weak.upgrade() else {
                return;
            };
            if shared.integrations.keyring.answers() {
                run(&shared, Some(&unpassed(&shared, &NEED_KEYRING)), false);
            }
        }
    });
    shared.state.keep_task(task.abort_handle());
}

/// Those of `ids` whose check in `shared` hasn't passed.
fn unpassed(shared: &Shared, ids: &[CheckId]) -> Vec<CheckId> {
    let inner = shared.settings.setup.lock();
    let checks = inner.checks.iter();
    checks
        .filter(|check| ids.contains(&check.id) && !check.state.passes())
        .map(|check| check.id)
        .collect()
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
    let forges = project_forges(shared);
    let mut inner = shared.settings.setup.lock();
    inner.followers.push(Follower {
        subscriber,
        dirty: false,
    });
    let report = report_of(&inner, &forges);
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
/// out on the subscriptions. The Harnesses are probed again when selected.
/// Full rechecks and lists containing Config reload config.json, including edits
/// outside the watched directory reached through a symlink.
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
    if only
        .as_ref()
        .is_none_or(|ids| ids.contains(&CheckId::Config))
    {
        crate::user_config::reload(shared);
    }
    run(shared, only.as_deref(), true);
    Ok(Response::Done)
}

/// Publishes relevance for `shared`'s current Projects immediately and schedules
/// GitLab checks only when their required hosts changed.
pub(crate) fn projects_changed(shared: &Arc<Shared>) {
    let hosts = required_gitlab_hosts(shared);
    let recheck = {
        let mut inner = shared.settings.setup.lock();
        let recheck = inner.gitlab_hosts != hosts;
        changed(shared, &mut inner);
        recheck
    };
    if recheck {
        run(shared, Some(&[CheckId::GlabSignedIn]), false);
    }
}

/// Works the Kaneo check of `shared` out again for `claims`, the Kaneo projects
/// its Projects' Issue links name, and tells the subscribers when it comes out
/// differently.
///
/// # Remarks
///
/// Each recomputed Backlog ends here: what the check looks for, the Projects'
/// Issue links, and what reaches it, the accounts and their caches, are what
/// the Backlog's Kaneo issues come from too (ADR 0278). It reads caches only,
/// so the check never shows as running for it.
pub(crate) fn follow_kaneo(shared: &Arc<Shared>, claims: Vec<IssueLink>) {
    let run = next_run(&mut shared.settings.setup.lock(), CheckId::Kaneo);
    let outcome = checks::kaneo(shared, claims);
    let stands = {
        let inner = shared.settings.setup.lock();
        let mut checks = inner.checks.iter();
        checks.any(|check| check.id == CheckId::Kaneo && check.state == outcome.state)
    };
    if !stands {
        finish(shared, CheckId::Kaneo, Some(run), outcome);
    }
}

/// Returns the sorted unique GitLab authorities required by `shared`'s Projects.
fn required_gitlab_hosts(shared: &Shared) -> Vec<String> {
    let projects: Vec<_> = shared.state.records().projects.keys().copied().collect();
    let mut hosts: Vec<_> = projects
        .into_iter()
        .filter_map(|project| crate::forge::resolve(shared, project))
        .filter(|repo| repo.forge == Forge::Gitlab)
        .map(|repo| repo.host)
        .collect();
    hosts.sort();
    hosts.dedup();
    hosts
}

/// The forges the daemon's Projects resolve to, each once: what decides
/// which forge's checks matter (U1).
fn project_forges(shared: &Shared) -> Vec<Forge> {
    let projects: Vec<_> = shared.state.records().projects.keys().copied().collect();
    let mut forges: Vec<Forge> = projects
        .into_iter()
        .filter_map(|project| crate::forge::resolve(shared, project))
        .map(|repo| repo.forge)
        .collect();
    forges.sort_by_key(|forge| forge.name());
    forges.dedup();
    forges
}

/// The report as it is now: the checks with their roles, their relevance
/// for `forges` and the verdict, and the Installs and Sign-ins under way.
fn report_of(inner: &Inner, forges: &[Forge]) -> SetupReport {
    SetupReport {
        runs: fix_runs::runs(inner),
        ..rules::report(inner.checks.clone(), forges)
    }
}

/// Every check as it is now, with the roles, and what each one's command
/// printed: the diagnostics bundle's.
pub(crate) fn snapshot(shared: &Shared) -> (SetupReport, BTreeMap<CheckId, String>) {
    let forges = project_forges(shared);
    let inner = shared.settings.setup.lock();
    (report_of(&inner, &forges), inner.output.clone())
}

/// One task for each group of checks `only` names, or for every group;
/// `probe` asks the Harnesses again rather than waiting for the start's
/// probe. Both forge groups await one completed environment refresh per run
/// before probing; the first group starts it and the other waits.
fn run(shared: &Arc<Shared>, only: Option<&[CheckId]>, probe: bool) {
    let Ok(runtime) = Handle::try_current() else {
        return;
    };
    let wanted = |id: &CheckId| only.is_none_or(|only| only.contains(id));
    if wanted(&CheckId::Shell) {
        check_shell(shared, &runtime);
    }
    let refreshed = Arc::new(tokio::sync::OnceCell::new());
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
        let refreshed = Arc::clone(&refreshed);
        let task = runtime.spawn(async move {
            let Some(shared) = weak.upgrade() else {
                return;
            };
            if probe && matches!(group, checks::Group::Gh | checks::Group::Glab) {
                refreshed
                    .get_or_init(|| crate::forge::refresh_environment(&shared))
                    .await;
            }
            for (id, outcome) in group.run(&shared, &ids, probe).await {
                finish(&shared, id, runs.get(&id).copied(), outcome);
            }
        });
        shared.state.keep_task(task.abort_handle());
    }
}

/// Checks on `runtime` whether the login shell's `PATH` reaches what
/// `shared` starts: a warning when the shell wouldn't say, as agents then get
/// the daemon's.
fn check_shell(shared: &Arc<Shared>, runtime: &Handle) {
    let run = begin(shared, &[CheckId::Shell])
        .get(&CheckId::Shell)
        .copied();
    let weak = Arc::downgrade(shared);
    let task = runtime.spawn(async move {
        let Some(shared) = weak.upgrade() else {
            return;
        };
        let outcome = if crate::terminals::login_shell_readable(&shared).await {
            Outcome::passed(Vec::new())
        } else {
            Outcome {
                state: CheckState::Warning(CheckProblem::ShellFallback),
                ..Outcome::pending()
            }
        };
        finish(&shared, CheckId::Shell, run, outcome);
    });
    shared.state.keep_task(task.abort_handle());
}

/// Starts new runs of `ids` for `shared`, returning their run numbers.
/// Successful evidence for both forges stays visible until its replacement arrives,
/// preserving forge readiness and account discovery during a recheck.
fn begin(shared: &Arc<Shared>, ids: &[CheckId]) -> BTreeMap<CheckId, u64> {
    let hosts = ids
        .contains(&CheckId::GlabSignedIn)
        .then(|| required_gitlab_hosts(shared));
    let mut inner = shared.settings.setup.lock();
    if let Some(hosts) = hosts {
        inner.gitlab_hosts = hosts;
    }
    let mut runs = BTreeMap::new();
    for id in ids {
        runs.insert(*id, next_run(&mut inner, *id));
        if let Some(check) = inner.checks.iter_mut().find(|check| check.id == *id)
            && (id.forge().is_none() || !check.state.passes())
        {
            check.state = CheckState::Running;
        }
    }
    changed(shared, &mut inner);
    runs
}

/// Counts one more run of check `id` in `inner`. Returns its number, which makes
/// every older run's answer out of date.
fn next_run(inner: &mut Inner, id: CheckId) -> u64 {
    let run = inner.runs.entry(id).or_default();
    *run += 1;
    *run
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
            relevant: check.relevant,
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
    let waiting = inner.followers.iter().any(|follower| follower.dirty);
    crate::outbox::plan_once(shared, COALESCE, (&mut inner.planned, waiting), flush);
}

/// Sends every subscriber of `shared`'s setup that hasn't heard it the report
/// as it is now; a full queue tries again at the next flush, and a gone one is forgotten.
fn flush(shared: &Arc<Shared>) {
    let forges = project_forges(shared);
    let mut inner = shared.settings.setup.lock();
    inner.planned = false;
    let report = report_of(&inner, &forges);
    inner.followers.retain_mut(|follower| {
        follower.retell(|| {
            Update::Settings(SettingsUpdate::SetupChanged {
                report: report.clone(),
            })
        })
    });
    plan(Arc::downgrade(shared), &mut inner);
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    use ensemblr_core::paths::Places;
    use ensemblr_core::setup::{CheckId, CheckProblem, CheckState};
    use ensemblr_secrets::{Store, StoreError};

    use super::snapshot;
    use crate::config::Config;
    use crate::shared::Shared;

    /// A `gh` in `directory` that is signed in once `keyring` is there
    /// beside it, as the real one reads its token from the keyring: its
    /// path.
    fn gh(directory: &Path) -> PathBuf {
        let path = directory.join("gh");
        let script = r#"#!/bin/sh
case "$1" in
  --version) echo 'gh version 2.62.0 (2024-11-06)' ;;
  *) [ -f "$(dirname "$0")/keyring" ] ;;
esac
"#;
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// Waits until `shared`'s check `id` is in `state`.
    async fn check_reads(shared: &Arc<Shared>, id: CheckId, state: CheckState) {
        let reads = || {
            let (report, _) = snapshot(shared);
            let check = report.checks.iter().find(|c| c.id == id);
            check.is_some_and(|check| check.state == state)
        };
        tokio::time::timeout(Duration::from_secs(20), async {
            while !reads() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{id:?} never read {state:?}"));
    }

    /// The login shell's row is checked like the others.
    #[tokio::test]
    async fn the_login_shell_check_does_not_stay_pending() {
        let top = tempfile::tempdir().unwrap();
        let shared = Shared::open(Config {
            harnesses: false,
            ..Config::new(Places::under(&top.path().join("dirs"))).without_file_watching()
        })
        .unwrap();
        check_reads(&shared, CheckId::Shell, CheckState::Passed).await;
        shared.close();
    }

    /// Checks both forge pairs retain passing evidence when their next runs begin.
    #[tokio::test]
    async fn ready_forges_stay_ready_during_rechecks() {
        let top = tempfile::tempdir().unwrap();
        let shared = Shared::open(Config {
            gh: top.path().join("missing-gh"),
            glab: top.path().join("missing-glab"),
            harnesses: false,
            ..Config::new(Places::under(&top.path().join("dirs"))).without_file_watching()
        })
        .unwrap();
        check_reads(
            &shared,
            CheckId::GhSignedIn,
            CheckState::Failed(CheckProblem::GhMissing),
        )
        .await;
        let ids = [
            CheckId::GhInstalled,
            CheckId::GhSignedIn,
            CheckId::GlabInstalled,
            CheckId::GlabSignedIn,
        ];
        {
            let mut inner = shared.settings.setup.lock();
            for check in inner
                .checks
                .iter_mut()
                .filter(|check| ids.contains(&check.id))
            {
                check.state = CheckState::Passed;
            }
        }
        super::begin(&shared, &ids);
        let (report, _) = snapshot(&shared);
        assert!(report.forge_ready);
        assert!(
            report
                .checks
                .iter()
                .filter(|check| ids.contains(&check.id))
                .all(|check| check.state == CheckState::Passed)
        );
        shared.close();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_keyring_that_answers_late_checks_the_sign_in_it_failed_again() {
        let top = tempfile::tempdir().unwrap();
        let shared = Shared::open(Config {
            gh: gh(top.path()),
            harnesses: false,
            ..Config::new(Places::under(&top.path().join("dirs"))).without_file_watching()
        })
        .unwrap();
        let keyring = &shared.integrations.keyring;
        keyring.fail_for_tests(StoreError::NoKeyring);
        let signed_out = CheckState::Failed(CheckProblem::GhSignedOut);
        check_reads(&shared, CheckId::GhSignedIn, signed_out).await;

        fs::write(top.path().join("keyring"), "").unwrap();
        keyring.replace_for_tests(Store::memory());

        check_reads(&shared, CheckId::GhSignedIn, CheckState::Passed).await;
        shared.close();
    }
}
