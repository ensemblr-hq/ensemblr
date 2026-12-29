//! Issue pickup on two daemons of one Fleet (ADR 0276): only the selected one
//! picks up, and a move waits for the old one's Session to let its issue go.

use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::Lifecycle;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::fleet::{Listen, ListenSetting, MachineKey};
use ensemblr_core::integrations::{IssueLink, LinkTracker};
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_linear::fake::{Failure, FakeLinear};
use ensemblr_protocol::{
    AutomationFailure, NewWorkspace, PickedUpState, RunOutcome, SourceRequest, StartProblem,
};

use super::fixture::{Fixture, MINUTE, T0, pair};
use super::pickup::{
    DONE, PICKUP, ended, from_issues, labelled, on_github, pause_at, ready, write_gh,
};
use super::pickup_handover::{TWO, default_to_the_script, listed, turn_over};
use super::pickup_sources::{linear_with, on_an_alias, script, until_idle};
use super::pickup_waiting::{armed, limited};
use crate::PATIENCE;
use crate::automation::Cached;
use crate::automation::pickup::{active, holds_an_issue};
use crate::config::Config;
use crate::daemon::Daemon;
use crate::fleet::runner;
use crate::integrations::linear::tests::sign_in;
use crate::integrations::links::tests::{container, pick};
use crate::sessions;
use crate::workspaces::pause::PauseAt;

/// A daemon that listens on loopback, its Project on GitHub with `build` on.
struct Member {
    daemon: Daemon,
    client: Client,
    fixture: Fixture,
}

impl Member {
    /// A daemon outside any Fleet whose Sessions play `script`, with `build`
    /// turned on.
    async fn new(script: &str) -> Self {
        Self::with(script, PICKUP, None).await
    }

    /// [`new`](Self::new) with `settings` on the Base branch, signed in to
    /// `linear`. With it the Project's `origin` is one the Fleet knows a pick by,
    /// where GitHub's is read through a rewrite to a local path.
    async fn with(script: &str, settings: &str, linear: Option<&FakeLinear>) -> Self {
        let temp = tempfile::tempdir().unwrap();
        write_gh(temp.path());
        let script = Script::parse(Path::new("work.jsonl"), script).unwrap();
        let fake = FakeConfig {
            rate: 50.0,
            ..FakeConfig::new([("work".to_owned(), script)].into())
        };
        let mut config = Config {
            gh: temp.path().join("bin/gh"),
            fake: Some(fake),
            ..Fixture::config(temp.path(), false)
        };
        config.integrations.linear = linear.map(FakeLinear::endpoints);
        default_to_the_script(&config);
        let daemon = Daemon::start(config).await.unwrap();
        if let Some(linear) = linear {
            sign_in(daemon.shared(), linear, "org-a").await;
        }
        let client = Client::connect(daemon.socket(), "pickup-machine-test")
            .await
            .unwrap();
        let setting = ListenSetting {
            mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
            port: Some(0),
        };
        client.fleet_set_listen(setting).await.unwrap();
        let fixture = Fixture::on(temp, Arc::clone(daemon.shared()), settings).await;
        if linear.is_some() {
            on_an_alias(&fixture);
        } else {
            on_github(&fixture, "");
        }
        fixture.enable_declared("build").await;
        Self {
            daemon,
            client,
            fixture,
        }
    }

    /// This Machine's key.
    async fn key(&self) -> MachineKey {
        self.client.fleet_view().await.unwrap().me.unwrap().key
    }

    /// Why it starts nothing now.
    async fn held(&self) -> Option<Held> {
        self.client.automation_host().await.unwrap().held
    }

