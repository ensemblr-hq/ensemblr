//! Account-scoped sharing, acknowledgements, turns and files.

#![expect(
    clippy::unwrap_used,
    reason = "an unexpected answer should fail a test"
)]

use std::fs;

use concierge_core::{Access, AccessLevel, AccountId, ApprovalMode, Name, SessionId, Task, TaskId};
use concierge_event::{
    BlobHash, BlobRef, Event, FileContent, FilesEvent, Hlc, ScratchFile, TaskEvent,
};
use ensemblr_server::{Admin, Clock as _};
use ensemblr_sync::wire::{
    ErrorKind, EventBatch, Held, MachineToken, PullRequest, Pulled, TurnClaim, WireEvent,
};
use uuid::Uuid;

use crate::envelope::sealed;
use crate::support::{TestServer, address, assert_none, machine};

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";
const CY: &str = "cy@example.com";
const EVE: &str = "eve@example.com";

fn task(n: u128) -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(n))
}
fn account(server: &TestServer, token: &MachineToken) -> AccountId {
    server.get("/v1/account", Some(token.as_str())).body["account"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}
fn event(
    server: &TestServer,
    writer: u128,
    sequence: u64,
    task: TaskId,
    payload: &Event,
) -> WireEvent {
    let hlc = Hlc::new(u64::try_from(server.clock.now()).unwrap(), 0);
    let mut event = sealed(machine(writer), sequence, hlc, payload);
    event.task = Some(task.uuid());
    event
}
fn created(server: &TestServer, writer: u128, sequence: u64, id: TaskId) -> WireEvent {
    event(
        server,
        writer,
        sequence,
        id,
        &Event::Task(TaskEvent::Created(Task::new(
            id,
            SessionId::from_uuid(Uuid::from_u128(500 + u128::from(sequence))),
            Access::new(AccessLevel::Sandboxed),
            ApprovalMode::Ask,
        ))),
    )
}
fn invited(
    server: &TestServer,
    writer: u128,
    sequence: u64,
    id: TaskId,
    account: AccountId,
    email: &str,
) -> WireEvent {
    event(
        server,
        writer,
        sequence,
        id,
        &Event::Task(TaskEvent::CollaboratorInvited {
            task: id,
            account,
            email: address(email),
            public_key: None,
        }),
    )
}
fn removed(
    server: &TestServer,
    writer: u128,
    sequence: u64,
    id: TaskId,
    account: AccountId,
    email: &str,
) -> WireEvent {
    event(
        server,
        writer,
        sequence,
        id,
        &Event::Task(TaskEvent::CollaboratorRemoved {
            task: id,
            account,
            email: address(email),
            epoch: None,
        }),
    )
}
fn push(server: &TestServer, token: &MachineToken, events: Vec<WireEvent>) {
    server
        .run(server.client().push_events(token, &EventBatch { events }))
        .unwrap();
}
fn pull(server: &TestServer, token: &MachineToken, applied: Option<u64>) -> Pulled {
    server
        .run(server.client().pull(
            token,
            &PullRequest {
                holds: Vec::<Held>::new(),
                shared_applied: applied,
                removed_after: None,
            },
        ))
        .unwrap()
}
fn shared_sequences(answer: &Pulled) -> Vec<u64> {
    answer
        .shared
        .iter()
        .map(|item| item.event.sequence)
        .collect()
}

#[test]
fn a_collaborator_receives_only_the_shared_task_with_gaps_and_acknowledges_it() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let shared = task(101);
    let private = task(102);
    let bob_id = account(&server, &bob);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, shared),
            created(&server, 1, 2, private),
            invited(&server, 1, 3, shared, bob_id, BOB),
            created(&server, 1, 4, private),
            created(&server, 1, 5, shared),
        ],
    );
    let first = pull(&server, &bob, None);
    assert_eq!(shared_sequences(&first), [1, 3, 5]);
    assert!(
        first
            .shared
            .iter()
            .all(|item| item.account == account(&server, &ada) && item.email == address(ADA))
    );
    assert_eq!(shared_sequences(&pull(&server, &bob, None)), [1, 3, 5]);
    assert_eq!(pull(&server, &bob, first.shared_through).shared, []);
    push(&server, &bob, vec![renamed(&server, 2, 1, shared)]);
    let owner = pull(&server, &ada, None);
    assert_eq!(owner.shared.len(), 1);
    assert_eq!(owner.shared[0].account, bob_id);
    assert_eq!(owner.shared[0].email, address(BOB));
}

