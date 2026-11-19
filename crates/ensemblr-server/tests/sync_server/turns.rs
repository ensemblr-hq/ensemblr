//! The lease on each Task's turn (ADR 0077), with the test clock standing
//! in for the 90 seconds. The servers here run no background sweep: a test
//! that expects one asks for it with `sweep_turns`.

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use std::time::Duration;

use ensemblr_sync::wire::{MachineRef, MachineToken, TURN_LEASE, TurnClaim};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::copy_support::{created, push};
use crate::support::{Cli as _, PushSocket, TestServer, assert_none, machine};

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

fn task(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn name(n: u128) -> String {
    format!("machine {}", machine(n))
}

fn claim(server: &TestServer, token: &MachineToken, n: u128) -> TurnClaim {
    server
        .run(server.client().claim_turn(token, task(n)))
        .unwrap()
}

fn renew(server: &TestServer, token: &MachineToken, lease: u64) -> TurnClaim {
    server
        .run(server.client().renew_turn(token, task(1), lease))
        .unwrap()
}

fn release(server: &TestServer, token: &MachineToken, lease: u64) {
    server
        .run(server.client().release_turn(token, task(1), lease))
        .unwrap();
}

fn live(server: &TestServer, token: &MachineToken) -> usize {
    server
        .run(server.client().turns(token))
        .unwrap()
        .turns
        .len()
}

/// The lease of a grant that took the turn from nobody.
fn granted(claim: &TurnClaim) -> u64 {
    match claim {
        TurnClaim::Granted {
            lease,
            lease_seconds: 90,
            cut_off: None,
        } => *lease,
        other => panic!("{other:?}"),
    }
}

/// The lease of a grant that took the turn over from Ada.
fn taken_over_from_ada(claim: &TurnClaim) -> u64 {
    match claim {
        TurnClaim::Granted {
            lease,
            cut_off: Some(old),
            ..
        } if *old
            == (MachineRef {
                id: machine(1),
                name: name(1),
            }) =>
        {
            *lease
        }
        other => panic!("{other:?}"),
    }
}

/// Ada has the turn in Task 1 and Bob, on the same Account, listens.
struct Scene {
    ada: MachineToken,
    bob: MachineToken,
    hears: PushSocket,
    started: Value,
    lease: u64,
}

fn ada_runs_bob_listens(server: &TestServer) -> Scene {
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let mut hears = server.connect_push(bob.as_str()).unwrap();
    let lease = granted(&claim(server, &ada, 1));
    let started = server.next_push(&mut hears).unwrap();
    assert_eq!(started["type"], "turn_started");
    Scene {
        ada,
        bob,
        hears,
        started,
        lease,
    }
}

/// The push that says Ada's turn in Task 1 ended.
fn ended_by_ada(cut_off: bool) -> Value {
    json!({
        "type": "turn_ended",
        "task": task(1).to_string(),
        "machine": machine(1).to_string(),
        "cut_off": cut_off,
    })
}

/// Moves the clock past the lease.
fn run_out(server: &TestServer) {
    server.clock.advance(TURN_LEASE + Duration::from_secs(1));
}

#[test]
fn a_free_turn_is_granted_and_listed() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));

    granted(&claim(&server, &ada, 1));

    let turns = server.run(server.client().turns(&ada)).unwrap().turns;
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].task, task(1));
    assert_eq!(turns[0].machine, machine(1));
    assert_eq!(turns[0].machine_name, name(1));
    assert!(turns[0].since > 0);
}

#[test]
fn every_grant_has_a_lease_of_its_own() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let first = granted(&claim(&server, &ada, 1));
    let second = granted(&claim(&server, &ada, 2));
    release(&server, &ada, first);

    let third = granted(&claim(&server, &ada, 1));

    let mut leases = [first, second, third];
    leases.sort_unstable();
    assert!(
        leases.windows(2).all(|pair| pair[0] < pair[1]),
        "{leases:?}"
    );
}

