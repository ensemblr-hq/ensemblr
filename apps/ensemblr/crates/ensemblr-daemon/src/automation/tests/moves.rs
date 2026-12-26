//! The moments at which a move, a leave or an upgrade meets a tick or a start
//! that is already under way (ADR 0276). Each is held where it matters, by the
//! Project's gate or a pause, while the Fleet's list changes under it.

use std::future::ready;
use std::os::unix::process::CommandExt as _;
use std::pin::pin;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use ensemblr_client::Client;
use ensemblr_core::automation::interval::Cause;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::{Held, select, stopped};
use ensemblr_core::fleet::{FleetMember, MachineKey};
use ensemblr_core::{EnvironmentId, ProjectId};
use ensemblr_protocol::{AutomationFailure, RunOutcome};
use tokio::sync::Mutex;
use tokio::time::timeout;

use super::engine::without_verified_settings;
use super::fixture::{Fixture, MINUTE, T0, pair};
use super::machine::{Machine, until, until_file};
use crate::PATIENCE;
use crate::daemon::Daemon;
use crate::fleet::{held_key, restore_key, runner};

/// A member nobody can reach.
const FAR_AWAY: MachineKey = MachineKey([9; 32]);

/// Puts `machine` in a Fleet with [`FAR_AWAY`], selects it there and waits until
/// it may start automations.
///
/// # Returns
///
/// Its key.
async fn select_beside_another(machine: &Machine) -> MachineKey {
    let me = machine.client.fleet_join().await.unwrap();
    let other = FleetMember {
        key: FAR_AWAY,
        environment: EnvironmentId::from_uuid(uuid::Uuid::now_v7()),
        name: "far away".to_owned(),
        addresses: Vec::new(),
        ..me.clone()
    };
    let mut list = machine.client.fleet_view().await.unwrap().list;
    list.members.insert(other.key, other);
    runner::up_for(machine.daemon.shared(), Duration::from_secs(60));
    machine
        .client
        .fleet_merge(select(&list, me.key, me.key))
        .await
        .unwrap();
    machine.may_start().await;
    me.key
}

/// Has `machine` hear that [`FAR_AWAY`] was selected.
async fn move_away(machine: &Machine) {
    let list = machine.client.fleet_view().await.unwrap().list;
    machine
        .client
        .fleet_merge(select(&list, FAR_AWAY, FAR_AWAY))
        .await
        .unwrap();
}

/// Has `machine`, whose key is `me`, hear that [`FAR_AWAY`] stopped and that it
/// is selected again.
async fn move_back(machine: &Machine, me: MachineKey) {
    let list = machine.client.fleet_view().await.unwrap().list;
    let pick = list.automations.get(FAR_AWAY).unwrap().picked;
    machine
        .client
        .fleet_merge(select(&stopped(&list, FAR_AWAY, pick), me, me))
        .await
        .unwrap();
}

/// Waits until someone else holds a reference to `gate`, which the engine keeps
/// one of and the test another: it waits for the gate the test locked.
async fn wanted(gate: &Arc<Mutex<()>>) {
    until("nobody ever wanted the gate", async || {
        Arc::strong_count(gate) > 2
    })
    .await;
}