#[test]
fn removal_bounds_both_directions_and_a_non_owner_cannot_invite() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let cy = server.machine_token(CY, machine(3));
    let id = task(103);
    let bob_id = account(&server, &bob);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, bob_id, BOB),
        ],
    );
    push(
        &server,
        &bob,
        vec![
            invited(&server, 2, 1, id, account(&server, &cy), CY),
            renamed(&server, 2, 2, id),
        ],
    );
    assert_eq!(pull(&server, &cy, None).shared, []);
    push(
        &server,
        &ada,
        vec![
            removed(&server, 1, 3, id, bob_id, BOB),
            created(&server, 1, 4, id),
        ],
    );
    assert_eq!(shared_sequences(&pull(&server, &bob, None)), [1, 2, 3]);
    push(&server, &bob, vec![renamed(&server, 2, 3, id)]);
    assert_eq!(shared_sequences(&pull(&server, &ada, None)), [2]);
}

#[test]
fn sharing_another_task_later_backfills_its_history_after_an_ack() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let bob_id = account(&server, &bob);
    let first = task(104);
    let later = task(105);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, first),
            created(&server, 1, 2, later),
            invited(&server, 1, 3, first, bob_id, BOB),
        ],
    );
    let acknowledged = pull(&server, &bob, None).shared_through;
    assert_eq!(pull(&server, &bob, acknowledged).shared, []);
    push(
        &server,
        &ada,
        vec![invited(&server, 1, 4, later, bob_id, BOB)],
    );
    assert_eq!(shared_sequences(&pull(&server, &bob, acknowledged)), [2, 4]);
}

#[test]
fn an_account_can_be_found_but_not_itself_or_an_unknown_address() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let found = server
        .run(server.client().find_account(&ada, &address(BOB)))
        .unwrap();
    assert_eq!(found.id, account(&server, &bob));
    assert_eq!(
        server
            .run(
                server
                    .client()
                    .find_account(&ada, &address("missing@example.com"))
            )
            .unwrap_err()
            .kind(),
        Some(ErrorKind::NotFound)
    );
    assert_eq!(
        server
            .run(server.client().find_account(&ada, &address(ADA)))
            .unwrap_err()
            .kind(),
        Some(ErrorKind::InvalidRequest)
    );
}

#[test]
fn typing_reaches_another_account_only_for_a_shared_task() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(106);
    let mut socket = server.connect_push(bob.as_str()).unwrap();
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, account(&server, &bob), BOB),
        ],
    );
    assert_eq!(server.next_push(&mut socket).unwrap()["type"], "events");
    server
        .run(server.client().typing(&ada, id.uuid(), true))
        .unwrap();
    let pushed = server.next_push(&mut socket).unwrap();
    assert_eq!(pushed["type"], "typing");
    assert_eq!(pushed["email"], ADA);
    assert_eq!(pushed["typing"], true);
    assert_eq!(
        server
            .run(server.client().typing(&ada, task(999).uuid(), true))
            .unwrap_err()
            .kind(),
        Some(ErrorKind::NotFound)
    );
}

#[test]
fn shared_turns_have_one_holder_and_name_its_account() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(107);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, account(&server, &bob), BOB),
        ],
    );
    let mut socket = server.connect_push(ada.as_str()).unwrap();
    let grant = server
        .run(server.client().claim_turn(&bob, id.uuid()))
        .unwrap();
    let started = server.next_push(&mut socket).unwrap();
    assert_eq!(started["type"], "turn_started");
    assert_eq!(started["turn"]["email"], BOB);
    let TurnClaim::Granted { lease, .. } = grant else {
        panic!("not granted: {grant:?}")
    };
    let TurnClaim::Taken { holder } = server
        .run(server.client().claim_turn(&ada, id.uuid()))
        .unwrap()
    else {
        panic!("not taken")
    };
    assert_eq!(holder.email, Some(address(BOB)));
    let running = server.run(server.client().turns(&ada)).unwrap();
    assert_eq!(running.turns.len(), 1);
    assert_eq!(running.turns[0].email, Some(address(BOB)));
    server
        .run(server.client().release_turn(&bob, id.uuid(), lease))
        .unwrap();
    assert_eq!(server.next_push(&mut socket).unwrap()["type"], "turn_ended");
    assert!(matches!(
        server
            .run(server.client().claim_turn(&ada, id.uuid()))
            .unwrap(),
        TurnClaim::Granted { .. }
    ));
}