#[test]
fn a_turn_another_machine_holds_is_taken_and_says_by_whom() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let lease = granted(&claim(&server, &ada, 1));

    let taken = claim(&server, &bob, 1);

    let TurnClaim::Taken { holder } = taken else {
        panic!("{taken:?}");
    };
    assert_eq!((holder.task, holder.machine), (task(1), machine(1)));
    assert_eq!(holder.machine_name, name(1));
    // Bob can't renew a turn he never held, with Ada's lease either.
    assert_eq!(renew(&server, &bob, lease), TurnClaim::Lost);
}

#[test]
fn the_holder_claiming_again_keeps_its_start_time_under_a_new_lease() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let lease = granted(&claim(&server, &ada, 1));
    let since = server.run(server.client().turns(&ada)).unwrap().turns[0].since;
    server.clock.advance(Duration::from_secs(10));

    let again = granted(&claim(&server, &ada, 1));

    assert!(again > lease, "a grant of its own: {again} after {lease}");
    let turns = server.run(server.client().turns(&ada)).unwrap().turns;
    assert_eq!(turns[0].since, since);
}

#[test]
fn renewing_keeps_the_turn_past_the_first_lease() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let lease = granted(&claim(&server, &ada, 1));

    for _ in 0..3 {
        server.clock.advance(Duration::from_secs(60));
        assert_eq!(granted(&renew(&server, &ada, lease)), lease);
        server.sweep_turns();
    }

    // Three minutes on, a minute since the last renewal.
    let taken = claim(&server, &bob, 1);
    assert!(matches!(taken, TurnClaim::Taken { .. }), "{taken:?}");
}

#[test]
fn releasing_frees_the_turn_and_tells_the_other_machines() {
    let server = TestServer::start();
    let mut scene = ada_runs_bob_listens(&server);
    assert_eq!(scene.started["turn"]["task"], task(1).to_string());
    assert_eq!(scene.started["turn"]["machine"], machine(1).to_string());
    assert_eq!(scene.started["turn"]["machine_name"], name(1));

    release(&server, &scene.ada, scene.lease);

    assert_eq!(
        server.next_push(&mut scene.hears),
        Some(ended_by_ada(false))
    );
    let next = granted(&claim(&server, &scene.bob, 1));
    assert_eq!(next, scene.lease + 1, "the next grant, and no cut-off");
}

#[test]
fn releasing_a_turn_another_machine_holds_changes_nothing() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let lease = granted(&claim(&server, &ada, 1));

    release(&server, &bob, lease);
    server
        .run(server.client().release_turn(&bob, task(2), lease))
        .unwrap();

    let turns = server.run(server.client().turns(&bob)).unwrap().turns;
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].machine, machine(1));
}

#[test]
fn a_lease_that_runs_out_is_ended_by_the_sweep_and_the_others_hear_it_was_cut_off() {
    let server = TestServer::start();
    let mut scene = ada_runs_bob_listens(&server);

    server
        .clock
        .advance(TURN_LEASE.checked_sub(Duration::from_secs(1)).unwrap());
    server.sweep_turns();
    assert_eq!(live(&server, &scene.bob), 1);

    server.clock.advance(Duration::from_secs(2));
    server.sweep_turns();
    assert_eq!(server.next_push(&mut scene.hears), Some(ended_by_ada(true)));
    assert_eq!(live(&server, &scene.bob), 0);
}

#[test]
fn a_lease_the_sweep_ended_is_kept_so_the_next_claim_names_who_was_cut_off() {
    let server = TestServer::start();
    let mut scene = ada_runs_bob_listens(&server);
    let cy = server.machine_token(ADA, machine(3));
    let mut cy_hears = server.connect_push(cy.as_str()).unwrap();
    run_out(&server);
    server.sweep_turns();
    assert_eq!(server.next_push(&mut scene.hears), Some(ended_by_ada(true)));
    assert_eq!(server.next_push(&mut cy_hears), Some(ended_by_ada(true)));

    // A second sweep finds nothing new to say.
    server.sweep_turns();
    let claimed = claim(&server, &scene.bob, 1);

    taken_over_from_ada(&claimed);
    // Cy heard the end once: the next thing it hears is Bob's turn starting.
    let started = server.next_push(&mut cy_hears).unwrap();
    assert_eq!(started["type"], "turn_started");
    assert_eq!(started["turn"]["machine"], machine(2).to_string());
}

