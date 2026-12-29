//! Issue pickup inside the daemon (ADR 0275): what a stopped daemon's starts
//! are settled as, what lands in the middle of a start, and what the user
//! approved. The clone's `origin` reads as a GitHub repository answered by the
//! fake `gh`, and Sessions run on the fake Harness.

use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::control::Lineage;
use ensemblr_core::integrations::IssueSource;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{AutomationRunId, ProjectId, SessionId, Source, WorkspaceId};
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_protocol::{
    AutomationRequest, AutomationResponse, AutomationRunView, LeftOutReason, PickedUp,
    PickedUpState, PickupIssue, PickupReport, RunOutcome, SessionState, StartProblem,
};

use super::fixture::{Fixture, git, name};
use crate::automation::{engine, limit, pickup, store};
use crate::config::Config;
use crate::sessions::{self, Opened};
use crate::store::StoreError;
use crate::workspaces::pause::{Pause, PauseAt};

/// A pickup block, `build`, of the label `Ready`.
pub(super) const PICKUP: &str =
    "[automations.build]\nevery = \"1m\"\nissues = \"Ready\"\nprompt = \"/build\"\n";

/// The only script: a Session that answers and is idle.
pub(super) const DONE: &str = r#"{"step":"text","literal":"Done."}"#;

/// The title no log and no record may hold.
const TITLE: &str = "Rotate the leaked token";

/// How long a test waits before it takes something for hung.
const PATIENCE: Duration = Duration::from_secs(120);

/// The fake `gh` the integration tests run.
const FAKE_GH: &str = include_str!("../../../tests/it/support/fake-gh");

/// Writes the fake `gh` into `top` and the folder it keeps its state in.
pub(super) fn write_gh(top: &Path) {
    std::fs::create_dir_all(top.join("bin")).unwrap();
    std::fs::create_dir_all(top.join("gh")).unwrap();
    let program = top.join("bin/gh");
    std::fs::write(&program, FAKE_GH).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(top.join("gh/login"), "octocat\n").unwrap();
}

/// A fake Harness whose Sessions answer and end their turn.
fn fake() -> FakeConfig {
    playing(DONE)
}

/// A fake Harness whose Sessions all play `script`.
pub(super) fn playing(script: &str) -> FakeConfig {
    let script = Script::parse(Path::new("work.jsonl"), script).unwrap();
    FakeConfig {
        rate: 50.0,
        ..FakeConfig::new(BTreeMap::from([("work".to_owned(), script)]))
    }
}

/// Makes the clone `tag` names read as `github.com/o/r`, still fetching from
/// its own fake remote.
pub(super) fn on_github(fixture: &Fixture, tag: &str) {
    origin_at(fixture, tag, "https://github.com/o/r.git");
}

/// Makes the clone `tag` names have `url` as its `origin`, still fetching from
/// its own fake remote.
pub(super) fn origin_at(fixture: &Fixture, tag: &str, url: &str) {
    let clone = fixture.temp.path().join(format!("repo{tag}"));
    let remote = fixture.temp.path().join(format!("remote{tag}.git"));
    let key = format!("url.{}.insteadOf", remote.display());
    git(&clone, &["config", &key, url]);
    git(&clone, &["remote", "set-url", "origin", url]);
}

/// A Project on GitHub whose Base branch holds `settings`, on a daemon that
/// can start Sessions.
pub(super) async fn picking(settings: &str) -> Fixture {
    picking_with(settings, |config| config).await
}

/// [`picking`] on a daemon configured as `adjust` leaves it.
pub(super) async fn picking_with(settings: &str, adjust: impl FnOnce(Config) -> Config) -> Fixture {
    let fixture = Fixture::configured(settings, false, |top, config| {
        write_gh(top);
        adjust(Config {
            gh: top.join("bin/gh"),
            fake: Some(fake()),
            ..config
        })
    })
    .await;
    on_github(&fixture, "");
    fixture
}