#[test]
fn a_shared_page_advances_only_through_the_events_it_contains() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(109);
    let mut events = vec![
        created(&server, 1, 1, id),
        invited(&server, 1, 2, id, account(&server, &bob), BOB),
    ];
    events.extend((3..=1003).map(|n| created(&server, 1, n, id)));
    push(&server, &ada, events);
    let first = pull(&server, &bob, None);
    assert_eq!(first.shared.len(), 1000);
    assert!(first.more);
    assert_eq!(first.shared_through, Some(1000));
    let second = pull(&server, &bob, first.shared_through);
    assert_eq!(shared_sequences(&second), [1001, 1002, 1003]);
    assert!(!second.more);
    assert_eq!(second.shared_through, Some(1003));
    assert_eq!(pull(&server, &bob, second.shared_through).shared, []);
}

#[test]
fn a_byte_limited_page_never_acknowledges_an_unfetched_task_event() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let a = task(110);
    let b = task(111);
    let bob_id = account(&server, &bob);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, a),
            invited(&server, 1, 2, a, bob_id, BOB),
            created(&server, 1, 3, b),
            invited(&server, 1, 4, b, bob_id, BOB),
        ],
    );
    let through = pull(&server, &bob, None).shared_through;
    let mut large = created(&server, 1, 5, a);
    large.payload = "x".repeat(12 * 1024 * 1024);
    let mut pending = created(&server, 1, 6, a);
    pending.payload = "cGVuZGluZw==".to_owned();
    let mut later = created(&server, 1, 7, b);
    later.payload.clear();
    push(&server, &ada, vec![large, pending, later]);
    let first = pull(&server, &bob, through);
    assert_eq!(shared_sequences(&first), [5]);
    assert_eq!(first.shared_through, Some(5));
    assert!(first.more);
    let second = pull(&server, &bob, first.shared_through);
    assert_eq!(shared_sequences(&second), [6, 7]);
}

#[test]
fn task_blob_requires_membership_and_a_matching_file_event() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let cy = server.machine_token(CY, machine(3));
    let id = task(108);
    let bytes = b"a shared scratch";
    let hash = BlobHash::of(bytes);
    let source = server.files().join("source");
    fs::write(&source, bytes).unwrap();
    server
        .run(server.client().put_blob(&ada, &hash, &source))
        .unwrap();
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, account(&server, &bob), BOB),
            event(
                &server,
                1,
                3,
                id,
                &Event::Files(FilesEvent::ScratchStored {
                    task: id,
                    files: vec![ScratchFile {
                        path: "notes".into(),
                        content: FileContent::Stored(BlobRef {
                            hash,
                            size: bytes.len() as u64,
                            seal: None,
                        }),
                    }],
                }),
            ),
        ],
    );
    let destination = server.files().join("download");
    server
        .run(
            server
                .client()
                .get_task_blob(&bob, &hash, id.uuid(), &destination),
        )
        .unwrap();
    assert_eq!(fs::read(destination).unwrap(), bytes);
    assert_eq!(
        server
            .run(
                server
                    .client()
                    .get_blob(&bob, &hash, &server.files().join("denied"))
            )
            .unwrap_err()
            .kind(),
        Some(ErrorKind::NotFound)
    );
    assert_eq!(
        server
            .run(server.client().get_task_blob(
                &cy,
                &hash,
                id.uuid(),
                &server.files().join("denied")
            ))
            .unwrap_err()
            .kind(),
        Some(ErrorKind::NotFound)
    );
}

#[test]
fn a_removed_collaborators_files_stay_readable_to_the_task_and_they_lose_the_task_s() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(109);
    let bob_account = account(&server, &bob);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, bob_account, BOB),
        ],
    );
    // Bob's turn uploads a part of the transcript and names it in the Task.
    let bytes = b"bob's part of the transcript";
    let hash = BlobHash::of(bytes);
    let source = server.files().join("bob-source");
    fs::write(&source, bytes).unwrap();
    server
        .run(server.client().put_blob(&bob, &hash, &source))
        .unwrap();
    push(
        &server,
        &bob,
        vec![event(
            &server,
            2,
            1,
            id,
            &Event::Files(FilesEvent::ScratchStored {
                task: id,
                files: vec![ScratchFile {
                    path: "bob.md".into(),
                    content: FileContent::Stored(BlobRef {
                        hash,
                        size: bytes.len() as u64,
                        seal: None,
                    }),
                }],
            }),
        )],
    );
    push(
        &server,
        &ada,
        vec![removed(&server, 1, 3, id, bob_account, BOB)],
    );

    let destination = server.files().join("ada-download");
    server
        .run(
            server
                .client()
                .get_task_blob(&ada, &hash, id.uuid(), &destination),
        )
        .unwrap();
    assert_eq!(fs::read(destination).unwrap(), bytes);
    // Bob no longer shares the Task, so Ada's files in it are out of reach.
    let adas = BlobHash::of(b"ada's file");
    let adas_source = server.files().join("ada-source");
    fs::write(&adas_source, b"ada's file").unwrap();
    server
        .run(server.client().put_blob(&ada, &adas, &adas_source))
        .unwrap();
    assert_eq!(
        server
            .run(server.client().get_task_blob(
                &bob,
                &adas,
                id.uuid(),
                &server.files().join("bob-denied")
            ))
            .unwrap_err()
            .kind(),
        Some(ErrorKind::NotFound)
    );
}

