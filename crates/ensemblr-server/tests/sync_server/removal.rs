//! Removing a Task from the server for good (ADR 0079, 0095).

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use ensemblr_server::ByteSize;
use ensemblr_sync::wire::{ErrorKind, Held, MachineToken, PullRequest, Pulled};
use serde_json::json;
use uuid::Uuid;

use crate::copy_support::{
    ADA, BOB, account_of, copy_of, created, file, invited, on_disk, publish, push, renamed,
    scratch_stored, task, upload,
};
use crate::support::{TestServer, assert_none, machine};

fn pull(
    server: &TestServer,
    token: &MachineToken,
    removed_after: Option<u64>,
    holds: &[Held],
) -> Pulled {
    server
        .run(server.client().pull(
            token,
            &PullRequest {
                holds: holds.to_vec(),
                shared_applied: None,
                removed_after,
            },
        ))
        .unwrap()
}

fn remove(server: &TestServer, token: &MachineToken, id: Uuid) -> Result<(), ErrorKind> {
    server
        .run(server.client().remove_task(token, id))
        .map_err(|error| error.kind().unwrap())
}

/// A Task shared by Ada's Machines 1 and 2 with Bob's Machine 3, with a
/// blob in each Account's Scratch and a Published copy of Ada's.
struct Shared {
    server: TestServer,
    ada: MachineToken,
    ada_b: MachineToken,
    bob: MachineToken,
    id: Uuid,
    blobs: [ensemblr_event::BlobHash; 2],
}

fn shared() -> Shared {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let ada_b = server.machine_token(ADA, machine(2));
    let bob = server.machine_token(BOB, machine(3));
    let id = task(10);
    let (mine, theirs) = (
        upload(&server, &ada, b"ada's notes"),
        upload(&server, &bob, b"bob's notes"),
    );
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, (1, 2), id, (account_of(&server, &bob), BOB)),
            scratch_stored(&server, (1, 3), id, mine),
        ],
    );
    push(&server, &ada_b, vec![renamed(&server, 2, 1, id)]);
    push(
        &server,
        &bob,
        vec![
            renamed(&server, 3, 1, id),
            scratch_stored(&server, (3, 2), id, theirs),
        ],
    );
    publish(
        &server,
        &ada,
        &copy_of(
            id,
            "Hello",
            vec![file("notes.md", b"ada's notes", Some(mine))],
        ),
    );
    Shared {
        server,
        ada,
        ada_b,
        bob,
        id,
        blobs: [mine, theirs],
    }
}

#[test]
fn removing_a_task_leaves_only_tombstones_and_no_blobs_or_copies() {
    let Shared {
        server,
        ada,
        ada_b,
        bob,
        id,
        blobs,
    } = shared();
    let page = {
        let listed = server
            .run(server.client().published_copies(&ada, id))
            .unwrap();
        format!("/p/{}", listed.copies[0].id)
    };
    assert_eq!(server.web_get(&page, None).status, 200);
    let mut socket = server.connect_push(ada_b.as_str()).unwrap();
    let other = task(11);
    push(&server, &ada, vec![created(&server, 1, 4, other)]);
    assert_eq!(
        server.next_push(&mut socket).unwrap(),
        json!({"type": "events"})
    );

    remove(&server, &ada, id).unwrap();

    assert_eq!(
        server.next_push(&mut socket).unwrap(),
        json!({"type": "events"})
    );
    assert!(blobs.iter().all(|blob| !on_disk(&server, blob)));
    assert_eq!(server.web_get(&page, None).status, 404);
    let listed = server
        .run(server.client().published_copies(&ada, id))
        .unwrap();
    assert_eq!(listed.copies, []);
    // A Machine that signs in now gets the tombstones, numbered as the
    // originals were, and the Task's neighbour untouched.
    let fresh = server.machine_token(ADA, machine(4));
    let pulled = pull(&server, &fresh, None, &[]);
    let mut seen: Vec<_> = pulled
        .events
        .iter()
        .map(|event| {
            (
                event.machine.to_string(),
                event.sequence,
                event.tombstone && event.payload.is_empty(),
            )
        })
        .collect();
    seen.sort();
    let mut expected = vec![
        (machine(1).to_string(), 1, true),
        (machine(1).to_string(), 2, true),
        (machine(1).to_string(), 3, true),
        (machine(1).to_string(), 4, false),
        (machine(2).to_string(), 1, true),
    ];
    expected.sort();
    assert_eq!(seen, expected);
    assert!(pulled.events.iter().all(|event| event.task.is_some()));
    // The Collaborator's own events are tombstones too, and sharing is over.
    assert_eq!(pull(&server, &bob, None, &[]).shared, []);
    let behind = server.machine_token(BOB, machine(5));
    assert_eq!(pull(&server, &behind, None, &[]).events.len(), 2);
    assert!(
        pull(&server, &behind, None, &[])
            .events
            .iter()
            .all(|event| event.tombstone && event.payload.is_empty())
    );
}