#[test]
fn an_ended_lease_is_deleted_after_a_day_and_kept_before() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    claim(&server, &ada, 2);
    run_out(&server);
    server.sweep_turns();
    server.clock.advance(Duration::from_hours(25));
    server.sweep_turns();

    claim(&server, &ada, 1);
    run_out(&server);
    server.sweep_turns();
    server.clock.advance(Duration::from_hours(1));
    server.sweep_turns();

    taken_over_from_ada(&claim(&server, &bob, 1));
    granted(&claim(&server, &bob, 2));
}

#[test]
fn the_cut_off_lease_of_a_task_the_server_holds_is_kept_past_a_day() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    push(&server, &ada, vec![created(&server, 1, 1, task(1))]);
    claim(&server, &ada, 1);
    run_out(&server);
    server.sweep_turns();
    server.clock.advance(Duration::from_hours(48));
    server.sweep_turns();

    taken_over_from_ada(&claim(&server, &bob, 1));
}

#[test]
fn another_accounts_events_of_the_task_keep_no_ended_lease_past_a_day() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let ada_too = server.machine_token(ADA, machine(2));
    let bob = server.machine_token(BOB, machine(3));
    push(&server, &bob, vec![created(&server, 3, 1, task(1))]);
    claim(&server, &ada, 1);
    run_out(&server);
    server.sweep_turns();
    server.clock.advance(Duration::from_hours(25));
    server.sweep_turns();

    granted(&claim(&server, &ada_too, 1));
}

#[test]
fn a_claim_before_any_sweep_names_the_machine_and_tells_the_others_once() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let mut ada_hears = server.connect_push(ada.as_str()).unwrap();
    granted(&claim(&server, &ada, 1));
    run_out(&server);

    let claimed = claim(&server, &bob, 1);

    taken_over_from_ada(&claimed);
    // Ada, still connected, hears that its turn was cut off, then that
    // Bob's started.
    assert_eq!(server.next_push(&mut ada_hears), Some(ended_by_ada(true)));
    assert_eq!(
        server.next_push(&mut ada_hears).unwrap()["type"],
        "turn_started"
    );
}

#[test]
fn a_renewal_after_the_lease_ran_out_is_lost_even_if_nobody_took_the_turn() {
    let server = TestServer::start();
    let mut scene = ada_runs_bob_listens(&server);
    run_out(&server);

    // No sweep yet: the renewal finds the lease out, and says so once.
    assert_eq!(renew(&server, &scene.ada, scene.lease), TurnClaim::Lost);
    assert_eq!(server.next_push(&mut scene.hears), Some(ended_by_ada(true)));
    // And it stays lost, with nothing more said.
    assert_eq!(renew(&server, &scene.ada, scene.lease), TurnClaim::Lost);
    server.sweep_turns();
    assert_eq!(live(&server, &scene.bob), 0);
    taken_over_from_ada(&claim(&server, &scene.bob, 1));
}

#[test]
fn a_machine_that_slept_through_its_lease_cant_renew_it_back_after_another_took_and_released_the_turn()
 {
    let server = TestServer::start();
    let scene = ada_runs_bob_listens(&server);
    run_out(&server);
    server.sweep_turns();
    let bobs = claim(&server, &scene.bob, 1);
    release(&server, &scene.bob, taken_over_from_ada(&bobs));

    assert_eq!(renew(&server, &scene.ada, scene.lease), TurnClaim::Lost);
    assert_eq!(live(&server, &scene.bob), 0);
}