    /// Waits until it may start automations.
    async fn may_start(&self) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            runner::ask(self.daemon.shared()).await;
            if self.held().await.is_none() {
                return;
            }
            assert!(Instant::now() < deadline, "it never might start");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Picks `links` for its Project, or with `None` follows the file, and tells
    /// the Fleet.
    async fn picks(&self, links: Option<&[IssueLink]>) {
        let project = self.fixture.project;
        let at = crate::integrations::trackers::now_ms();
        pick(
            self.daemon.shared(),
            project,
            LinkTracker::Linear,
            links,
            at,
        )
        .await;
    }

    /// Waits until `build` stands at `state`, as a pick that arrives makes it.
    async fn stands_at(&self, state: AutomationState) {
        let deadline = Instant::now() + PATIENCE;
        while self.fixture.view("build").await.state != state {
            assert!(Instant::now() < deadline, "the pick never arrived");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// How many runs of `build` it has recorded, once none is going.
    async fn runs(&self) -> i64 {
        if self.fixture.latest("build").is_some() {
            self.fixture.wait_ended("build").await;
        }
        self.fixture.runs("build")
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_is_deselected_while_a_session_opens_records_none() {
    let (a, b) = (Member::new(DONE).await, Member::new(DONE).await);
    ready(&a.fixture, &[(1, "One")]);
    pair(&a.client, &b.client).await;
    a.client
        .select_automation_repositories(Vec::new(), Some(a.key().await), None)
        .await
        .unwrap();
    a.may_start().await;
    let held = pause_at(&a.fixture, PauseAt::BeforeSession);
    a.fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    a.client
        .select_automation_repositories(Vec::new(), Some(b.key().await), None)
        .await
        .unwrap();
    held.resume.notify_one();
    let (run, report) = ended(&a.fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed, "{:?}", run.reason);
    let why = StartProblem::Interrupted;
    assert_eq!(report.started[0].state, PickedUpState::NotStarted { why });
    let session = report.started[0].session;
    let records = a.daemon.shared().state.records();
    assert!(records.session(session).is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_publication_after_the_workspace_is_recorded_is_asked_about_again() {
    let (a, b) = (Member::new(DONE).await, Member::new(DONE).await);
    ready(&a.fixture, &[(1, "One")]);
    pair(&a.client, &b.client).await;
    a.client
        .select_automation_repositories(Vec::new(), Some(a.key().await), None)
        .await
        .unwrap();
    a.may_start().await;
    let held = pause_at(&a.fixture, PauseAt::AfterRecord);
    a.fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    let shared = a.daemon.shared();
    let change = runner::still(shared, runner::membership(shared))
        .await
        .unwrap();
    runner::sources_grew(shared);
    drop(change);
    held.resume.notify_one();
    let (run, report) = ended(&a.fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started[0].state, PickedUpState::Started);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_selected_machine_picks_an_issue_up() {
    let (a, b) = (Member::new(DONE).await, Member::new(DONE).await);
    ready(&a.fixture, &[(1, "One")]);
    ready(&b.fixture, &[(1, "One")]);
    pair(&a.client, &b.client).await;

    a.fixture.tick(T0 + MINUTE).await;
    b.fixture.tick(T0 + MINUTE).await;
    assert_eq!((a.runs().await, b.runs().await), (0, 0));

    let key_a = a.key().await;
    b.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;
    let mut recorded = 0;
    for now in [T0 + 10 * MINUTE, T0 + 11 * MINUTE] {
        a.fixture.tick(now).await;
        b.fixture.tick(now).await;
        recorded += 1;
        assert_eq!((a.runs().await, b.runs().await), (recorded, 0));
    }
    a.fixture.run_now("build").await.unwrap();
    assert_eq!(a.runs().await, recorded + 1);
    runner::sleep(b.daemon.shared(), Duration::from_secs(3600));
    b.fixture.tick(T0 + 90 * MINUTE).await;
    let refused = b.fixture.run_now("build").await.unwrap_err();

    assert!(
        matches!(&refused, AutomationFailure::Held { held: Held::Elsewhere { machine }, .. } if *machine == key_a),
        "{refused:?}"
    );
    assert_eq!(b.runs().await, 0);
    assert_eq!(from_issues(&a.fixture).len(), 1);
    assert_eq!(from_issues(&b.fixture), []);
}

/// Pairs `a` and `b`, has `a` run automations and starts what is ready there.
/// Answers both keys.
async fn started_on(a: &Member, b: &Member) -> (MachineKey, MachineKey) {
    pair(&a.client, &b.client).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    b.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;
    a.fixture.run_now("build").await.unwrap();
    let run = a.fixture.wait_ended("build").await;
    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(from_issues(&a.fixture).len(), 1);
    (key_a, key_b)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_waits_while_the_old_machines_session_works_and_then_while_its_issue_is_ready() {
    let (a, b) = (Member::new(&limited(3600)).await, Member::new(DONE).await);
    ready(&a.fixture, &[(1, "One")]);
    ready(&b.fixture, &[(1, "One")]);
    let (key_a, key_b) = started_on(&a, &b).await;
    let session = active(a.daemon.shared(), a.fixture.project)[0];

    b.client
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();
    b.fixture.tick(T0 + 30 * MINUTE).await;

    let waiting = Some(Held::WaitingFor {
        machines: vec![key_a],
    });
    labelled(&a.fixture, 1, &[]);
    assert!(holds_an_issue(a.daemon.shared(), None).await, "it works on");
    assert_eq!((b.held().await, b.runs().await), (waiting.clone(), 0));

    labelled(&a.fixture, 1, &["ready"]);
    armed(&a.fixture, session).await;
    sessions::continue_at_reset(a.daemon.shared(), session, false)
        .await
        .unwrap();
    assert_eq!(active(a.daemon.shared(), a.fixture.project), []);
    assert!(
        holds_an_issue(a.daemon.shared(), None).await,
        "it is still ready"
    );
    assert_eq!((b.held().await, b.runs().await), (waiting, 0));

    labelled(&a.fixture, 1, &[]);
    assert!(!holds_an_issue(a.daemon.shared(), None).await);
    runner::ended(a.daemon.shared());
    b.may_start().await;
    b.fixture.tick(T0 + 60 * MINUTE).await;
    assert_eq!(b.runs().await, 1);
    let run = b.fixture.view("build").await.latest.unwrap();
    let started = run.pickup.unwrap().started;
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].state, PickedUpState::Started);
    assert_eq!(from_issues(&b.fixture), [started[0].workspace]);
    a.fixture.tick(T0 + 60 * MINUTE).await;
    assert_eq!(a.runs().await, 1);
}

/// The settings of a repository that takes the issues of Linear's team `ENG`
/// and of no forge.
fn of_team() -> String {
    format!("{PICKUP}[linear]\nteams = [\"ENG\"]\n[git]\nforge = \"none\"\n")
}

/// Two Machines with a repository of [`of_team`] each, signed in to a Linear
/// with one ready issue there.
async fn on_linear() -> (FakeLinear, Member, Member) {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(linear_with(1));
    let a = Member::with(DONE, &of_team(), Some(&fake)).await;
    let b = Member::with(DONE, &of_team(), Some(&fake)).await;
    (fake, a, b)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_waits_for_an_issue_the_picked_links_no_longer_take_and_for_no_other() {
    let (fake, a, b) = on_linear().await;
    let (key_a, key_b) = started_on(&a, &b).await;
    until_idle(&a.fixture).await;

    a.picks(Some(&[container("team-b")])).await;
    b.client
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();

    assert!(holds_an_issue(a.daemon.shared(), None).await);
    let waiting = Held::WaitingFor {
        machines: vec![key_a],
    };
    assert_eq!(b.held().await, Some(waiting));
    fake.fail("org-a", Failure::Http500);
    assert!(
        holds_an_issue(a.daemon.shared(), None).await,
        "Linear can't tell"
    );
    fake.heal("org-a");

    let mut moved_on = linear_with(2);
    moved_on.issues[0].state_name = Some("Building".to_owned());
    fake.seed(moved_on);
    assert!(
        !holds_an_issue(a.daemon.shared(), None).await,
        "the other ready issue isn't its own"
    );
    runner::ended(a.daemon.shared());
    b.may_start().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_that_arrives_from_another_machine_stops_the_pickup_until_the_approved_one_is_back()
{
    let (_fake, a, b) = on_linear().await;
    pair(&a.client, &b.client).await;
    let key_b = b.key().await;
    a.client
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();
    b.may_start().await;

    let team = [container("team-a")];
    let mut now = T0;
    for links in [Some(&team[..]), Some(&[]), None] {
        a.picks(links).await;
        b.stands_at(AutomationState::LinksChanged).await;

        now += 10 * MINUTE;
        b.fixture.tick(now).await;
        assert_eq!(b.runs().await, 0, "{links:?}");
        assert_eq!(from_issues(&b.fixture), []);

        b.fixture.enable_declared("build").await;
        let state = b.fixture.view("build").await.state;
        assert_eq!(state, AutomationState::On, "{links:?}");
    }

    a.picks(Some(&team)).await;
    b.stands_at(AutomationState::LinksChanged).await;
    a.picks(None).await;
    b.stands_at(AutomationState::On).await;
    b.fixture.tick(now + 10 * MINUTE).await;
    assert_eq!(b.runs().await, 1);
    assert_eq!(from_issues(&b.fixture).len(), 1);
}

/// The report that says what marked an issue goes with its run's record, and the
/// block that says what marks it now is no longer declared.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_asks_about_an_issue_whose_marker_nothing_says_any_more() {
    let (fake, a, b) = on_linear().await;
    let (_, key_b) = started_on(&a, &b).await;
    until_idle(&a.fixture).await;
    let shared = a.daemon.shared();
    let pruned = |sql: &rusqlite::Transaction<'_>| {
        sql.execute("DELETE FROM automation_pickup_runs", [])?;
        Ok(())
    };
    shared.state.store().local(pruned).unwrap();
    let none = Cached {
        declared: Some(Arc::default()),
        ..shared.automations.cached(shared, a.fixture.project)
    };
    shared.automations.put_cached(a.fixture.project, none);
    b.client
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();

    assert!(holds_an_issue(shared, None).await, "it is open");
    let mut done = linear_with(1);
    done.issues[0].state_type = "completed".to_owned();
    fake.seed(done);
    assert!(!holds_an_issue(shared, None).await);
    fake.seed(linear_with(0));
    assert!(!holds_an_issue(shared, None).await, "it is gone");
    runner::ended(shared);
    b.may_start().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_request_of_the_fleet_waits_while_git_hangs_under_a_start() {
    let (_fake, a, b) = on_linear().await;
    pair(&a.client, &b.client).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    b.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;
    let held = pause_at(&a.fixture, PauseAt::AfterMake);
    a.fixture.run_now("build").await.unwrap();
    held.reached.notified().await;
    let top = a.fixture.temp.path();
    let (asked, go) = (top.join("asked"), top.join("go"));
    let hooks = a.fixture.users_checkout().join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    script(
        &hooks.join("post-checkout"),
        &format!(
            "touch '{}'; while [ ! -e '{}' ]; do sleep 0.05; done",
            asked.display(),
            go.display()
        ),
    );
    let by_hand = NewWorkspace {
        id: None,
        project: a.fixture.project,
        source: SourceRequest::DefaultBranch,
        base: None,
        name: None,
        prompt: None,
    };
    let client = a.client.clone();
    let making = tokio::spawn(async move { client.create_workspace(by_hand).await });
    let deadline = Instant::now() + PATIENCE;
    while !asked.exists() {
        assert!(Instant::now() < deadline, "git never ran the hook");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    held.resume.notify_one();

    let requests = async {
        a.client
            .set_automation_limit(PickupLimit::new(3))
            .await
            .unwrap();
        a.picks(Some(&[])).await;
        b.client
            .select_automation_repositories(Vec::new(), Some(key_b), None)
            .await
            .unwrap();
        a.client
            .fleet_merge(b.client.fleet_view().await.unwrap().list)
            .await
            .unwrap();
    };
    tokio::time::timeout(PATIENCE, requests)
        .await
        .expect("no request waits for git");
    assert_eq!(
        a.fixture.latest("build").unwrap().outcome,
        RunOutcome::Running
    );
    assert!(!making.is_finished(), "git still hangs");

    std::fs::write(&go, "").unwrap();
    making.await.unwrap().unwrap();
    let run = a.fixture.wait_ended("build").await;
    assert_eq!(run.outcome, RunOutcome::Cancelled, "{:?}", run.reason);
    assert_eq!(from_issues(&a.fixture), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_deselected_while_an_archive_is_decided_archives_nothing() {
    let (a, b) = (
        Member::with(DONE, TWO, None).await,
        Member::with(DONE, TWO, None).await,
    );
    pair(&a.client, &b.client).await;
    a.client
        .select_automation_repositories(Vec::new(), Some(a.key().await), None)
        .await
        .unwrap();
    a.may_start().await;
    a.fixture.enable_declared("triage").await;
    listed(&a.fixture, "Todo");
    a.fixture.run_now("triage").await.unwrap();
    a.fixture.wait_ended("triage").await;
    let triaged = a
        .fixture
        .view("triage")
        .await
        .latest
        .unwrap()
        .pickup
        .unwrap();
    turn_over(&a.fixture, triaged.started[0].session).await;
    listed(&a.fixture, "Build");
    a.fixture.run_now("build").await.unwrap();
    let built = ended(&a.fixture).await.1;
    turn_over(&a.fixture, built.started[0].session).await;
    a.fixture.at(T0 + MINUTE / 2);
    a.fixture.run_now("triage").await.unwrap();
    a.fixture.wait_ended("triage").await;
    let paused = pause_at(&a.fixture, PauseAt::BeforeArchive);
    let shared = Arc::clone(&a.fixture.shared);
    let tick = tokio::spawn(async move {
        crate::automation::engine::tick_once(&shared, T0 + MINUTE).await;
    });
    paused.reached.notified().await;

    a.client
        .select_automation_repositories(Vec::new(), Some(b.key().await), None)
        .await
        .unwrap();
    paused.resume.notify_one();
    tick.await.unwrap();

    let records = a.daemon.shared().state.records();
    let triage = &records.workspaces[&triaged.started[0].workspace].workspace;
    assert_eq!(triage.lifecycle, Lifecycle::Live);
}

/// Publication growth during a wait requires a fresh Fleet exchange before Run now.
#[tokio::test(flavor = "multi_thread")]
async fn run_now_asks_again_when_sources_grow_while_it_waits_for_the_project() {
    let (a, b) = (Member::new(DONE).await, Member::new(DONE).await);
    pair(&a.client, &b.client).await;
    a.client
        .select_automation_repositories(Vec::new(), Some(a.key().await), None)
        .await
        .unwrap();
    a.may_start().await;
    let shared = a.daemon.shared();
    let gate = shared.automations.gate(a.fixture.project);
    let held = gate.lock().await;
    let mut running = std::pin::pin!(a.fixture.run_now("build"));
    tokio::select! {
        biased;
        _ = &mut running => panic!("Run now must wait for the Project gate"),
        () = std::future::ready(()) => {}
    }
    let change = runner::still(shared, runner::membership(shared))
        .await
        .unwrap();
    runner::sources_grew(shared);
    drop(change);
    drop(held);
    let result = tokio::time::timeout(PATIENCE, running)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        result,
        ensemblr_protocol::AutomationResponse::Started { .. }
    ));
    assert_eq!(a.fixture.runs("build"), 1);
}