#[test]
fn every_machine_hears_of_a_removal_once_and_a_later_pull_lists_nothing() {
    let Shared {
        server,
        ada,
        ada_b,
        bob,
        id,
        ..
    } = shared();
    remove(&server, &ada, id).unwrap();

    for token in [&ada_b, &bob, &ada] {
        let first = pull(&server, token, None, &[]);
        assert_eq!(first.removed, [id]);
        let through = first.removed_through.unwrap();
        let again = pull(&server, token, Some(through), &[]);
        assert_none(&again.removed);
        assert_eq!(again.removed_through, None);
    }
    // A Machine that signs in later hears of it too.
    let late = server.machine_token(ADA, machine(6));
    assert_eq!(pull(&server, &late, None, &[]).removed, [id]);
    // Removing it again changes nothing for them.
    remove(&server, &ada, id).unwrap();
    let late_again = pull(&server, &late, None, &[]);
    assert_eq!(late_again.removed, [id]);
}

#[test]
fn a_machine_that_was_offline_cannot_bring_the_task_back() {
    let Shared {
        server,
        ada,
        ada_b,
        id,
        ..
    } = shared();
    let original = renamed(&server, 2, 1, id);
    remove(&server, &ada, id).unwrap();

    // Its own copy of what the server holds as a tombstone is no conflict.
    push(&server, &ada_b, vec![original]);
    // What it wrote since is stored, but as a tombstone, its number kept.
    push(
        &server,
        &ada_b,
        vec![
            renamed(&server, 2, 2, id),
            scratch_stored(&server, (2, 3), id, upload(&server, &ada_b, b"late")),
        ],
    );

    let fresh = server.machine_token(ADA, machine(4));
    let pulled = pull(&server, &fresh, None, &[]);
    let from_b: Vec<_> = pulled
        .events
        .iter()
        .filter(|event| event.machine == machine(2))
        .map(|event| (event.sequence, event.tombstone && event.payload.is_empty()))
        .collect();
    assert_eq!(from_b, [(1, true), (2, true), (3, true)]);
    let publishing = server
        .run(
            server
                .client()
                .publish(&ada_b, &copy_of(id, "Back again", Vec::new())),
        )
        .unwrap_err();
    assert_eq!(publishing.kind(), Some(ErrorKind::NotAllowed));
}

#[test]
fn only_the_account_that_started_a_task_removes_it() {
    let Shared {
        server,
        ada,
        bob,
        id,
        blobs,
        ..
    } = shared();

    assert_eq!(remove(&server, &bob, id), Err(ErrorKind::NotAllowed));
    assert!(blobs.iter().all(|blob| on_disk(&server, blob)));
    assert_none(&pull(&server, &bob, None, &[]).removed);

    remove(&server, &ada, id).unwrap();
    assert_eq!(remove(&server, &bob, id), Err(ErrorKind::NotAllowed));
}

#[test]
fn a_task_the_server_holds_nothing_of_can_be_removed_before_its_events_arrive() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let id = task(30);

    remove(&server, &ada, id).unwrap();
    push(&server, &ada, vec![created(&server, 1, 1, id)]);

    let fresh = server.machine_token(ADA, machine(2));
    let pulled = pull(&server, &fresh, None, &[]);
    assert_eq!(pulled.events.len(), 1);
    assert!(pulled.events[0].tombstone);
    assert_eq!(pulled.events[0].payload, "");
    assert_eq!(pulled.removed, [id]);
}

#[test]
fn a_removed_tasks_blob_that_another_task_names_stays() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let shared_blob = upload(&server, &ada, b"both tasks");
    let (gone, kept) = (task(40), task(41));
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, gone),
            scratch_stored(&server, (1, 2), gone, shared_blob),
            created(&server, 1, 3, kept),
            scratch_stored(&server, (1, 4), kept, shared_blob),
        ],
    );

    remove(&server, &ada, gone).unwrap();

    assert!(on_disk(&server, &shared_blob));
    remove(&server, &ada, kept).unwrap();
    assert!(!on_disk(&server, &shared_blob));
}

