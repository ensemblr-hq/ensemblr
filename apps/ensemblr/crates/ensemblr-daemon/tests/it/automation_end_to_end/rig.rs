//! The world the end-to-end test runs in: a headless daemon on the fake
//! Harness with no app attached, a Project whose fake remote holds the
//! dispatch automation and its script, a second Project the run may not
//! reach, a fake `gh` with one pull request and one issue, and a fake
//! Linear with one connected organization. The engine's clock is the rig's.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use ensemblr_client::{Client, NewWorkspace};
use ensemblr_core::automation::interval::Cause;
use ensemblr_core::{AutomationName, ProjectId, WorkspaceId};
use ensemblr_daemon::{Config, Daemon, IntegrationsConfig, StoreChoice};
use ensemblr_linear::fake::{FakeLinear, Issue, Organization, Team};
use ensemblr_protocol::{AutomationRunView, SourceRequest};
use serde_json::Value;

use super::script;
use crate::support::PATIENCE;
use crate::support::control::control_fake;
use crate::support::{Fixture, git};

/// The time the rig's clock starts at, in milliseconds since the Unix epoch.
pub(crate) const T0: i64 = 1_000_000_000_000;

/// One minute in milliseconds, the automation's `every`.
pub(crate) const MINUTE: i64 = 60_000;

/// The daemon, the Projects around it and the folder the script writes to.
pub(crate) struct Rig {
    pub(crate) fixture: Fixture,
    pub(crate) daemon: Daemon,
    pub(crate) client: Client,
    pub(crate) project: ProjectId,
    pub(crate) existing: WorkspaceId,
    pub(crate) other_project: ProjectId,
    pub(crate) other_workspace: WorkspaceId,
    pub(crate) out: PathBuf,
    pub(crate) clock: Arc<AtomicI64>,
    pub(crate) linear: FakeLinear,
}

/// A Linear organization with one issue, `ENG-1`.
fn organization() -> Organization {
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
        issues: vec![Issue {
            id: "a-1".to_owned(),
            identifier: "ENG-1".to_owned(),
            team_id: "team-a".to_owned(),
            title: "Work on ENG-1".to_owned(),
            state_type: "unstarted".to_owned(),
            state_name: None,
            project: None,
            priority: 1,
            updated_at: "2026-10-20T00:00:00.000Z".to_owned(),
        }],
    }
}

impl Rig {
    /// Builds the world and commits the automation to the fake remote's Base
    /// branch. The daemon has no subscriber and the automation is off.
    pub(crate) async fn new() -> Self {
        let linear = FakeLinear::start().await.unwrap();
        linear.seed(organization());
        let fixture = Fixture::new();
        fixture.pull_request(7, "pr-head");
        fixture.issue(11, "Forge issue");
        let config = Config {
            fake: Some(control_fake()),
            integrations: IntegrationsConfig {
                kaneo: ensemblr_kaneo::Endpoints::cloud(),
                linear: Some(linear.endpoints()),
                secret_store: StoreChoice::Memory,
            },
            ..fixture.config()
        };
        let daemon = Daemon::start(config).await.unwrap();
        let clock = Arc::new(AtomicI64::new(T0));
        let driven = Arc::clone(&clock);
        daemon.set_automation_clock(move || driven.load(Ordering::SeqCst));
        let client = Client::connect(daemon.socket(), "automation end to end")
            .await
            .unwrap();
        let project = client.add_project(&fixture.root).await.unwrap().id;
        let existing = client
            .create_workspace(NewWorkspace {
                id: None,
                project,
                source: SourceRequest::DefaultBranch,
                base: None,
                name: Some("existing".to_owned()),
                prompt: None,
            })
            .await
            .unwrap()
            .summary
            .id;
        let (other_project, other_workspace) = other(&fixture, &client).await;
        let rig = Self {
            existing,
            out: fixture.temp.path().join("answers"),
            fixture,
            daemon,
            client,
            project,
            other_project,
            other_workspace,
            clock,
            linear,
        };
        rig.sign_in_to_linear().await;
        rig.commit_automation();
        rig
    }