#[test]
fn a_machine_that_claims_again_after_losing_the_turn_gets_a_new_lease_and_the_old_one_stays_lost() {
    let server = TestServer::start();
    let scene = ada_runs_bob_listens(&server);
    run_out(&server);
    server.sweep_turns();

    let again = granted(&claim(&server, &scene.ada, 1));

    assert_ne!(again, scene.lease);
    assert_eq!(renew(&server, &scene.ada, scene.lease), TurnClaim::Lost);
    assert_eq!(granted(&renew(&server, &scene.ada, again)), again);
}

#[test]
fn the_expired_holder_releasing_removes_the_lease_without_a_second_push() {
    let server = TestServer::start();
    let mut scene = ada_runs_bob_listens(&server);
    run_out(&server);
    server.sweep_turns();
    assert_eq!(server.next_push(&mut scene.hears), Some(ended_by_ada(true)));

    release(&server, &scene.ada, scene.lease);
    // The row is gone, so the next claim cuts nobody off.
    let cy = server.machine_token(ADA, machine(3));
    granted(&claim(&server, &cy, 1));

    // Bob's next push is Cy's turn starting, not another ending.
    let next = server.next_push(&mut scene.hears).unwrap();
    assert_eq!(next["type"], "turn_started");
    assert_eq!(next["turn"]["machine"], machine(3).to_string());
}

#[test]
fn turns_in_different_tasks_are_held_by_different_machines() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));

    granted(&claim(&server, &ada, 1));
    granted(&claim(&server, &bob, 2));

    assert_eq!(live(&server, &ada), 2);
}

#[test]
fn signing_a_machine_out_ends_its_turns_at_once() {
    let server = TestServer::start();
    let mut scene = ada_runs_bob_listens(&server);

    server
        .run(server.client().sign_out_machine(&scene.bob, machine(1)))
        .unwrap();

    assert_eq!(server.next_push(&mut scene.hears), Some(ended_by_ada(true)));
    assert_eq!(live(&server, &scene.bob), 0);
}

#[test]
fn a_machine_removed_from_the_host_loses_its_turns_at_the_next_sweep() {
    let server = TestServer::start();
    let mut scene = ada_runs_bob_listens(&server);

    let removed = server.cli(&["machines", "remove", &machine(1).to_string()]);
    assert!(removed.status.success(), "{removed:?}");
    assert_eq!(live(&server, &scene.bob), 0);
    server.sweep_turns();

    assert_eq!(server.next_push(&mut scene.hears), Some(ended_by_ada(true)));
    // The turn is free to take, with no lease to wait out, and the claim
    // names the Machine that is gone.
    taken_over_from_ada(&claim(&server, &scene.bob, 1));
}

#[test]
fn another_accounts_turns_are_neither_seen_nor_in_the_way() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    granted(&claim(&server, &ada, 1));

    assert_eq!(live(&server, &bob), 0);
    granted(&claim(&server, &bob, 1));
}

#[test]
fn the_background_sweep_ends_leases_without_being_asked() {
    let server = TestServer::start_with(|config| {
        config.turn_sweep = Some(Duration::from_millis(50));
    });
    let mut scene = ada_runs_bob_listens(&server);

    run_out(&server);

    assert_eq!(server.next_push(&mut scene.hears), Some(ended_by_ada(true)));
    assert_none(&server.run(server.client().turns(&scene.bob)).unwrap().turns);
}

#[test]
fn a_release_from_a_lease_since_replaced_leaves_the_live_one() {
    let server = TestServer::start();
    let mut scene = ada_runs_bob_listens(&server);
    // Ada claims again while her first lease is still out there, as a turn
    // that starts before the last one's release lands does.
    let live_lease = granted(&claim(&server, &scene.ada, 1));
    assert_ne!(live_lease, scene.lease);

    release(&server, &scene.ada, scene.lease);

    assert_eq!(live(&server, &scene.bob), 1);
    assert_eq!(granted(&renew(&server, &scene.ada, live_lease)), live_lease);
    // The lease that is live lets the turn go as it always did.
    release(&server, &scene.ada, live_lease);
    assert_eq!(live(&server, &scene.bob), 0);
    assert_eq!(
        server.next_push(&mut scene.hears),
        Some(ended_by_ada(false))
    );
}