#[test]
fn a_removed_tasks_blob_named_only_by_an_event_scoped_to_it_goes() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let blob = upload(&server, &ada, b"scope only");
    let gone = task(42);
    let mut scoped = scratch_stored(&server, (1, 2), gone, blob);
    scoped.task = None;
    push(&server, &ada, vec![created(&server, 1, 1, gone), scoped]);

    remove(&server, &ada, gone).unwrap();

    assert!(!on_disk(&server, &blob));
}

#[test]
fn a_task_only_another_accounts_copy_names_cannot_be_removed_by_a_stranger() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(50);
    let info = publish(&server, &ada, &copy_of(id, "Mine", Vec::new()));

    assert_eq!(remove(&server, &bob, id), Err(ErrorKind::NotAllowed));
    assert_eq!(server.web_get(&format!("/p/{}", info.id), None).status, 200);
    // The Account that made the copy can remove its own, and the id is then
    // closed to publishing.
    remove(&server, &ada, id).unwrap();
    assert_eq!(server.web_get(&format!("/p/{}", info.id), None).status, 404);
}

#[test]
fn a_removal_deletes_the_copies_of_the_accounts_it_concerns_and_no_others() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(51);
    let strangers = publish(&server, &bob, &copy_of(id, "Bob's own", Vec::new()));
    let hers = publish(&server, &ada, &copy_of(id, "Ada's", Vec::new()));
    push(&server, &ada, vec![created(&server, 1, 1, id)]);

    remove(&server, &ada, id).unwrap();

    assert_eq!(server.web_get(&format!("/p/{}", hers.id), None).status, 404);
    assert_eq!(
        server.web_get(&format!("/p/{}", strangers.id), None).status,
        200
    );
}

#[test]
fn a_readable_event_of_a_removed_task_is_a_tombstone_whatever_task_it_claims() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let id = task(60);
    remove(&server, &ada, id).unwrap();
    let mut unlabelled = created(&server, 1, 1, id);
    unlabelled.task = None;
    let mut mislabelled = created(&server, 1, 2, id);
    mislabelled.task = Some(task(61));
    push(&server, &ada, vec![unlabelled, mislabelled]);

    let fresh = server.machine_token(ADA, machine(2));
    let pulled = pull(&server, &fresh, None, &[]);

    assert_eq!(pulled.events.len(), 2);
    assert!(
        pulled
            .events
            .iter()
            .all(|event| event.tombstone && event.payload.is_empty())
    );
    // A Machine sending the same events again is no conflict.
    let mut again = created(&server, 1, 1, id);
    again.task = None;
    again.hlc = pulled.events[0].hlc;
    push(&server, &ada, vec![again]);
}

#[test]
fn a_file_uploaded_after_the_removal_does_not_outlive_its_tombstoned_event() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (gone, other) = (task(70), task(71));
    let named_elsewhere = upload(&server, &ada, b"named by another task");
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, other),
            scratch_stored(&server, (1, 2), other, named_elsewhere),
        ],
    );
    remove(&server, &ada, gone).unwrap();
    let late = upload(&server, &ada, b"uploaded too late");
    assert!(on_disk(&server, &late));

    push(
        &server,
        &ada,
        vec![
            scratch_stored(&server, (1, 3), gone, late),
            scratch_stored(&server, (1, 4), gone, named_elsewhere),
        ],
    );

    assert!(!on_disk(&server, &late));
    assert!(on_disk(&server, &named_elsewhere));
}

#[test]
fn blob_files_nothing_records_are_swept_when_the_server_starts() {
    let mut server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let recorded = upload(&server, &ada, b"recorded");
    let orphan = ensemblr_event::BlobHash::of(b"orphan");
    let account = account_of(&server, &ada);
    let [first, ..] = orphan.as_bytes();
    let directory = server
        .blobs_dir()
        .join(account.to_string())
        .join(format!("{first:02x}"));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join(orphan.to_string()), b"orphan").unwrap();
    assert!(on_disk(&server, &orphan));

    server.restart_with(|_| {});

    assert!(!on_disk(&server, &orphan));
    assert!(on_disk(&server, &recorded));
}

#[test]
fn a_blob_a_removed_tasks_event_and_a_live_ones_both_name_stays_when_they_come_together() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (gone, live) = (task(80), task(81));
    remove(&server, &ada, gone).unwrap();
    let shared_blob = upload(&server, &ada, b"named by both");

    push(
        &server,
        &ada,
        vec![
            scratch_stored(&server, (1, 1), gone, shared_blob),
            created(&server, 1, 2, live),
            scratch_stored(&server, (1, 3), live, shared_blob),
        ],
    );

    assert!(on_disk(&server, &shared_blob));
}