/// Makes the fake `gh` answer what it was never told, `repo view` included,
/// with `body`, a shell script.
pub(super) fn gh_answers(fixture: &Fixture, body: &str) {
    let path = fixture.temp.path().join("gh/more");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// What `gh` says of a checkout none of whose remotes it knows.
pub(super) const NO_GITHUB_HOST: &str = "echo 'none of the git remotes configured for this \
     repository point to a known GitHub host. To tell gh about a new GitHub host, please use \
     `gh auth login`' >&2; exit 1";

/// Lists `issues`, each a number and a title, as `o/r`'s ready issues.
pub(super) fn ready(fixture: &Fixture, issues: &[(u64, &str)]) {
    let rows: Vec<_> = issues
        .iter()
        .map(|(number, title)| {
            serde_json::json!({
                "number": number,
                "title": title,
                "url": format!("https://github.com/o/r/issues/{number}"),
                "labels": [{"name": "ready"}],
                "updatedAt": format!("2026-10-20T10:00:{number:02}Z"),
                "author": {"login": "octocat"},
            })
        })
        .collect();
    std::fs::write(
        fixture.temp.path().join("gh/issues-o-r.json"),
        serde_json::Value::Array(rows).to_string(),
    )
    .unwrap();
    for (number, _) in issues {
        labelled(fixture, *number, &["ready"]);
    }
}

/// Has `gh` say of issue `number` of `o/r`, asked for alone, that it is open with
/// `labels`.
pub(super) fn labelled(fixture: &Fixture, number: u64, labels: &[&str]) {
    let labels: Vec<_> = labels
        .iter()
        .map(|name| serde_json::json!({ "name": name }))
        .collect();
    let issue = serde_json::json!({
        "number": number,
        "title": "One",
        "url": format!("https://github.com/o/r/issues/{number}"),
        "body": "",
        "state": "OPEN",
        "assignees": [],
        "labels": labels,
    });
    let file = format!("gh/issue-o-r-{number}.json");
    std::fs::write(fixture.temp.path().join(file), issue.to_string()).unwrap();
}

/// Turns `build` on and runs it now, to its end.
pub(super) async fn run(fixture: &Fixture) -> (AutomationRunView, PickupReport) {
    fixture.enable_declared("build").await;
    fixture.run_now("build").await.unwrap();
    ended(fixture).await
}

/// The newest run of `build` once it is over, with its report.
pub(super) async fn ended(fixture: &Fixture) -> (AutomationRunView, PickupReport) {
    fixture.wait_ended("build").await;
    let run = fixture.view("build").await.latest.unwrap();
    let report = run.pickup.clone().unwrap();
    (run, report)
}

/// The live Workspaces made from an issue.
pub(super) fn from_issues(fixture: &Fixture) -> Vec<WorkspaceId> {
    fixture
        .shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| matches!(entry.workspace.source, Source::Issue { .. }))
        .map(|entry| entry.workspace.id)
        .collect()
}

/// Holds the next Workspace creation once git has made its worktree.
fn pause(fixture: &Fixture) -> Pause {
    pause_at(fixture, PauseAt::AfterMake)
}

/// Holds the next start that comes to `at`.
pub(super) fn pause_at(fixture: &Fixture, at: PauseAt) -> Pause {
    let pause = Pause {
        at,
        ..Pause::default()
    };
    *fixture.shared.creation_pause.lock().unwrap() = Some(pause.clone());
    pause
}

/// What was logged while the guard lives.
#[derive(Clone, Default)]
pub(super) struct Log(Arc<Mutex<Vec<u8>>>);

