//! Signing out the last Machine of an Account deletes the Account and
//! everything it started (THE-310).

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use concierge_event::tombstone;
use concierge_sync::wire::{MachineToken, PullRequest, Pulled};
use serde_json::json;

use crate::copy_support::{
    ADA, BOB, account_of, created, invited, on_disk, push, renamed, scratch_stored, task, upload,
};
use crate::support::{TestServer, machine};

fn pull(server: &TestServer, token: &MachineToken) -> Pulled {
    server
        .run(server.client().pull(
            token,
            &PullRequest {
                holds: Vec::new(),
                shared_applied: None,
                removed_after: None,
            },
        ))
        .unwrap()
}

fn sign_out(server: &TestServer, token: &MachineToken, n: u128) -> bool {
    server
        .run(server.client().sign_out_machine(token, machine(n)))
        .unwrap()
}

fn is_signed_in(server: &TestServer, token: &MachineToken) -> bool {
    server.run(server.client().account(token)).is_ok()
}

#[test]
fn signing_out_the_last_machine_deletes_the_account_its_events_and_blobs() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let id = task(10);
    let blob = upload(&server, &ada, b"ada's notes");
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            scratch_stored(&server, (1, 2), id, blob),
        ],
    );
    assert!(on_disk(&server, &blob));

    assert!(sign_out(&server, &ada, 1));

    assert!(!is_signed_in(&server, &ada));
    assert!(!on_disk(&server, &blob));
    assert!(!String::from_utf8_lossy(&server.cli(&["accounts", "list"]).stdout).contains(ADA));
    // Signing in again makes a new Account that holds nothing.
    let again = server.machine_token(ADA, machine(1));
    assert_eq!(pull(&server, &again).events, []);
}

#[test]
fn signing_out_one_of_two_machines_deletes_nothing() {
    let server = TestServer::start();
    let first = server.machine_token(ADA, machine(1));
    let second = server.machine_token(ADA, machine(2));
    let blob = upload(&server, &first, b"ada's notes");
    push(
        &server,
        &first,
        vec![
            created(&server, 1, 1, task(10)),
            scratch_stored(&server, (1, 2), task(10), blob),
        ],
    );

    assert!(!sign_out(&server, &second, 2));

    assert!(is_signed_in(&server, &first));
    assert!(on_disk(&server, &blob));
    let third = server.machine_token(ADA, machine(3));
    assert_eq!(pull(&server, &third).events.len(), 2);
}

#[test]
fn the_cli_signing_out_the_last_machine_deletes_the_account_too() {
    let server = TestServer::start();
    let first = server.machine_token(ADA, machine(1));
    let second = server.machine_token(ADA, machine(2));
    let blob = upload(&server, &first, b"ada's notes");
    push(&server, &first, vec![created(&server, 1, 1, task(10))]);

    let one = server.cli(&["machines", "remove", &machine(2).to_string()]);
    assert_eq!(
        String::from_utf8_lossy(&one.stdout).trim(),
        format!("Signed out the Machine {}.", machine(2))
    );
    assert!(is_signed_in(&server, &first));
    assert!(!is_signed_in(&server, &second));

    let last = server.cli(&["machines", "remove", &machine(1).to_string()]);
    assert!(last.status.success());
    assert_eq!(
        String::from_utf8_lossy(&last.stdout).trim(),
        "Signed out the last Machine of ada@example.com; the Account and everything it started is deleted."
    );
    assert!(!is_signed_in(&server, &first));
    assert!(!on_disk(&server, &blob));
    assert!(!String::from_utf8_lossy(&server.cli(&["accounts", "list"]).stdout).contains(ADA));
}

#[test]
fn a_shared_task_the_account_started_is_removed_for_its_collaborator() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(3));
    let (shared, own) = (task(10), task(11));
    let theirs = upload(&server, &bob, b"bob's notes");
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, shared),
            invited(&server, (1, 2), shared, (account_of(&server, &bob), BOB)),
        ],
    );
    push(
        &server,
        &bob,
        vec![
            renamed(&server, 3, 1, shared),
            scratch_stored(&server, (3, 2), shared, theirs),
            created(&server, 3, 3, own),
        ],
    );
    let mut socket = server.connect_push(bob.as_str()).unwrap();

    assert!(sign_out(&server, &ada, 1));

    assert_eq!(
        server.next_push(&mut socket).unwrap(),
        json!({"type": "events"})
    );
    let pulled = pull(&server, &bob);
    assert_eq!(pulled.removed, [shared]);
    assert_eq!(pulled.shared, []);
    assert!(!on_disk(&server, &theirs));
    // Bob's Account and his other Task are untouched.
    assert!(is_signed_in(&server, &bob));
    let fresh = server.machine_token(BOB, machine(5));
    let events = pull(&server, &fresh).events;
    assert!(
        events
            .iter()
            .any(|event| event.task == Some(own) && event.payload != tombstone(own))
    );
    assert!(
        events
            .iter()
            .filter(|event| event.task == Some(shared))
            .all(|event| event.payload == tombstone(shared))
    );
}

#[test]
fn deleting_a_collaborator_account_leaves_the_starters_task_alone() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(3));
    let id = task(10);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, (1, 2), id, (account_of(&server, &bob), BOB)),
        ],
    );
    push(&server, &bob, vec![renamed(&server, 3, 1, id)]);

    assert!(sign_out(&server, &bob, 3));

    assert!(is_signed_in(&server, &ada));
    let fresh = server.machine_token(ADA, machine(2));
    let pulled = pull(&server, &fresh);
    assert_eq!(pulled.removed, []);
    assert!(
        pulled
            .events
            .iter()
            .all(|event| event.payload != tombstone(id))
    );
    assert_eq!(pulled.events.len(), 2);
    // Ada can still remove the Task, and Bob's departure left no one else
    // to hear of it.
    server.run(server.client().remove_task(&ada, id)).unwrap();
    let removed = pull(&server, &fresh);
    assert_eq!(removed.removed, [id]);
}