fn remove_scopes(
    server: &TestServer,
    token: &MachineToken,
    scopes: Vec<Uuid>,
) -> Result<(), ErrorKind> {
    server
        .run(server.client().remove_scopes(token, scopes))
        .map_err(|error| error.kind().unwrap())
}

/// The events `token`'s Machine pulls from `writer`'s Machine, as
/// `(sequence, is a tombstone)`.
fn seen_from(server: &TestServer, token: &MachineToken, writer: u128) -> Vec<(u64, bool)> {
    pull(server, token, None, &[])
        .events
        .iter()
        .filter(|event| event.machine == machine(writer))
        .map(|event| (event.sequence, event.tombstone && event.payload.is_empty()))
        .collect()
}

#[test]
fn an_account_that_claims_to_have_started_a_task_after_another_pushed_it_cannot_remove_it() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let ada_b = server.machine_token(ADA, machine(2));
    let bob = server.machine_token(BOB, machine(3));
    let id = task(60);
    push(
        &server,
        &ada,
        vec![created(&server, 1, 1, id), renamed(&server, 1, 2, id)],
    );
    // Bob never shared the Task with Ada, and his own `Created` comes after
    // hers, so it makes him no starter.
    push(&server, &bob, vec![created(&server, 3, 1, id)]);

    assert_eq!(remove(&server, &bob, id), Err(ErrorKind::NotAllowed));

    // Ada's events are untouched, she hears nothing, and her later events
    // and copies of the Task are as live as before.
    assert_eq!(seen_from(&server, &ada_b, 1), [(1, false), (2, false)]);
    assert_none(&pull(&server, &ada_b, None, &[]).removed);
    push(&server, &ada, vec![renamed(&server, 1, 3, id)]);
    publish(&server, &ada, &copy_of(id, "Ada's", Vec::new()));
    // Ada can still remove her own.
    remove(&server, &ada, id).unwrap();
    assert_eq!(
        seen_from(&server, &ada_b, 1),
        [(1, true), (2, true), (3, true)]
    );
}

#[test]
fn a_removal_of_a_shared_task_leaves_an_account_that_never_shared_it_alone() {
    let Shared {
        server,
        ada,
        ada_b,
        bob,
        id,
        ..
    } = shared();
    let cy = server.machine_token("cy@example.com", machine(4));
    let cy_b = server.machine_token("cy@example.com", machine(5));
    push(&server, &cy, vec![created(&server, 4, 1, id)]);

    remove(&server, &ada, id).unwrap();

    assert!(
        seen_from(&server, &ada_b, 1)
            .iter()
            .all(|(_, tombstone)| *tombstone)
    );
    assert_eq!(pull(&server, &bob, Some(0), &[]).removed, [id]);
    // Cy shares nothing with Ada: its event is live, nobody tells it of a
    // removal, and its own pushes still come in as they are.
    assert_eq!(seen_from(&server, &cy_b, 4), [(1, false)]);
    assert_none(&pull(&server, &cy, Some(0), &[]).removed);
    push(&server, &cy, vec![renamed(&server, 4, 2, id)]);
    assert_eq!(seen_from(&server, &cy_b, 4), [(1, false), (2, false)]);
}

#[test]
fn a_removal_made_before_a_tasks_events_arrive_binds_only_the_account_that_made_it() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let ada_b = server.machine_token(ADA, machine(2));
    let bob = server.machine_token(BOB, machine(3));
    let bob_b = server.machine_token(BOB, machine(4));
    let id = task(61);

    remove(&server, &bob, id).unwrap();
    push(&server, &ada, vec![created(&server, 1, 1, id)]);
    push(&server, &bob, vec![created(&server, 3, 1, id)]);

    assert_eq!(seen_from(&server, &ada_b, 1), [(1, false)]);
    assert_eq!(seen_from(&server, &bob_b, 3), [(1, true)]);
    publish(&server, &ada, &copy_of(id, "Ada's", Vec::new()));
    remove(&server, &ada, id).unwrap();
}