impl Log {
    /// Everything logged so far.
    pub(super) fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

/// Keeps what this thread logs, down to debug, until the guard is dropped.
pub(super) fn logging() -> (Log, tracing::subscriber::DefaultGuard) {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    (log, tracing::subscriber::set_default(subscriber))
}

impl Write for Log {
    /// Keeps `bytes`.
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    /// Nothing is buffered.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn a_ready_issue_starts_once_and_its_title_reaches_no_log_or_record() {
    let (log, _logging) = logging();
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(7, TITLE)]);

    let (first, report) = run(&fixture).await;

    assert_eq!(first.outcome, RunOutcome::Succeeded, "{:?}", first.reason);
    assert_eq!(report.marker, "Ready");
    let [started] = report.started.as_slice() else {
        panic!("one start: {report:?}");
    };
    assert_eq!(started.state, PickedUpState::Started);
    assert_eq!(started.issue.identifier, "#7");
    assert_eq!(from_issues(&fixture), [started.workspace]);
    let (lineage, modes) = {
        let records = fixture.shared.state.records();
        let (_, record) = records.session(started.session).unwrap();
        (record.lineage, record.modes)
    };
    assert!(lineage.automation.is_some_and(|by| by.pickup));
    assert!(modes.afk && !modes.plan);
    assert!(!serde_json::to_string(&first).unwrap().contains(TITLE));

    fixture.run_now("build").await.unwrap();
    let (second, report) = ended(&fixture).await;

    assert_eq!(second.outcome, RunOutcome::Succeeded);
    assert_eq!(report.started, []);
    assert_eq!(
        report.left_out[0].reason,
        LeftOutReason::Taken {
            workspace: from_issues(&fixture)[0]
        }
    );
    let logged = log.text();
    assert!(!logged.contains(TITLE), "{logged}");
    assert!(!logged.to_lowercase().contains("leaked"), "{logged}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_daemons_starts_are_settled_from_what_exists() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(7, TITLE)]);
    let (_, report) = run(&fixture).await;
    let sent = report.started[0].clone();
    wait_until_sent(&fixture, sent.session).await;
    let silent = SessionId::from_uuid(uuid::Uuid::now_v7());
    open_silent(&fixture, sent.workspace, silent).await;

    let no_workspace = entry(1, WorkspaceId::from_uuid(uuid::Uuid::now_v7()), silent);
    let no_session = entry(
        2,
        sent.workspace,
        SessionId::from_uuid(uuid::Uuid::now_v7()),
    );
    let no_message = entry(3, sent.workspace, silent);
    let told = entry(4, sent.workspace, sent.session);
    let broken = leave_running(
        &fixture,
        vec![no_workspace, no_session, no_message, told.clone()],
    );
    let whole = leave_running(&fixture, vec![told]);

    engine::sweep(&fixture.shared);

    let settled = stored(&fixture, broken);
    let not_started = PickedUpState::NotStarted {
        why: StartProblem::Interrupted,
    };
    let states: Vec<_> = settled
        .pickup
        .as_ref()
        .unwrap()
        .started
        .iter()
        .map(|picked| (picked.issue.identifier.clone(), picked.state.clone()))
        .collect();
    assert_eq!(
        states,
        [
            ("#2".to_owned(), not_started.clone()),
            ("#3".to_owned(), not_started),
            ("#4".to_owned(), PickedUpState::Started),
        ]
    );
    let left = &settled.pickup.as_ref().unwrap().left_out;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].issue.identifier, "#1");
    assert_eq!(left[0].reason, LeftOutReason::Interrupted);
    assert_eq!(settled.outcome, RunOutcome::Failed);
    assert_eq!(settled.reason.as_deref(), Some("daemon stopped"));
    let whole = stored(&fixture, whole);
    assert_eq!(whole.outcome, RunOutcome::Cancelled);
    assert_eq!(
        whole.pickup.unwrap().started[0].state,
        PickedUpState::Started
    );
}

