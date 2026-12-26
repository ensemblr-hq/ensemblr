//! Issue pickup on two daemons of one Fleet (ADR 0276): only the selected one
//! picks up, and a move waits for the old one's Session to let its issue go.

use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::fleet::{Listen, ListenSetting, MachineKey};
use ensemblr_core::integrations::LinkTracker;
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_linear::fake::FakeLinear;
use ensemblr_protocol::{AutomationFailure, PickedLinks, PickedUpState, RunOutcome};

use super::fixture::{Fixture, MINUTE, T0, pair};
use super::pickup::{
    DONE, NO_GITHUB_HOST, PICKUP, from_issues, gh_answers, on_github, origin_at, ready, write_gh,
};
use super::pickup_sources::{BUSY, linear_with, on_an_alias};
use crate::PATIENCE;
use crate::automation::pickup::{active, holds_an_issue};
use crate::config::Config;
use crate::daemon::Daemon;
use crate::fleet::runner;
use crate::integrations::linear::tests::sign_in;
use crate::integrations::links::picked;
use crate::integrations::links::tests::{container, pick};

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

    /// How many runs of `build` it has recorded, once none is going.
    async fn runs(&self) -> i64 {
        if self.fixture.latest("build").is_some() {
            self.fixture.wait_ended("build").await;
        }
        self.fixture.runs("build")
    }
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
    b.client.select_automation_machine(key_a).await.unwrap();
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

#[tokio::test(flavor = "multi_thread")]
async fn a_move_waits_until_the_old_machines_session_lets_its_issue_go() {
    let (a, b) = (Member::new(BUSY).await, Member::new(DONE).await);
    ready(&a.fixture, &[(1, "One")]);
    ready(&b.fixture, &[(1, "One")]);
    pair(&a.client, &b.client).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    b.client.select_automation_machine(key_a).await.unwrap();
    a.may_start().await;
    a.fixture.run_now("build").await.unwrap();
    let run = a.fixture.wait_ended("build").await;
    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    let report = a
        .fixture
        .view("build")
        .await
        .latest
        .unwrap()
        .pickup
        .unwrap();
    assert_eq!(report.started[0].state, PickedUpState::Started);
    assert_eq!(active(a.daemon.shared(), a.fixture.project).len(), 1);

    b.client.select_automation_machine(key_b).await.unwrap();
    b.fixture.tick(T0 + 30 * MINUTE).await;

    assert!(holds_an_issue(a.daemon.shared()).await);
    let waiting = Held::WaitingFor {
        machines: vec![key_a],
    };
    assert_eq!(b.held().await, Some(waiting.clone()));
    assert_eq!(b.runs().await, 0);

    let unreadable = a.fixture.temp.path().join("gh/issues-o-r.fail");
    ready(&a.fixture, &[]);
    std::fs::write(&unreadable, "HTTP 502").unwrap();
    assert!(holds_an_issue(a.daemon.shared()).await);
    assert_eq!(b.held().await, Some(waiting.clone()));

    std::fs::remove_file(&unreadable).unwrap();
    origin_at(&a.fixture, "", "https://git.example.org/o/r.git");
    gh_answers(&a.fixture, NO_GITHUB_HOST);
    assert!(holds_an_issue(a.daemon.shared()).await);
    assert_eq!(b.held().await, Some(waiting));

    on_github(&a.fixture, "");
    assert!(!holds_an_issue(a.daemon.shared()).await);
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

#[tokio::test(flavor = "multi_thread")]
async fn a_move_waits_for_an_issue_the_picked_links_no_longer_take() {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(linear_with(1));
    let a = Member::with(BUSY, &of_team(), Some(&fake)).await;
    let b = Member::with(DONE, &of_team(), Some(&fake)).await;
    pair(&a.client, &b.client).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    b.client.select_automation_machine(key_a).await.unwrap();
    a.may_start().await;
    a.fixture.run_now("build").await.unwrap();
    a.fixture.wait_ended("build").await;
    assert_eq!(active(a.daemon.shared(), a.fixture.project).len(), 1);

    let elsewhere = [container("team-b")];
    let tracker = LinkTracker::Linear;
    pick(
        a.daemon.shared(),
        a.fixture.project,
        tracker,
        Some(&elsewhere),
        1,
    )
    .await;
    b.client.select_automation_machine(key_b).await.unwrap();

    assert!(holds_an_issue(a.daemon.shared()).await);
    let waiting = Held::WaitingFor {
        machines: vec![key_a],
    };
    assert_eq!(b.held().await, Some(waiting));
    pick(a.daemon.shared(), a.fixture.project, tracker, None, 2).await;
    b.fixture.tick(T0 + 30 * MINUTE).await;
    assert_eq!(b.runs().await, 0);

    fake.seed(linear_with(0));
    assert!(!holds_an_issue(a.daemon.shared()).await);
    runner::ended(a.daemon.shared());
    b.may_start().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_wakes_hears_of_a_pick_from_one_with_a_locked_keyring_first() {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(linear_with(1));
    let a = Member::with(DONE, &of_team(), Some(&fake)).await;
    let b = Member::with(DONE, &of_team(), Some(&fake)).await;
    pair(&a.client, &b.client).await;
    let key_b = b.key().await;
    a.client.select_automation_machine(key_b).await.unwrap();
    b.may_start().await;
    let daemons = [&a.daemon, &b.daemon];
    crate::fleet::tests::quiet(&daemons).await;
    for daemon in daemons {
        crate::fleet::tests::stop_gossip(daemon.shared());
    }
    runner::sleep(b.daemon.shared(), Duration::from_secs(3600));

    let keyring = &a.daemon.shared().integrations.keyring;
    let (_store, _script) = keyring.lock_for_tests();
    let tracker = LinkTracker::Linear;
    pick(a.daemon.shared(), a.fixture.project, tracker, Some(&[]), 1).await;
    crate::fleet::tests::stop_gossip(a.daemon.shared());
    assert_eq!(picked(b.daemon.shared(), b.fixture.project), []);
    b.fixture.tick(T0 + 30 * MINUTE).await;

    assert_eq!(b.runs().await, 1);
    let run = b.fixture.view("build").await.latest.unwrap();
    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(run.pickup.unwrap().started, []);
    assert_eq!(from_issues(&b.fixture), []);
    let links = Some(Vec::new());
    assert_eq!(
        picked(b.daemon.shared(), b.fixture.project),
        [PickedLinks { tracker, links }]
    );
}