fn renamed(server: &TestServer, writer: u128, sequence: u64, id: TaskId) -> WireEvent {
    event(
        server,
        writer,
        sequence,
        id,
        &Event::Task(TaskEvent::Renamed {
            task: id,
            title: Name::new("A title").unwrap(),
        }),
    )
}
/// Uploads `bytes` as `token`'s blob and names it in `id`'s Scratch.
fn scratch_file(
    server: &TestServer,
    token: &MachineToken,
    (writer, sequence): (u128, u64),
    id: TaskId,
    bytes: &[u8],
) -> (BlobHash, WireEvent) {
    let hash = BlobHash::of(bytes);
    let source = server.files().join(hash.to_string());
    fs::write(&source, bytes).unwrap();
    server
        .run(server.client().put_blob(token, &hash, &source))
        .unwrap();
    let files = Event::Files(FilesEvent::ScratchStored {
        task: id,
        files: vec![ScratchFile {
            path: "notes".into(),
            content: FileContent::Stored(BlobRef {
                hash,
                size: bytes.len() as u64,
                seal: None,
            }),
        }],
    });
    (hash, event(server, writer, sequence, id, &files))
}
fn senders(answer: &Pulled) -> Vec<(AccountId, u64)> {
    answer
        .shared
        .iter()
        .map(|item| (item.account, item.event.sequence))
        .collect()
}

#[test]
fn an_account_cannot_squat_the_share_of_a_task_another_started() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let eve = server.machine_token(EVE, machine(3));
    let id = task(130);
    let (bob_id, cy_id) = (account(&server, &bob), {
        let cy = server.machine_token(CY, machine(4));
        account(&server, &cy)
    });
    push(&server, &ada, vec![created(&server, 1, 1, id)]);

    // Eve learns the id, claims to have started the Task and invites Cy.
    push(
        &server,
        &eve,
        vec![
            created(&server, 3, 1, id),
            invited(&server, 3, 2, id, cy_id, CY),
        ],
    );
    let cy = server.machine_token(CY, machine(5));
    assert_eq!(senders(&pull(&server, &cy, None)), []);

    // Ada's invitation still makes her the owner, and Eve can't remove it.
    push(&server, &ada, vec![invited(&server, 1, 2, id, bob_id, BOB)]);
    assert_eq!(
        server
            .run(server.client().remove_task(&eve, id.uuid()))
            .unwrap_err()
            .kind(),
        Some(ErrorKind::NotAllowed)
    );
    assert_eq!(senders(&pull(&server, &bob, None)).len(), 2);
    server
        .run(server.client().remove_task(&ada, id.uuid()))
        .unwrap();
    let removed = server
        .run(server.client().pull(
            &bob,
            &PullRequest {
                holds: Vec::<Held>::new(),
                shared_applied: None,
                removed_after: None,
            },
        ))
        .unwrap();
    assert_eq!(removed.removed, [id.uuid()]);
}

#[test]
fn only_the_account_that_started_a_task_starts_invites_and_removes_in_it_for_the_others() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let cy = server.machine_token(CY, machine(3));
    let id = task(120);
    let (ada_id, bob_id, cy_id) = (
        account(&server, &ada),
        account(&server, &bob),
        account(&server, &cy),
    );
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, bob_id, BOB),
            invited(&server, 1, 3, id, cy_id, CY),
        ],
    );
    // Bob's start of the Task, earlier by the clock, would make him its
    // starter on Cy's Machine.
    let mut forged = created(&server, 2, 1, id);
    forged.hlc = Hlc::new(1, 0).to_packed();
    push(
        &server,
        &bob,
        vec![
            forged,
            removed(&server, 2, 2, id, cy_id, CY),
            invited(&server, 2, 3, id, cy_id, CY),
            renamed(&server, 2, 4, id),
        ],
    );
    assert_eq!(
        senders(&pull(&server, &cy, None)),
        [(ada_id, 1), (ada_id, 2), (ada_id, 3), (bob_id, 4)]
    );
    assert_eq!(senders(&pull(&server, &ada, None)), [(bob_id, 4)]);
}

