//! Two daemons of one Fleet, each with its own Project and an automation on,
//! and which of them runs it (ADR 0276).

use std::net::Ipv4Addr;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_client::Client;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::fleet::automations::{Held, Pick};
use ensemblr_core::fleet::{Listen, ListenSetting, MachineKey};
use ensemblr_protocol::{
    AutomationFailure, AutomationHost, AutomationRequest, AutomationResponse, AutomationUpdate,
    RunOutcome, Update,
};

use super::fixture::{Fixture, MINUTE, T0, settings};
use crate::PATIENCE;
use crate::daemon::Daemon;
use crate::fleet::runner;
use crate::hub::tests::{subscriber, updates};

/// A daemon that listens on loopback, and its Project.
struct Machine {
    daemon: Daemon,
    client: Client,
    fixture: Fixture,
}

impl Machine {
    /// A daemon outside any Fleet whose Project declares `nightly`, every
    /// minute, running `command`, turned on.
    async fn new(command: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let daemon = Daemon::start(Fixture::config(temp.path(), false))
            .await
            .unwrap();
        let client = Client::connect(daemon.socket(), "machine-test")
            .await
            .unwrap();
        let setting = ListenSetting {
            mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
            port: Some(0),
        };
        client.fleet_set_listen(setting).await.unwrap();
        let declared = settings(&[("nightly", "1m", command, "10m")]);
        let fixture = Fixture::on(temp, Arc::clone(daemon.shared()), &declared).await;
        fixture.enable_declared("nightly").await;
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

    /// What it knows of who runs automations.
    async fn host(&self) -> AutomationHost {
        self.client.automation_host().await.unwrap()
    }

    /// Waits until it may start automations.
    async fn may_start(&self) {
        until("it never might start", async || {
            runner::ask(self.daemon.shared()).await;
            self.host().await.held.is_none()
        })
        .await;
    }

    /// Waits until it says it isn't the selected one.
    async fn knows_it_isnt_selected(&self) {
        until("it never heard of the move", async || {
            matches!(self.host().await.held, Some(Held::Elsewhere { .. }))
        })
        .await;
    }

    /// How many runs it has recorded.
    fn runs(&self) -> i64 {
        self.fixture.runs("nightly")
    }
}

/// Polls `check` until it holds, for [`PATIENCE`]; panics naming `what`.
async fn until(what: &str, check: impl AsyncFn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !check().await {
        assert!(Instant::now() < deadline, "{what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Both join and each takes the other's list, as an app does.
async fn pair(a: &Machine, b: &Machine) {
    a.client.fleet_join().await.unwrap();
    b.client.fleet_join().await.unwrap();
    let from_a = a.client.fleet_view().await.unwrap().list;
    let from_b = b.client.fleet_view().await.unwrap().list;
    a.client.fleet_merge(from_b).await.unwrap();
    b.client.fleet_merge(from_a).await.unwrap();
}

/// The pick `host` says `key` has to stop for.
fn owed(host: &AutomationHost, key: MachineKey) -> Pick {
    host.stopping
        .iter()
        .find(|stopping| stopping.machine.key == key)
        .unwrap()
        .pick
}

/// A command that runs until `path` exists.
fn until_file(path: &Path) -> String {
    format!("while [ ! -e {} ]; do sleep 0.05; done", path.display())
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_that_was_on_waits_for_a_selection_in_a_fleet_and_fires_outside_one() {
    let machine = Machine::new("true").await;
    machine.fixture.tick(T0 + MINUTE).await;
    machine.fixture.wait_ended("nightly").await;
    assert_eq!(machine.runs(), 1);

    machine.client.fleet_join().await.unwrap();
    machine.fixture.tick(T0 + 3 * MINUTE).await;
    let refused = machine.fixture.run_now("nightly").await.unwrap_err();

    assert_eq!(machine.runs(), 1);
    assert!(matches!(
        refused,
        AutomationFailure::Held {
            held: Held::NoSelection,
            ..
        }
    ));
    let host = machine.host().await;
    assert!(host.fleet && host.needs_selection, "{host:?}");
    assert_eq!(host.selected, None);

    let key = machine.key().await;
    let host = machine.client.select_automation_machine(key).await.unwrap();
    assert_eq!(host.selected.unwrap().key, key);
    assert!(!host.needs_selection);
    machine.fixture.tick(T0 + 3 * MINUTE).await;
    assert_eq!(machine.runs(), 2, "what was overdue fires once");
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_move_the_new_machine_waits_until_the_old_ones_command_has_ended() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("end");
    let (a, b) = (
        Machine::new(&until_file(&flag)).await,
        Machine::new("true").await,
    );
    pair(&a, &b).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    a.client.select_automation_machine(key_a).await.unwrap();
    a.may_start().await;
    a.fixture.tick(T0 + MINUTE).await;
    until("a's command never started", async || {
        a.fixture
            .latest("nightly")
            .is_some_and(|run| run.outcome == RunOutcome::Running)
            && a.fixture.rows("automation_groups") == 1
    })
    .await;

    b.client.select_automation_machine(key_b).await.unwrap();
    a.knows_it_isnt_selected().await;
    a.fixture.tick(T0 + 3 * MINUTE).await;
    b.fixture.tick(T0 + 3 * MINUTE).await;
    let refused = b.fixture.run_now("nightly").await.unwrap_err();

    assert_eq!((a.runs(), b.runs()), (1, 0));
    let AutomationFailure::Held { held, stopping, .. } = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(
        held,
        Held::WaitingFor {
            machines: vec![key_a]
        }
    );
    assert_eq!(stopping[0].key, key_a);

    std::fs::write(&flag, "").unwrap();
    assert_eq!(
        a.fixture.wait_ended("nightly").await.outcome,
        RunOutcome::Succeeded
    );
    b.may_start().await;
    b.fixture.tick(T0 + 3 * MINUTE).await;
    a.fixture.tick(T0 + 5 * MINUTE).await;
    assert_eq!((a.runs(), b.runs()), (1, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_cancels_a_run_that_has_no_process_yet() {
    let (a, b) = (Machine::new("touch ran").await, Machine::new("true").await);
    pair(&a, &b).await;
    a.client
        .select_automation_machine(a.key().await)
        .await
        .unwrap();
    a.may_start().await;
    let _preparing = a.daemon.shared().automations.hold_preparation();
    a.fixture.tick(T0 + MINUTE).await;
    assert_eq!(a.runs(), 1);

    b.client
        .select_automation_machine(b.key().await)
        .await
        .unwrap();

    assert_eq!(
        a.fixture.wait_ended("nightly").await.outcome,
        RunOutcome::Cancelled
    );
    b.may_start().await;
    assert!(!a.fixture.checkout().join("ran").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_given_up_machine_that_returns_asks_first_and_fires_nothing() {
    let (a, b) = (Machine::new("true").await, Machine::new("true").await);
    pair(&a, &b).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    b.client.select_automation_machine(key_a).await.unwrap();
    a.may_start().await;
    crate::fleet::stop(a.daemon.shared(), PATIENCE).await;

    let host = b.client.select_automation_machine(key_b).await.unwrap();
    b.fixture.tick(T0 + MINUTE).await;
    assert_eq!(b.runs(), 0);
    let pick = owed(&host, key_a);
    let stale = Pick {
        revision: pick.revision + 1,
        ..pick
    };
    b.client
        .give_up_automation_machine(key_a, stale)
        .await
        .unwrap_err();
    let host = b
        .client
        .give_up_automation_machine(key_a, pick)
        .await
        .unwrap();
    assert_eq!(host.stopping, []);
    b.may_start().await;
    b.fixture.tick(T0 + MINUTE).await;
    assert_eq!(b.runs(), 1);

    runner::sleep(a.daemon.shared(), Duration::from_secs(60));
    a.fixture.tick(T0 + MINUTE).await;

    assert_eq!(a.runs(), 0);
    assert_eq!(
        a.host().await.held,
        Some(Held::Elsewhere { machine: key_b })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_learns_it_was_removed_fires_again_only_once_turned_on_there() {
    let (a, b) = (Machine::new("true").await, Machine::new("true").await);
    pair(&a, &b).await;
    let key_a = a.key().await;
    a.client.select_automation_machine(key_a).await.unwrap();
    a.may_start().await;

    b.client.fleet_remove(key_a).await.unwrap();
    until("a never left", async || !a.host().await.fleet).await;
    a.fixture.tick(T0 + MINUTE).await;

    assert_eq!(a.fixture.rows("automation_enabled"), 0);
    assert_eq!(a.runs(), 0);
    assert_eq!(b.host().await.held, Some(Held::NoSelection));

    a.fixture.enable_declared("nightly").await;
    a.fixture.tick(T0 + 3 * MINUTE).await;
    assert_eq!(a.runs(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_on_that_outlasts_a_leave_is_refused() {
    let machine = Machine::new("true").await;
    machine.client.fleet_join().await.unwrap();
    let gate = machine
        .daemon
        .shared()
        .automations
        .gate(machine.fixture.project);
    let held = gate.lock().await;
    let mut enabling = pin!(machine.fixture.enable("nightly", "true"));
    tokio::select! {
        biased;
        _ = &mut enabling => panic!("it didn't wait for the gate"),
        () = std::future::ready(()) => {}
    }

    machine
        .client
        .fleet_remove(machine.key().await)
        .await
        .unwrap();
    drop(held);

    assert!(matches!(
        enabling.await.unwrap_err(),
        AutomationFailure::Held { .. }
    ));
    assert_eq!(machine.fixture.rows("automation_enabled"), 0);
}

#[tokio::test]
async fn the_limit_is_kept_answered_and_pushed() {
    let fixture = Fixture::new("").await;
    let (subscription, mut received) = subscriber(1, 1, 16);
    fixture.shared.live.hub.subscribe_summaries(subscription);
    let limit = PickupLimit::new(3);

    let answer = fixture
        .request(AutomationRequest::SetLimit { limit })
        .await
        .unwrap();
    fixture.shared.live.hub.flush();

    let AutomationResponse::Host(host) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(host.limit, limit);
    assert!(!host.fleet && host.held.is_none() && !host.needs_selection);
    assert!(updates(&mut received).into_iter().any(
        |update| matches!(update, Update::Automation(AutomationUpdate::Host(told)) if told == host)
    ));
}