    /// Signs the client in to the fake Linear organization, playing the
    /// browser.
    async fn sign_in_to_linear(&self) {
        self.linear.sign_in_to("org-a");
        let started = self.client.linear_sign_in().await.unwrap();
        let (signed, browsed) = tokio::join!(
            self.client.await_linear_sign_in(started.attempt),
            self.linear.browse(&started.url)
        );
        assert_eq!(browsed, Ok(200));
        signed.unwrap();
    }

    /// Commits the settings and the script to the remote's Base branch.
    fn commit_automation(&self) {
        let folder = self.fixture.seed.join(".ensemblr-factory");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            self.fixture.seed.join(script::PATH),
            script::dispatch(&self.out, &self.other_project.to_string()),
        )
        .unwrap();
        self.fixture.write_settings(script::SETTINGS);
        self.fixture.push_main("add the dispatch automation");
    }

    /// The automation's name.
    pub(crate) fn name() -> AutomationName {
        AutomationName::new(script::NAME).unwrap()
    }

    /// Fetches the checkout, shows the user the command and turns the
    /// automation on, as the socket's request does.
    pub(crate) async fn enable(&self) {
        let listed = self.client.refresh_automations(self.project).await.unwrap();
        let declared = listed
            .automations
            .into_iter()
            .find(|view| view.name == Self::name())
            .expect("the checkout declares the automation");
        self.client
            .enable_automation(self.project, Self::name(), declared.action.shown())
            .await
            .unwrap();
    }

    /// Moves the clock one minute and a second past the enable, ticks the
    /// engine once and returns the run it fired.
    pub(crate) async fn fire_on_the_interval(&self) -> AutomationRunView {
        let now = T0 + MINUTE + 1_000;
        self.clock.store(now, Ordering::SeqCst);
        self.daemon.tick_automations(now).await;
        let run = self.latest().await.expect("the tick fired a run");
        assert_eq!(run.cause, Cause::Interval);
        run
    }

    /// The automation's newest run.
    pub(crate) async fn latest(&self) -> Option<AutomationRunView> {
        let list = self.client.list_automations(self.project).await.unwrap();
        list.automations
            .into_iter()
            .find(|view| view.name == Self::name())
            .and_then(|view| view.latest)
    }

    /// Waits until the newest run is over and returns it.
    pub(crate) async fn wait_ended(&self) -> AutomationRunView {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(run) = self.latest().await
                && run.outcome.ended()
            {
                return run;
            }
            assert!(Instant::now() < deadline, "the run never ended");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Enables the automation, fires it on its interval and waits for its end.
    pub(crate) async fn run(&self) -> AutomationRunView {
        self.enable().await;
        self.fire_on_the_interval().await;
        self.wait_ended().await
    }

    /// The answer the script saved as `name`, as JSON.
    pub(crate) fn answer(&self, name: &str) -> Value {
        let file = self.out.join(format!("{name}.json"));
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name}: {error}: {text}"))
    }

    /// The run's token and the address of the control server, as the script
    /// saved them.
    pub(crate) fn token_and_address(&self) -> (String, String) {
        let token = std::fs::read_to_string(self.out.join("token")).unwrap();
        let url = std::fs::read_to_string(self.out.join("url")).unwrap();
        (token, url.strip_prefix("http://").unwrap().to_owned())
    }

    /// Stops the daemon.
    pub(crate) async fn shutdown(self) {
        self.daemon.shutdown().await;
    }
}

/// A second Project, a plain repository with no remote, and a Workspace in
/// it: what a run's `listWorkspaces` must leave out and its `createWorkspace`
/// must refuse.
async fn other(fixture: &Fixture, client: &Client) -> (ProjectId, WorkspaceId) {
    let root = fixture.temp.path().join("src/other");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "--quiet", "--initial-branch", "main"]);
    std::fs::write(root.join("README.md"), "other\n").unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "--message", "first"]);
    let project = client.add_project(&root).await.unwrap().id;
    let workspace = client
        .create_workspace(NewWorkspace {
            id: None,
            project,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: Some("elsewhere".to_owned()),
            prompt: None,
        })
        .await
        .unwrap()
        .summary
        .id;
    (project, workspace)
}
