//! The world issue pickup's end-to-end tests run in: a headless daemon on the
//! fake Harness, one Project whose fake remote holds the pickup blocks on its
//! Base branch, a fake Linear and the automation clock in the test's hands.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use ensemblr_client::{Client, NewWorkspace, SessionState, SessionView, SourceRequest};
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{AutomationName, Lifecycle, ProjectId, SessionId, Source, WorkspaceId};
use ensemblr_daemon::{Config, Daemon, IntegrationsConfig, StoreChoice};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal, Script};
use ensemblr_linear::fake::{FakeLinear, Issue, Organization, Team};
use ensemblr_protocol::{AutomationRunView, PickedUp, PickupReport, WorkspaceSummary};
use serde_json::json;

use crate::support::control::control_fake;
use crate::support::sessions::Follow;
use crate::support::{Fixture, PATIENCE, git, path};

/// The time the rig's clock starts at, in milliseconds since the Unix epoch.
const T0: i64 = 1_000_000_000_000;

/// The time between two ticks: each block's `every`, and a second.
const STEP: i64 = 61_000;

/// The scripts a pickup's Session plays: one that finishes, one that runs
/// until it is interrupted and one whose Harness exits.
const SCRIPTS: [(&str, &str); 3] = [
    ("pickup-done", r#"{"step":"text","literal":"Done."}"#),
    (
        "pickup-long",
        "{\"step\":\"text\",\"literal\":\"Working.\"}\n{\"step\":\"pause\",\"ms\":600000000}\n{\"step\":\"text\",\"literal\":\"Done.\"}",
    ),
    (
        "pickup-crash",
        r#"{"step":"crash","code":1,"stderr":"boom"}"#,
    ),
];

/// The daemon, its Project and what the test drives them with.
pub(super) struct Rig {
    pub(super) fixture: Fixture,
    pub(super) daemon: Daemon,
    pub(super) client: Client,
    pub(super) project: ProjectId,
    pub(super) linear: FakeLinear,
    pub(super) journal: FakeJournal,
    clock: Arc<AtomicI64>,
}

/// The `[automations.<name>]` table of a pickup of `marker` with `prompt`.
pub(super) fn block(name: &str, marker: &str, prompt: &str) -> String {
    format!(
        "[automations.{name}]\nevery = \"1m\"\nissues = \"{marker}\"\nprompt = \"{prompt}\"\n\n"
    )
}

/// The automation name `text`.
pub(super) fn name(text: &str) -> AutomationName {
    AutomationName::new(text).unwrap()
}

impl Rig {
    /// A GitHub Project whose Base branch holds `settings`, its Sessions
    /// playing `script`.
    pub(super) async fn new(script: &str, settings: &str) -> Self {
        let fixture = Fixture::new();
        let config = fixture.config();
        Self::start(fixture, config, script, settings).await
    }

    /// [`Rig::new`] for a Project whose `origin` is `group/repo` on GitLab.
    pub(super) async fn gitlab(script: &str, settings: &str) -> Self {
        let fixture = Fixture::new();
        let config = fixture.config_at("https://gitlab.com/group/repo.git");
        Self::start(fixture, config, script, settings).await
    }

    /// Commits `settings`, starts the daemon on `config` with the fake
    /// Harness's `script` as the default model, and adds the Project.
    async fn start(fixture: Fixture, config: Config, script: &str, settings: &str) -> Self {
        let linear = FakeLinear::start().await.unwrap();
        let journal = FakeJournal::default();
        let file = fixture.places.config_file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let model = format!("fake/{script}");
        std::fs::write(
            file,
            json!({"app": {"models": {"defaultModel": model}}}).to_string(),
        )
        .unwrap();
        fixture.write_settings(settings);
        fixture.push_main("add the pickup blocks");
        let config = Config {
            fake: Some(fake(journal.clone())),
            integrations: IntegrationsConfig {
                kaneo: ensemblr_kaneo::Endpoints::cloud(),
                linear: Some(linear.endpoints()),
                secret_store: StoreChoice::Memory,
            },
            first_archive_after: Duration::ZERO,
            ..config
        };
        let daemon = Daemon::start(config).await.unwrap();
        let clock = Arc::new(AtomicI64::new(T0));
        let driven = Arc::clone(&clock);
        daemon.set_automation_clock(move || driven.load(Ordering::SeqCst));
        let client = Client::connect(daemon.socket(), "issue pickup end to end")
            .await
            .unwrap();
        let project = client.add_project(&fixture.root).await.unwrap().id;
        Self {
            fixture,
            daemon,
            client,
            project,
            linear,
            journal,
            clock,
        }
    }

    /// Adds a second Project, another clone of the same remote.
    pub(super) async fn second_project(&self) -> ProjectId {
        let root: PathBuf = self.fixture.temp.path().join("src/second");
        git(
            self.fixture.temp.path(),
            &["clone", "--quiet", path(&self.fixture.origin), path(&root)],
        );
        point_at_github(&root, &self.fixture.origin);
        self.client.add_project(&root).await.unwrap().id
    }

    /// Makes `octocat/demo` hold the labels `names`.
    pub(super) fn labels(&self, names: &[&str]) {
        let listed: Vec<_> = names.iter().map(|name| json!({ "name": name })).collect();
        let file = self.fixture.gh.join("labels-octocat-demo.json");
        std::fs::write(file, serde_json::Value::from(listed).to_string()).unwrap();
    }

    /// Signs in to the fake Linear organization holding `issues`.
    pub(super) async fn connect_linear(&self, issues: Vec<Issue>) {
        self.connect_organization(organization(issues)).await;
    }

    /// Signs in to `organization` on the fake Linear, playing the browser.
    pub(super) async fn connect_organization(&self, organization: Organization) {
        let id = organization.id.clone();
        self.linear.seed(organization);
        self.linear.sign_in_to(&id);
        let started = self.client.linear_sign_in().await.unwrap();
        let (signed, browsed) = tokio::join!(
            self.client.await_linear_sign_in(started.attempt),
            self.linear.browse(&started.url)
        );
        assert_eq!(browsed, Ok(200));
        signed.unwrap();
    }

    /// Fetches `project`'s checkout and turns its automation `block` on.
    pub(super) async fn enable(&self, project: ProjectId, block: &str) {
        let listed = self.client.refresh_automations(project).await.unwrap();
        let declared = listed
            .automations
            .iter()
            .find(|view| view.name == name(block))
            .expect("the checkout declares the automation");
        self.client
            .enable_automation(project, name(block), listed.shown_of(&declared.action))
            .await
            .unwrap();
    }

    /// The newest run of `project`'s automation `block`.
    pub(super) async fn latest(
        &self,
        project: ProjectId,
        block: &str,
    ) -> Option<AutomationRunView> {
        let list = self.client.list_automations(project).await.unwrap();
        list.automations
            .into_iter()
            .find(|view| view.name == name(block))
            .and_then(|view| view.latest)
    }

    /// Moves the clock past every block's interval, ticks the engine once
    /// and returns the finished run of each of `blocks`, in their order.
    pub(super) async fn tick(&self, blocks: &[(ProjectId, &str)]) -> Vec<AutomationRunView> {
        let mut before = Vec::new();
        for (project, block) in blocks {
            before.push(self.latest(*project, block).await.map(|run| run.id));
        }
        let now = self.clock.fetch_add(STEP, Ordering::SeqCst) + STEP;
        self.daemon.tick_automations(now).await;
        let mut runs = Vec::new();
        for ((project, block), before) in blocks.iter().zip(before) {
            let new = |run: &AutomationRunView| Some(run.id) != before;
            runs.push(self.ended(*project, block, new).await);
        }
        runs
    }

    /// Moves the clock `by` milliseconds, no tick with it.
    pub(super) fn advance(&self, by: i64) {
        self.clock.fetch_add(by, Ordering::SeqCst);
    }

    /// Moves the clock a second, short of every block's interval, and ticks
    /// the engine once.
    pub(super) async fn tick_soon(&self) {
        let now = self.clock.fetch_add(1_000, Ordering::SeqCst) + 1_000;
        self.daemon.tick_automations(now).await;
    }

    /// [`Rig::tick_soon`] until it brings a new run of the first Project's
    /// `block`, which it returns once that run is over.
    pub(super) async fn ticked_run(&self, block: &str) -> AutomationRunView {
        let before = self.latest(self.project, block).await.map(|run| run.id);
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.tick_soon().await;
            let latest = self.latest(self.project, block).await;
            if latest.is_some_and(|run| Some(run.id) != before) {
                return self
                    .ended(self.project, block, |run| Some(run.id) != before)
                    .await;
            }
            assert!(Instant::now() < deadline, "{block} never ran");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Waits until the newest run of `block` is one `wanted` accepts and is
    /// over, and returns it.
    async fn ended(
        &self,
        project: ProjectId,
        block: &str,
        wanted: impl Fn(&AutomationRunView) -> bool,
    ) -> AutomationRunView {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(run) = self.latest(project, block).await
                && wanted(&run)
                && run.outcome.ended()
            {
                return run;
            }
            assert!(Instant::now() < deadline, "{block}'s run never ended");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Runs the first Project's `block` now and returns the finished run's
    /// report. Two blocks of one Project take turns this way.
    pub(super) async fn run_now(&self, block: &str) -> PickupReport {
        let started = self
            .client
            .run_automation_now(self.project, name(block))
            .await
            .unwrap();
        report(
            self.ended(self.project, block, |run| run.id == started.id)
                .await,
        )
    }

    /// [`Rig::tick`] for one block of the first Project: its run's report.
    pub(super) async fn pick(&self, block: &str) -> PickupReport {
        let run = self.tick(&[(self.project, block)]).await.remove(0);
        report(run)
    }

    /// The live Workspaces of `project`.
    pub(super) async fn workspaces(&self, project: ProjectId) -> Vec<WorkspaceSummary> {
        self.client
            .subscribe_workspaces()
            .await
            .unwrap()
            .workspaces()
            .iter()
            .filter(|summary| summary.project == project && summary.lifecycle == Lifecycle::Live)
            .cloned()
            .collect()
    }

    /// The tracker's own name, as the record keeps it, of the issue
    /// `workspace` was made from.
    pub(super) async fn made_from(&self, workspace: WorkspaceId) -> serde_json::Value {
        let opened = self.client.subscribe_workspace(workspace).await.unwrap();
        match &opened.detail().source {
            Source::Issue { tracker, .. } => json!(tracker),
            other => panic!("made from {other:?}"),
        }
    }

    /// Makes a Workspace of `project` from `source`, as the user does.
    pub(super) async fn by_hand(&self, source: SourceRequest) -> WorkspaceSummary {
        self.client
            .create_workspace(NewWorkspace {
                id: None,
                project: self.project,
                source,
                base: None,
                name: None,
                prompt: None,
            })
            .await
            .unwrap()
            .summary
    }

    /// Follows `session` until `done` holds of its view, which it returns.
    pub(super) async fn follow(
        &self,
        session: SessionId,
        done: impl Fn(&SessionView) -> bool,
    ) -> SessionView {
        let subscription = self.client.subscribe_session(session).await.unwrap();
        let view = subscription.view().clone();
        let mut follow = Follow { subscription, view };
        follow.until(done).await;
        follow.view
    }

    /// Waits until the Harness of `picked`'s Session runs its long turn.
    pub(super) async fn running(&self, picked: &PickedUp) -> SessionView {
        self.follow(picked.session, |view| said(view, "Working."))
            .await
    }

    /// Waits until `picked`'s Session finished its turn.
    pub(super) async fn finished(&self, picked: &PickedUp) -> SessionView {
        self.follow(picked.session, |view| {
            said(view, "Done.") && view.summary.state == SessionState::Idle
        })
        .await
    }

    /// Stops the long turn of `picked`'s Session and waits until it is idle.
    pub(super) async fn interrupt(&self, picked: &PickedUp) {
        self.client.interrupt_session(picked.session).await.unwrap();
        self.follow(picked.session, |view| {
            view.summary.state == SessionState::Idle
        })
        .await;
    }

    /// The first message the Harness was sent in `session`, or nothing. The
    /// fake's own id for a conversation is the Session's UUID.
    pub(super) fn sent(&self, session: SessionId) -> String {
        let id = session.to_string();
        self.journal
            .calls()
            .into_iter()
            .find_map(|call| match call {
                FakeCall::Send { session, text } if session.to_string() == id => Some(text),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Stops the daemon.
    pub(super) async fn shutdown(self) {
        self.daemon.shutdown().await;
    }
}

/// The report of the pickup `run`.
pub(super) fn report(run: AutomationRunView) -> PickupReport {
    run.pickup.expect("a pickup run has a report")
}

/// Whether the Harness of `view` said `words`.
fn said(view: &SessionView, words: &str) -> bool {
    view.entries
        .iter()
        .any(|entry| matches!(&entry.kind, EntryKind::Text { text, .. } if text.contains(words)))
}

/// The control tests' fake with [`SCRIPTS`], writing its calls to `journal`.
fn fake(journal: FakeJournal) -> FakeConfig {
    let base = control_fake();
    let mut scripts: BTreeMap<String, Script> = (*base.scripts).clone();
    for (name, text) in SCRIPTS {
        let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
        scripts.insert(name.to_owned(), script);
    }
    FakeConfig {
        scripts: Arc::new(scripts),
        journal: Some(journal),
        ..base
    }
}

/// Names `origin` as GitHub's `octocat/demo` in the clone at `root`, whose
/// git still reaches it.
fn point_at_github(root: &Path, origin: &Path) {
    let url = "https://github.com/octocat/demo.git";
    let rewrite = format!("url.{}.insteadOf", origin.display());
    git(root, &["config", &rewrite, url]);
    git(root, &["remote", "set-url", "origin", url]);
}

/// The Linear organization `org-a`, with the team `ENG` and `issues`.
pub(super) fn organization(issues: Vec<Issue>) -> Organization {
    Organization {
        id: "org-a".to_owned(),
        name: "Acme".to_owned(),
        url_key: "acme".to_owned(),
        viewer: ("org-a-viewer".to_owned(), "Acme viewer".to_owned()),
        teams: vec![Team {
            id: "team-a".to_owned(),
            key: "ENG".to_owned(),
            name: "Engineering".to_owned(),
        }],
        issues,
    }
}

/// The issue `ENG-<number>` in the status `state`, in the Linear project
/// `project` if one is named.
pub(super) fn linear_issue(number: u32, state: &str, project: Option<&str>) -> Issue {
    Issue {
        id: format!("a-{number}"),
        identifier: format!("ENG-{number}"),
        team_id: "team-a".to_owned(),
        title: format!("Work on ENG-{number}"),
        state_type: "unstarted".to_owned(),
        state_name: Some(state.to_owned()),
        project: project.map(|name| (format!("project-{name}"), name.to_owned())),
        priority: 1,
        updated_at: "2026-10-20T00:00:00.000Z".to_owned(),
    }
}