/// When `nightly` last fired on `machine`.
async fn last_fired(machine: &Machine) -> Option<i64> {
    machine.fixture.view("nightly").await.last_fired_at
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tick_skipped_after_a_move_uses_nothing_up() {
    let flags = tempfile::tempdir().unwrap();
    let flag = flags.path().join("end");
    let a = Machine::new(&until_file(&flag)).await;
    let me = select_beside_another(&a).await;
    a.fixture.tick(T0 + MINUTE).await;
    until("its command never started", async || {
        a.fixture
            .latest("nightly")
            .is_some_and(|run| run.outcome == RunOutcome::Running)
            && a.fixture.rows("automation_groups") == 1
    })
    .await;
    let gate = a.daemon.shared().automations.gate(a.fixture.project);
    let held = gate.lock().await;
    let mut ticking = pin!(a.fixture.tick(T0 + 3 * MINUTE));
    tokio::select! {
        () = &mut ticking => panic!("it didn't wait for the gate"),
        () = wanted(&gate) => {}
    }

    move_away(&a).await;
    drop(held);
    ticking.await;

    assert_eq!(last_fired(&a).await, Some(T0 + MINUTE));

    std::fs::write(&flag, "").unwrap();
    a.fixture.wait_ended("nightly").await;
    move_back(&a, me).await;
    a.may_start().await;
    for _ in 0..2 {
        a.fixture.tick(T0 + 3 * MINUTE).await;
        a.fixture.wait_ended("nightly").await;
        assert_eq!(a.runs(), 2, "what was overdue fires once");
    }
    assert_eq!(last_fired(&a).await, Some(T0 + 3 * MINUTE));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recovery_that_waited_behind_a_move_fetches_nothing() {
    let a = Machine::new("true").await;
    select_beside_another(&a).await;
    without_verified_settings(&a.fixture);
    let automations = &a.daemon.shared().automations;
    let gate = automations.gate(a.fixture.project);
    let held = gate.lock().await;
    let mut ticking = pin!(a.fixture.tick(T0 + MINUTE));
    tokio::select! {
        () = &mut ticking => panic!("it didn't wait for the gate"),
        () = wanted(&gate) => {}
    }

    move_away(&a).await;
    drop(held);
    ticking.await;

    assert!(
        automations.recovery_due(a.fixture.project, Duration::from_mins(5)),
        "it fetched on a Machine that starts nothing"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fetch_that_fails_after_a_move_records_nothing() {
    let a = Machine::new("true").await;
    select_beside_another(&a).await;
    let (fetching, fail) = a.fixture.block_remote();
    let mut ticking = pin!(a.fixture.tick(T0 + MINUTE));
    tokio::select! {
        () = &mut ticking => panic!("it didn't fetch"),
        () = until("it never fetched", async || fetching.exists()) => {}
    }

    move_away(&a).await;
    std::fs::write(&fail, "").unwrap();
    ticking.await;

    assert_eq!(a.runs(), 0);
    assert_eq!(last_fired(&a).await, None);
    assert_eq!(a.fixture.rows("automation_state"), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_move_lands_between_the_last_check_and_the_watcher() {
    let a = Machine::new("true").await;
    let shared = a.daemon.shared();
    let pause = shared.automations.hold_launch();
    a.fixture.tick(T0 + MINUTE).await;
    timeout(PATIENCE, pause.reached.notified()).await.unwrap();

    let gate = shared.automations.gate(a.fixture.project);
    assert!(gate.try_lock().is_err(), "a disable could land");
    let mut changing = pin!(runner::still(shared, runner::membership(shared)));
    tokio::select! {
        biased;
        _ = &mut changing => panic!("a move could land"),
        () = ready(()) => {}
    }
    pause.resume.notify_one();

    assert!(changing.await.is_some());
    assert_eq!(
        a.fixture.wait_ended("nightly").await.outcome,
        RunOutcome::Succeeded
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_selected_again_while_it_was_being_cancelled_goes_on() {
    let a = Machine::new("true").await;
    let me = select_beside_another(&a).await;
    let shared = a.daemon.shared();
    let preparing = shared.automations.hold_preparation();
    a.fixture.tick(T0 + MINUTE).await;
    let gate = shared.automations.gate(a.fixture.project);
    let held = gate.lock().await;

    move_away(&a).await;
    wanted(&gate).await;
    move_back(&a, me).await;
    drop(held);
    preparing.notify_one();

    let run = a.fixture.wait_ended("nightly").await;
    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(a.runs(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_whose_machine_changed_names_the_new_one_in_its_record() {
    let a = Machine::new("true").await;
    select_beside_another(&a).await;
    let shared = a.daemon.shared();
    let preparing = shared.automations.hold_preparation();
    a.fixture.tick(T0 + MINUTE).await;
    crate::fleet::stop(shared, PATIENCE).await;

    move_away(&a).await;
    preparing.notify_one();

    let run = a.fixture.wait_ended("nightly").await;
    assert_eq!(run.outcome, RunOutcome::Cancelled);
    let reason = run.reason.unwrap();
    assert!(reason.contains("run on far away now"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_leaves_fires_again_only_once_turned_on_there() {
    let a = Machine::new("true").await;
    let me = select_beside_another(&a).await;

    a.client.fleet_remove(me).await.unwrap();
    a.fixture.tick(T0 + MINUTE).await;

    assert_eq!((a.runs(), a.fixture.rows("automation_enabled")), (0, 0));

    a.fixture.enable_declared("nightly").await;
    a.fixture.tick(T0 + 3 * MINUTE).await;
    assert_eq!(a.runs(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_waits_for_a_command_of_a_daemon_that_linked_no_groups_to_runs() {
    let (a, b) = (Machine::new("true").await, Machine::new("true").await);
    pair(&a.client, &b.client).await;
    let (key_a, key_b) = (a.key().await, b.key().await);
    let shared = a.daemon.shared();
    let mut old = Command::new("sleep")
        .arg("600")
        .process_group(0)
        .spawn()
        .unwrap();
    std::mem::forget(crate::leftovers::ledger(shared).started(old.id()));
    shared
        .state
        .store()
        .local(|sql| Ok(crate::leftovers::link_unknown(sql)?))
        .unwrap();
    a.client.select_automation_machine(key_a).await.unwrap();
    until("a never might be selected", async || {
        runner::ask(shared).await;
        a.host().await.held.is_none()
    })
    .await;

    assert!(matches!(
        a.fixture.run_now("nightly").await.unwrap_err(),
        AutomationFailure::Busy { .. }
    ));
    b.client.select_automation_machine(key_b).await.unwrap();
    a.knows_it_isnt_selected().await;
    runner::ended(shared);
    b.fixture.tick(T0 + MINUTE).await;
    assert_eq!(b.runs(), 0);
    assert_eq!(
        b.host().await.held,
        Some(Held::WaitingFor {
            machines: vec![key_a]
        })
    );

    old.kill().unwrap();
    old.wait().unwrap();
    until("b waits though the old command is gone", async || {
        runner::ended(shared);
        runner::ask(b.daemon.shared()).await;
        b.host().await.held.is_none()
    })
    .await;
}

/// `machine` once its daemon was replaced by one that finds what the release
/// before wrote: an approval with that release's fingerprint of `true`, and no
/// Machine's duty. A Machine in a Fleet keeps its key, as the OS keyring does.
async fn upgraded(machine: Machine) -> Machine {
    let Machine {
        daemon,
        client,
        mut fixture,
    } = machine;
    let key = held_key(daemon.shared()).await;
    daemon
        .shared()
        .state
        .store()
        .local(|sql| {
            Ok(sql.execute_batch(
                "DELETE FROM fleet_automations;
                 UPDATE automation_enabled SET fingerprint =
                     x'b5bea41b6c623f7c09f1bf24dcae58ebab3c0cdd90ad966bc43a45b44867e12b';",
            )?)
        })
        .unwrap();
    let project: ProjectId = fixture.project;
    let temp = std::mem::replace(&mut fixture.temp, tempfile::tempdir().unwrap());
    let left = Arc::downgrade(daemon.shared());
    drop((client, fixture));
    daemon.shutdown().await;
    until("the first daemon never let go of its store", async || {
        left.strong_count() == 0
    })
    .await;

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

#[tokio::test(flavor = "multi_thread")]
async fn after_the_upgrade_a_fleet_waits_for_a_selection_and_keeps_its_approvals() {
    let machine = Machine::new("true").await;
    machine.client.fleet_join().await.unwrap();
    let machine = upgraded(machine).await;

    machine.fixture.tick(T0 + MINUTE).await;

    let host = machine.host().await;
    assert!(host.fleet && host.needs_selection, "{host:?}");
    assert_eq!(host.held, Some(Held::NoSelection));
    assert_eq!(machine.runs(), 0);

    let key = machine.key().await;
    machine.client.select_automation_machine(key).await.unwrap();
    machine.may_start().await;
    machine.fixture.tick(T0 + 2 * MINUTE).await;
    machine.fixture.wait_ended("nightly").await;
    assert_eq!(machine.runs(), 1);
    assert_eq!(
        machine.fixture.view("nightly").await.state,
        AutomationState::On
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn after_the_upgrade_a_machine_outside_a_fleet_fires_as_before() {
    let machine = upgraded(Machine::new("true").await).await;

    machine.fixture.tick(T0 + 5 * MINUTE).await;

    let run = machine.fixture.wait_ended("nightly").await;
    assert_eq!(
        (run.cause, run.outcome),
        (Cause::CatchUp, RunOutcome::Succeeded)
    );
    assert_eq!(machine.runs(), 1);
    assert!(!machine.host().await.fleet);
}