#[test]
fn removals_by_scope_follow_the_same_rules_as_removing_a_task() {
    let Shared {
        server,
        ada,
        ada_b,
        bob,
        id,
        ..
    } = shared();
    // The Collaborator did not start the Task: nothing is removed.
    assert_eq!(
        remove_scopes(&server, &bob, vec![id]),
        Err(ErrorKind::NotAllowed)
    );
    assert_eq!(seen_from(&server, &ada_b, 1)[0], (1, false));
    assert_none(&pull(&server, &ada, Some(0), &[]).removed);
    // Nor does an Account the Task isn't shared with.
    let cy = server.machine_token("cy@example.com", machine(4));
    assert_eq!(
        remove_scopes(&server, &cy, vec![id]),
        Err(ErrorKind::NotAllowed)
    );
    assert_eq!(seen_from(&server, &ada_b, 1)[0], (1, false));
    assert_none(&pull(&server, &ada, Some(0), &[]).removed);
    // The Account that started it removes it, for its Collaborator too.
    remove_scopes(&server, &ada, vec![id]).unwrap();
    assert_eq!(pull(&server, &bob, Some(0), &[]).removed, [id]);
}

/// What `token`'s Machine pulls of the Tasks it shares, having applied
/// those through `applied`: the shared events' sequences, and how far the
/// answer reaches.
fn pull_shared(
    server: &TestServer,
    token: &MachineToken,
    applied: Option<u64>,
) -> (Vec<u64>, Option<u64>) {
    let pulled = server
        .run(server.client().pull(
            token,
            &PullRequest {
                holds: Vec::new(),
                shared_applied: applied,
                removed_after: None,
            },
        ))
        .unwrap();
    let seen = pulled
        .shared
        .iter()
        .map(|item| item.event.sequence)
        .collect();
    (seen, pulled.shared_through)
}

#[test]
fn a_collaborator_invited_again_gets_what_was_written_while_they_were_removed() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(3));
    let bob_id = account_of(&server, &bob);
    let id = task(40);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, (1, 2), id, (bob_id, BOB)),
        ],
    );
    let (seen, through) = pull_shared(&server, &bob, None);
    assert_eq!(seen, [1, 2]);

    let mut removed = renamed(&server, 1, 3, id);
    removed.removes = Some(bob_id);
    push(
        &server,
        &ada,
        vec![
            removed,
            renamed(&server, 1, 4, id),
            renamed(&server, 1, 5, id),
            renamed(&server, 1, 6, id),
        ],
    );
    // Bob's Machine pulls while removed, and says it applied all it got:
    // the server moves its cursor past the events it couldn't see.
    let (seen, through) = pull_shared(&server, &bob, through);
    assert!(
        !seen.iter().any(|sequence| *sequence >= 4),
        "a removed Collaborator sees nothing new: {seen:?}"
    );
    let (_, through) = pull_shared(&server, &bob, through);

    push(
        &server,
        &ada,
        vec![invited(&server, (1, 7), id, (bob_id, BOB))],
    );
    let (seen, _) = pull_shared(&server, &bob, through);
    for missed in [4, 5, 6] {
        assert!(
            seen.contains(&missed),
            "event {missed} written while Bob was removed reaches him: {seen:?}"
        );
    }
}

#[test]
fn at_the_limit_removing_a_task_nothing_is_held_of_is_refused_and_a_held_one_goes_through() {
    let server = TestServer::start_with(|config| config.limits.account = ByteSize::bytes(4096));
    let ada = server.machine_token(ADA, machine(1));
    let held = task(40);
    push(&server, &ada, vec![created(&server, 1, 1, held)]);

    // Each removal of a Task nothing is held of costs a row; one is refused.
    let refused = (100..140)
        .map(|n| remove(&server, &ada, task(n)))
        .find(Result::is_err);
    assert_eq!(refused, Some(Err(ErrorKind::AccountFull)));

    remove(&server, &ada, held).unwrap();
}

#[test]
fn at_the_limit_a_batch_pays_for_what_it_frees_nothing_of_and_a_repeat_goes_through() {
    let server = TestServer::start_with(|config| config.limits.account = ByteSize::bytes(4096));
    let ada = server.machine_token(ADA, machine(1));
    let held = [task(40), task(41), task(42)];
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, held[0]),
            created(&server, 1, 2, held[1]),
            created(&server, 1, 3, held[2]),
        ],
    );
    let refused = (100..140)
        .map(|n| remove(&server, &ada, task(n)))
        .find(Result::is_err);
    assert_eq!(refused, Some(Err(ErrorKind::AccountFull)));

    // One scope that frees held data carries no others that free nothing.
    assert_eq!(
        remove_scopes(&server, &ada, vec![held[0], task(200), task(201)]),
        Err(ErrorKind::AccountFull)
    );
    // Each held one goes through at the limit, and so does asking again,
    // past it, as a retry after a lost answer does.
    for id in held {
        remove_scopes(&server, &ada, vec![id]).unwrap();
    }
    remove_scopes(&server, &ada, vec![held[0]]).unwrap();
    remove(&server, &ada, held[1]).unwrap();
}