/// Waits until `session` has been sent its first message.
pub(super) async fn wait_until_sent(fixture: &Fixture, session: SessionId) {
    let deadline = Instant::now() + PATIENCE;
    while sessions::timeline_end(&fixture.shared, session).seq == 0 {
        assert!(Instant::now() < deadline, "the Session was never sent");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Opens the Session `id` in `workspace` and sends it nothing.
pub(super) async fn open_silent(fixture: &Fixture, workspace: WorkspaceId, id: SessionId) {
    let opened = Opened {
        id: Some(id),
        workspace,
        model: None,
        harness: None,
        thinking: None,
        modes: SessionModes::OFF,
        linked: Vec::new(),
        worktree: None,
        lineage: Lineage::ROOT,
        name: None,
        prompt: None,
        prompt_id: None,
        start: false,
        started_by: None,
        brief: None,
    };
    sessions::open(&fixture.shared, opened).await.unwrap();
}

/// A start of issue `number` that was under way.
pub(super) fn entry(number: u64, workspace: WorkspaceId, session: SessionId) -> PickedUp {
    PickedUp {
        issue: PickupIssue {
            source: IssueSource::Github,
            identifier: format!("#{number}"),
            url: format!("https://github.com/o/r/issues/{number}"),
        },
        workspace,
        session,
        state: PickedUpState::Starting,
    }
}

/// Records a run of `build` that a daemon left running with `started`.
pub(super) fn leave_running(fixture: &Fixture, started: Vec<PickedUp>) -> AutomationRunId {
    let run = AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation: name("build"),
        cause: ensemblr_core::automation::interval::Cause::RunNow,
        outcome: RunOutcome::Running,
        queued_at: 1,
        started_at: Some(1),
        ended_at: None,
        exit_code: None,
        reason: None,
        pickup: Some(PickupReport {
            started,
            ..pickup::report::empty("Ready")
        }),
    };
    store::record_run(
        &mut fixture.shared.state.store(),
        fixture.project,
        &run,
        1,
        None,
    )
    .unwrap();
    run.id
}

/// The run `id` of `build` as the store holds it, with its report.
pub(super) fn stored(fixture: &Fixture, id: AutomationRunId) -> AutomationRunView {
    let store = fixture.shared.state.store();
    let mut run = store::run(&store, fixture.project, name("build"), Some(id))
        .unwrap()
        .unwrap();
    pickup::report::attach(&store, &mut run).unwrap();
    run
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_off_in_the_middle_of_a_creation_records_nothing() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    fixture.enable_declared("build").await;
    let held = pause(&fixture);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    store::disable(
        &mut fixture.shared.state.store(),
        fixture.project,
        name("build"),
    )
    .unwrap();
    held.resume.notify_one();
    fixture.wait_ended("build").await;

    let run = stored(&fixture, fixture.latest("build").unwrap().id);
    assert_eq!(run.outcome, RunOutcome::Cancelled);
    assert_eq!(run.pickup.unwrap().started, []);
    assert_eq!(from_issues(&fixture), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_made_while_an_update_is_installing() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    assert!(fixture.shared.updates.stop_if_idle(|| 0));

    fixture.run_now("build").await.unwrap();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Cancelled);
    assert_eq!(run.reason.as_deref(), Some("an update is installing"));
    assert_eq!(report.started, []);
    assert_eq!(from_issues(&fixture), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_projects_that_claim_one_issue_at_once_make_one_workspace() {
    let fixture = picking(PICKUP).await;
    let other = fixture.add_project("b", PICKUP).await;
    on_github(&fixture, "b");
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    enable_in(&fixture, other).await;
    let held = pause(&fixture);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    let run_now = AutomationRequest::RunNow {
        project: other,
        automation: name("build"),
    };
    fixture.request(run_now).await.unwrap();
    wait_ended_in(&fixture, other).await;
    let winner = from_issues(&fixture);
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;

    assert_eq!(winner.len(), 1);
    assert_eq!(from_issues(&fixture), winner);
    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started, []);
    assert_eq!(
        report.left_out[0].reason,
        LeftOutReason::Taken {
            workspace: winner[0]
        }
    );
}

/// Turns `build` of `project` on with what its checkout declares.
pub(super) async fn enable_in(fixture: &Fixture, project: ProjectId) {
    let refresh = AutomationRequest::Refresh { project };
    let Ok(AutomationResponse::Listed(list)) = fixture.request(refresh).await else {
        panic!("no list");
    };
    let mut declared = list.automations.iter();
    let build = declared.find(|view| view.name == name("build")).unwrap();
    let shown = list.shown_of(&build.action);
    let enable = AutomationRequest::Enable {
        project,
        automation: name("build"),
        shown,
    };
    fixture.request(enable).await.unwrap();
}

/// Waits until the newest run of `build` of `project` is over.
pub(super) async fn wait_ended_in(fixture: &Fixture, project: ProjectId) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let latest = store::latest(&fixture.shared.state.store(), project)
            .unwrap()
            .remove(&name("build"));
        if latest.is_some_and(|run| run.outcome.ended()) {
            return;
        }
        assert!(Instant::now() < deadline, "the run never ended");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn this_environments_limit_wins_over_max_active_and_changes_no_file() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    let file = fixture.users_checkout().join(".ensemblr/settings.toml");
    let before = std::fs::read(&file).unwrap();
    limit::set_limit(&mut fixture.shared.state.store(), PickupLimit::new(1)).unwrap();

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started.len(), 1);
    assert_eq!(report.started[0].issue.identifier, "#1");
    assert_eq!(report.left_out[0].reason, LeftOutReason::OverLimit);
    let view = fixture.view("build").await;
    assert_eq!(view.pickup.unwrap().limit, PickupLimit::new(1).unwrap());
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

/// A script of a Harness that loaded no `/factory:build`.
const NO_BUILD: &str = concat!(
    r#"{"step":"script","name":"work","version":1,"unavailable_commands":["factory:build"]}"#,
    "\n",
    r#"{"step":"text","literal":"Done."}"#,
);

/// The notices in the timeline of `session`, as they are stored.
fn notices(fixture: &Fixture, session: SessionId) -> Vec<String> {
    sessions::flush_timeline(&fixture.shared);
    let found = fixture.shared.state.store().read(|sql| {
        let mut select = sql.prepare(
            "SELECT body FROM timeline WHERE session = ?1 AND kind = 'notice' ORDER BY seq",
        )?;
        let rows = select.query_map([session.to_string()], |row| row.get(0))?;
        Ok::<Vec<String>, StoreError>(rows.collect::<Result<_, _>>()?)
    });
    found.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_first_command_says_so_in_the_chat_and_uses_no_place() {
    let settings = PICKUP.replace("/build", "/factory:build");
    let fixture = picking_with(&settings, |config| Config {
        fake: Some(playing(NO_BUILD)),
        ..config
    })
    .await;
    ready(&fixture, &[(1, "One"), (2, "Two")]);
    limit::set_limit(&mut fixture.shared.state.store(), PickupLimit::new(1)).unwrap();

    let (_, report) = run(&fixture).await;
    let [refused] = report.started.as_slice() else {
        panic!("one start: {report:?}");
    };
    let session = refused.session;
    let state = fixture
        .shared
        .live
        .hub
        .session(session)
        .unwrap()
        .summary()
        .state;
    assert_eq!(state, SessionState::Idle);
    let deadline = Instant::now() + PATIENCE;
    while !notices(&fixture, session)
        .iter()
        .any(|notice| notice.contains("command_unavailable"))
    {
        assert!(Instant::now() < deadline, "no notice was written");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    fixture.run_now("build").await.unwrap();
    let (_, report) = ended(&fixture).await;

    let next: Vec<_> = report
        .started
        .iter()
        .map(|started| started.issue.identifier.as_str())
        .collect();
    assert_eq!(next, ["#2"], "{report:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_changed_marker_or_prompt_turns_it_off_and_a_changed_interval_limit_or_batch_does_not() {
    let fixture = picking(PICKUP).await;
    fixture.enable_declared("build").await;

    fixture.merge(
        "[automations.build]\nevery = \"2h\"\nissues = \"Ready\"\nprompt = \"/build\"\nmax_active = 5\nbatch = true\n",
    );
    fixture.refresh().await;
    assert_eq!(fixture.view("build").await.state, AutomationState::On);

    for changed in [
        "[automations.build]\nevery = \"1m\"\nissues = \"Ready\"\nprompt = \"/build now\"\n",
        "[automations.build]\nevery = \"1m\"\nissues = \"Go\"\nprompt = \"/build\"\n",
    ] {
        fixture.merge(changed);
        fixture.refresh().await;
        assert_eq!(fixture.view("build").await.state, AutomationState::Changed);
        fixture.enable_declared("build").await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unmerged_edit_to_the_block_or_its_scope_changes_nothing() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    let clone = fixture.users_checkout();
    std::fs::write(
        clone.join(".ensemblr/settings.toml"),
        "[automations.build]\nevery = \"1m\"\nissues = \"Other\"\nprompt = \"/other\"\n\
         [linear]\nteams = [\"ENG\"]\n[kaneo]\nprojects = [\"KAN\"]\n\
         [git]\nshow_upstream_issues = true\n",
    )
    .unwrap();
    git(
        &clone,
        &[
            "remote",
            "add",
            "upstream",
            "https://github.com/o/upstream.git",
        ],
    );

    fixture.run_now("build").await.unwrap();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.marker, "Ready");
    assert_eq!(report.notices, []);
    assert_eq!(report.started.len(), 1);
    let asked = std::fs::read_to_string(fixture.temp.path().join("gh/log")).unwrap();
    assert!(asked.contains("--repo github.com/o/r "), "{asked}");
    assert!(!asked.contains("o/upstream"), "{asked}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tracker_that_cannot_be_read_fails_the_run() {
    let fixture = picking(PICKUP).await;
    std::fs::write(
        fixture.temp.path().join("gh/issues-o-r.fail"),
        "To get started with GitHub CLI, please run:  gh auth login",
    )
    .unwrap();

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    assert_eq!(run.reason.as_deref(), Some("couldn't read GitHub"));
    assert_eq!(report.notices.len(), 1);
    assert_eq!(fixture.view("build").await.state, AutomationState::Failing);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_with_no_harness_to_start_makes_nothing() {
    let fixture = Fixture::configured(PICKUP, false, |top, config| {
        write_gh(top);
        Config {
            gh: top.join("bin/gh"),
            ..config
        }
    })
    .await;
    on_github(&fixture, "");
    ready(&fixture, &[(1, "One")]);

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    assert_eq!(run.reason.as_deref(), Some("no Harness can run here"));
    assert_eq!(report.started, []);
    assert_eq!(from_issues(&fixture), []);
}
