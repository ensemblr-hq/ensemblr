//! Two daemons of one Fleet, each with its own Project and an automation on,
//! and which of them runs it (ADR 0276).

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use ensemblr_secrets::Secret;
use tempfile::TempDir;

use ensemblr_client::Client;
use ensemblr_core::ProjectId;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::fleet::{Listen, ListenSetting, MachineKey};
use ensemblr_protocol::GiveUpScope;
use ensemblr_protocol::{
    AutomationFailure, AutomationHost, AutomationRequest, AutomationResponse, AutomationUpdate,
    RunOutcome, Update,
};

use super::fixture::{Fixture, MINUTE, T0, name, pair, settings};
use super::pickup::PICKUP;
use crate::PATIENCE;
use crate::daemon::Daemon;
use crate::fleet::{held_key, restore_key, runner};
use crate::hub::tests::{subscriber, updates};

/// A daemon that listens on loopback, and its Project.
pub(super) struct Machine {
    pub(super) daemon: Daemon,
    pub(super) client: Client,
    pub(super) fixture: Fixture,
}

impl Machine {
    /// A daemon outside any Fleet whose Project declares `nightly`, every
    /// minute, running `command`, turned on.
    pub(super) async fn new(command: &str) -> Self {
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

    /// Has this Machine listen on the port it has now, which one started again
    /// then keeps.
    pub(super) async fn keep_port(&self) {
        let port = self.client.fleet_view().await.unwrap().me.unwrap().port;
        let setting = ListenSetting {
            mode: Listen::Addresses(vec![Ipv4Addr::LOCALHOST.into()]),
            port: Some(port),
        };
        self.client.fleet_set_listen(setting).await.unwrap();
    }

    /// Shuts this Machine's daemon down and waits until it let go of its store.
    pub(super) async fn shut_down(self) -> Down {
        let Self {
            daemon,
            client,
            mut fixture,
        } = self;
        let key = held_key(daemon.shared()).await;
        let project = fixture.project;
        let temp = std::mem::replace(&mut fixture.temp, tempfile::tempdir().unwrap());
        let left = Arc::downgrade(daemon.shared());
        drop((client, fixture));
        daemon.shutdown().await;
        until("the daemon never let go of its store", async || {
            left.strong_count() == 0
        })
        .await;
        Down { temp, project, key }
    }

    /// This Machine's key.
    pub(super) async fn key(&self) -> MachineKey {
        self.client.fleet_view().await.unwrap().me.unwrap().key
    }

    /// What it knows of who runs automations.
    pub(super) async fn host(&self) -> AutomationHost {
        self.client.automation_host().await.unwrap()
    }

    /// Waits until it may start automations.
    pub(super) async fn may_start(&self) {
        until("it never might start", async || {
            runner::ask(self.daemon.shared()).await;
            self.host().await.held.is_none()
        })
        .await;
    }

    /// Waits until it says it isn't the selected one.
    pub(super) async fn knows_it_isnt_selected(&self) {
        until("it never heard of the move", async || {
            matches!(self.host().await.held, Some(Held::Elsewhere { .. }))
        })
        .await;
    }

    /// How many runs it has recorded.
    pub(super) fn runs(&self) -> i64 {
        self.fixture.runs("nightly")
    }
}

/// A [`Machine`] whose daemon is shut down.
pub(super) struct Down {
    temp: TempDir,
    project: ProjectId,
    key: Option<Secret>,
}

impl Down {
    /// Starts its daemon again over the same files, with the Fleet key the OS
    /// keyring would have kept and the clock at [`T0`].
    pub(super) async fn start(self) -> Machine {
        let Self { temp, project, key } = self;
        let daemon = Daemon::start(Fixture::config(temp.path(), false))
            .await
            .unwrap();
        if let Some(key) = key {
            restore_key(daemon.shared(), &key).await;
        }
        let clock = Arc::new(AtomicI64::new(T0));
        let driven = Arc::clone(&clock);
        daemon
            .shared()
            .automations
            .set_clock(move || driven.load(Ordering::SeqCst));
        let client = Client::connect(daemon.socket(), "machine-test")
            .await
            .unwrap();
        let fixture = Fixture {
            temp,
            shared: Arc::clone(daemon.shared()),
            project,
            clock,
        };
        Machine {
            daemon,
            client,
            fixture,
        }
    }
}

/// Polls `check` until it holds, for [`PATIENCE`]; panics naming `what`.
pub(super) async fn until(what: &str, check: impl AsyncFn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !check().await {
        assert!(Instant::now() < deadline, "{what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Returns the exact confirmation scopes `host` displayed for `key`.
fn owed(host: &AutomationHost, key: MachineKey) -> Vec<GiveUpScope> {
    host.give_up
        .iter()
        .find(|entry| entry.machine.key == key)
        .unwrap()
        .scopes
        .clone()
}

/// A command that runs until `path` exists.
pub(super) fn until_file(path: &Path) -> String {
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
    let host = machine
        .client
        .select_automation_repositories(Vec::new(), Some(key), None)
        .await
        .unwrap();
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
    pair(&a.client, &b.client).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    a.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;
    a.fixture.tick(T0 + MINUTE).await;
    until("a's command never started", async || {
        a.fixture
            .latest("nightly")
            .is_some_and(|run| run.outcome == RunOutcome::Running)
            && a.fixture.rows("automation_groups") == 1
    })
    .await;

    b.client
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();
    a.knows_it_isnt_selected().await;
    a.fixture.tick(T0 + 3 * MINUTE).await;
    b.fixture.tick(T0 + 3 * MINUTE).await;
    let refused = b.fixture.run_now("nightly").await.unwrap_err();

    assert_eq!((a.runs(), b.runs()), (1, 0));
    let AutomationFailure::Held { held, machines, .. } = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(
        held,
        Held::WaitingFor {
            machines: vec![key_a]
        }
    );
    assert_eq!(machines[0].key, key_a);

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
    pair(&a.client, &b.client).await;
    a.client
        .select_automation_repositories(Vec::new(), Some(a.key().await), None)
        .await
        .unwrap();
    a.may_start().await;
    let _preparing = a.daemon.shared().automations.hold_preparation();
    a.fixture.tick(T0 + MINUTE).await;
    assert_eq!(a.runs(), 1);

    b.client
        .select_automation_repositories(Vec::new(), Some(b.key().await), None)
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
    pair(&a.client, &b.client).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    b.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
    a.may_start().await;
    crate::fleet::tests::quiet(&[&a.daemon, &b.daemon]).await;
    crate::fleet::stop(a.daemon.shared(), PATIENCE).await;

    let host = b
        .client
        .select_automation_repositories(Vec::new(), Some(key_b), None)
        .await
        .unwrap();
    b.fixture.tick(T0 + MINUTE).await;
    assert_eq!(b.runs(), 0);
    let pick = owed(&host, key_a);
    let stale = pick
        .iter()
        .map(|scope| GiveUpScope {
            newest: ensemblr_core::fleet::automations::Pick {
                revision: scope.newest.revision + 1,
                ..scope.newest
            },
            ..scope.clone()
        })
        .collect();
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
    runner::up_for(b.daemon.shared(), Duration::from_secs(60));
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
    pair(&a.client, &b.client).await;
    let key_a = a.key().await;
    a.client
        .select_automation_repositories(Vec::new(), Some(key_a), None)
        .await
        .unwrap();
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
async fn a_turn_on_that_outlasts_a_join_or_a_leave_is_refused_for_what_it_was() {
    let machine = Machine::new("true").await;
    machine
        .fixture
        .request(AutomationRequest::Disable {
            project: machine.fixture.project,
            automation: name("nightly"),
        })
        .await
        .unwrap();
    for leaves in [false, true] {
        let refused = turn_on_meanwhile(&machine, async || {
            if leaves {
                let key = machine.key().await;
                machine.client.fleet_remove(key).await.unwrap();
            } else {
                machine.client.fleet_join().await.unwrap();
            }
        })
        .await;

        if leaves {
            assert!(
                matches!(
                    refused,
                    AutomationFailure::Held {
                        held: Held::Leaving,
                        ..
                    }
                ),
                "{refused:?}"
            );
        } else {
            assert_eq!(refused, AutomationFailure::SelectionChanged);
        }
        assert_eq!(machine.fixture.rows("automation_enabled"), 0);
    }
}

/// Turns `nightly` on at `machine` and lets `change` happen before it is
/// written.
///
/// # Returns
///
/// Why it was refused.
async fn turn_on_meanwhile(machine: &Machine, change: impl AsyncFn()) -> AutomationFailure {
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

    change().await;
    drop(held);

    enabling.await.unwrap_err()
}

#[tokio::test]
async fn the_limit_is_kept_answered_and_pushed() {
    let fixture = Fixture::new(PICKUP).await;
    let second = fixture.add_project("2", PICKUP).await;
    for project in [fixture.project, second] {
        fixture
            .request(AutomationRequest::Refresh { project })
            .await
            .unwrap();
    }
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
    let told = updates(&mut received);
    assert!(told.iter().any(
        |update| matches!(update, Update::Automation(AutomationUpdate::Host(told)) if *told == host)
    ));
    let both = |limit| BTreeMap::from([(fixture.project, limit), (second, limit)]);
    assert_eq!(in_force(told), both(limit.unwrap()));

    fixture
        .request(AutomationRequest::SetLimit { limit: None })
        .await
        .unwrap();
    fixture.shared.live.hub.flush();
    assert_eq!(in_force(updates(&mut received)), both(PickupLimit::DEFAULT));
}

/// The limit each Project's pickup works by, as `updates` told it last.
fn in_force(updates: Vec<Update>) -> BTreeMap<ProjectId, PickupLimit> {
    updates
        .into_iter()
        .filter_map(|update| match update {
            Update::Automation(AutomationUpdate::Changed(list)) => {
                let limit = list.automations.first()?.pickup.as_ref()?.limit;
                Some((list.project, limit))
            }
            _ => None,
        })
        .collect()
}