#[test]
fn a_collaborator_invited_again_gets_what_was_written_while_they_were_removed() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(121);
    let bob_id = account(&server, &bob);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, bob_id, BOB),
            removed(&server, 1, 3, id, bob_id, BOB),
            created(&server, 1, 4, id),
        ],
    );
    let first = pull(&server, &bob, None);
    assert_eq!(shared_sequences(&first), [1, 2, 3]);
    // Acknowledging moves Bob's cursor past what he was removed from.
    assert_eq!(pull(&server, &bob, first.shared_through).shared, []);
    push(&server, &ada, vec![invited(&server, 1, 5, id, bob_id, BOB)]);
    assert_eq!(shared_sequences(&pull(&server, &bob, None)), [4, 5]);
}

#[test]
fn deleting_an_account_never_hands_its_positions_to_events_behind_a_cursor() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let cy = server.machine_token(CY, machine(3));
    let id = task(122);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, account(&server, &bob), BOB),
        ],
    );
    // Cy's private events take the newest positions, which Bob's
    // acknowledgement covers.
    push(
        &server,
        &cy,
        vec![
            created(&server, 3, 1, task(123)),
            created(&server, 3, 2, task(123)),
        ],
    );
    let through = pull(&server, &bob, None).shared_through;
    assert_eq!(pull(&server, &bob, through).shared, []);
    // What `concierge-server accounts remove` does, in this process.
    let deleted = Admin::open(&server.database())
        .unwrap()
        .remove_account(&address(CY))
        .unwrap();
    assert!(deleted.is_some(), "{deleted:?}");
    push(&server, &ada, vec![created(&server, 1, 3, id)]);
    assert_eq!(shared_sequences(&pull(&server, &bob, through)), [3]);
}

#[test]
fn a_turn_claimed_by_an_account_outside_a_shared_task_reaches_no_one_in_it() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let cy = server.machine_token(CY, machine(3));
    let id = task(124);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, account(&server, &bob), BOB),
        ],
    );
    let mut socket = server.connect_push(ada.as_str()).unwrap();
    assert!(matches!(
        server
            .run(server.client().claim_turn(&cy, id.uuid()))
            .unwrap(),
        TurnClaim::Granted { .. }
    ));
    assert_none(&server.run(server.client().turns(&bob)).unwrap().turns);
    assert!(matches!(
        server
            .run(server.client().claim_turn(&bob, id.uuid()))
            .unwrap(),
        TurnClaim::Granted { .. }
    ));
    let started = server.next_push(&mut socket).unwrap();
    assert_eq!(started["type"], "turn_started");
    assert_eq!(started["turn"]["email"], BOB);
}

#[test]
fn a_collaborator_removed_mid_turn_can_still_let_the_turn_go() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(125);
    let bob_id = account(&server, &bob);
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, bob_id, BOB),
        ],
    );
    let TurnClaim::Granted { lease, .. } = server
        .run(server.client().claim_turn(&bob, id.uuid()))
        .unwrap()
    else {
        panic!("not granted")
    };
    push(&server, &ada, vec![removed(&server, 1, 3, id, bob_id, BOB)]);
    let mut socket = server.connect_push(ada.as_str()).unwrap();
    server
        .run(server.client().release_turn(&bob, id.uuid(), lease))
        .unwrap();
    assert_eq!(server.next_push(&mut socket).unwrap()["type"], "turn_ended");
    assert!(matches!(
        server
            .run(server.client().claim_turn(&ada, id.uuid()))
            .unwrap(),
        TurnClaim::Granted { .. }
    ));
}

#[test]
fn a_removed_collaborator_reads_the_files_they_received_and_no_later_ones() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let id = task(126);
    let bob_id = account(&server, &bob);
    let (before, named_before) = scratch_file(&server, &ada, (1, 3), id, b"before the removal");
    push(
        &server,
        &ada,
        vec![
            created(&server, 1, 1, id),
            invited(&server, 1, 2, id, bob_id, BOB),
            named_before,
            removed(&server, 1, 4, id, bob_id, BOB),
        ],
    );
    let (after, named_after) = scratch_file(&server, &ada, (1, 5), id, b"after the removal");
    push(&server, &ada, vec![named_after]);
    let destination = server.files().join("bob-before");
    server
        .run(
            server
                .client()
                .get_task_blob(&bob, &before, id.uuid(), &destination),
        )
        .unwrap();
    assert_eq!(fs::read(destination).unwrap(), b"before the removal");
    assert_eq!(
        server
            .run(server.client().get_task_blob(
                &bob,
                &after,
                id.uuid(),
                &server.files().join("bob-after")
            ))
            .unwrap_err()
            .kind(),
        Some(ErrorKind::NotFound)
    );
}
