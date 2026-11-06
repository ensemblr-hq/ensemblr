//! Opening a page, and the events waiting for their keys (ADR 0098).

use std::collections::HashMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use concierge_core::{
    Access, AccessLevel, AccountChoice, AccountId, ApprovalMode, EmailAddress, MachineId,
    SessionId, Task, TaskId,
};
use concierge_event::{Author, Event, Hlc, TaskActivity, TaskEvent, encode_event};
use concierge_store::{SealedKey, Store};
use ensemblr_crypto::{AccountKey, PublicKey, account_events_key, seal_task_key, task_key};
use ensemblr_sync::wire::{SharedEvent as WireShared, WireEvent};
use tempfile::TempDir;
use uuid::Uuid;

use super::open_page;
use crate::account::AccountKeys;
use crate::sync::envelope::Keyring;

const ADA: u128 = 0xa1;
const BO: u128 = 0xb0;

fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

fn keys(byte: u8) -> AccountKeys {
    AccountKeys::new(AccountKey::from_bytes([byte; 32]))
}

fn task_id() -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(9))
}

fn message(text: &str) -> Event {
    Event::Activity(TaskActivity::Message {
        task: task_id(),
        author: Author::User,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        subagent: None,
    })
}

fn store_of(who: u128) -> (TempDir, Store) {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("concierge.db")).unwrap();
    store.add_stream(account(who)).unwrap();
    (directory, store)
}

/// Ada's Task, started and written in, then shared with Bo: its envelopes
/// as Ada's Machine sends them, the invitation last.
fn adas_task() -> (TempDir, Vec<WireEvent>) {
    let (directory, mut store) = store_of(ADA);
    let ada = keys(1);
    store
        .append_in(
            AccountChoice::Account(account(ADA)),
            [
                Event::Task(TaskEvent::Created(Task::new(
                    task_id(),
                    SessionId::from_uuid(Uuid::from_u128(5)),
                    Access::new(AccessLevel::Sandboxed),
                    ApprovalMode::Ask,
                ))),
                message("before Bo came"),
            ],
            &[],
        )
        .unwrap();
    let bo_public = keys(2).public();
    let task = task_id().uuid();
    let sealed = seal_task_key(
        ada.pair(),
        &bo_public,
        task,
        0,
        &task_key(ada.key(), task, 0),
    )
    .unwrap();
    store
        .append_sealed(
            Event::Task(TaskEvent::CollaboratorInvited {
                task: task_id(),
                account: account(BO),
                email: EmailAddress::parse("bo@example.com").unwrap(),
                public_key: Some(bo_public.to_base64()),
            }),
            &[SealedKey {
                account: account(BO),
                epoch: 0,
                key: sealed.to_base64(),
            }],
        )
        .unwrap();
    let stream = store
        .stream_for(AccountChoice::Account(account(ADA)))
        .unwrap();
    let reader = store.reader().unwrap();
    let keyring = Keyring::new(&reader, account(ADA), &ada);
    let wires = reader
        .outgoing_after(stream, 0, usize::MAX, usize::MAX)
        .unwrap()
        .iter()
        .map(|event| keyring.seal(event).unwrap())
        .collect();
    (directory, wires)
}

/// What Bo's Machine pinned for Ada's Account.
fn trusting_ada() -> HashMap<AccountId, PublicKey> {
    HashMap::from([(account(ADA), keys(1).public())])
}

fn from_ada(wire: &WireEvent) -> WireShared {
    WireShared {
        event: wire.clone(),
        account: account(ADA),
        email: EmailAddress::parse("ada@example.com").unwrap(),
    }
}

#[test]
fn a_tasks_first_events_wait_for_an_invitation_on_a_later_page_and_open_with_it() {
    let (_ada_dir, wires) = adas_task();
    let (_bo_dir, mut bo) = store_of(BO);
    let bo_keys = keys(2);

    // The first page: the Task's start and message, without the invitation.
    let (invitation, before) = wires.split_last().unwrap();
    assert!(invitation.invites.is_some());
    let first: Vec<WireShared> = before.iter().map(from_ada).collect();
    let opened = open_page(
        &bo.reader().unwrap(),
        account(BO),
        &bo_keys,
        trusting_ada(),
        Vec::new(),
        first,
    )
    .unwrap()
    .unwrap();
    assert_eq!(opened.shared.len(), 0, "nothing opens without the key");
    assert_eq!(opened.waiting.len(), before.len());
    bo.update_pending(account(BO), &opened.waiting, &opened.taken)
        .unwrap();

    // The next page brings the invitation: everything opens, the waiting
    // events first.
    let second = vec![from_ada(invitation)];
    let opened = open_page(
        &bo.reader().unwrap(),
        account(BO),
        &bo_keys,
        trusting_ada(),
        Vec::new(),
        second,
    )
    .unwrap()
    .unwrap();
    assert_eq!(opened.keys.len(), 1);
    assert_eq!(opened.shared.len(), wires.len());
    assert!(
        opened
            .shared
            .iter()
            .any(|shared| shared.event.payload.contains("before Bo came"))
    );
    assert_eq!(opened.taken.len(), before.len());
    assert_eq!(opened.waiting.len(), 0);
    bo.update_pending(account(BO), &opened.waiting, &opened.taken)
        .unwrap();
    assert_eq!(bo.reader().unwrap().pending(account(BO)).unwrap(), []);

    // Sent again, as the server does until it knows of the invitation, a
    // waiting event is taken once.
    let again: Vec<WireShared> = [&wires[0], &wires[0], invitation]
        .into_iter()
        .map(from_ada)
        .collect();
    let opened = open_page(
        &bo.reader().unwrap(),
        account(BO),
        &bo_keys,
        trusting_ada(),
        Vec::new(),
        again,
    )
    .unwrap()
    .unwrap();
    assert_eq!(opened.shared.len(), 2);
}

/// An event of Bo's other Machine, sealed by hand.
fn bos_own(
    sequence: u64,
    task: Option<TaskId>,
    key: &ensemblr_crypto::EventKey,
    name: &str,
) -> WireEvent {
    let event = match task {
        Some(_) => message("Bo in Ada's Task"),
        None => Event::Task(TaskEvent::Archived { task: task_id() }),
    };
    let mut wire = WireEvent {
        machine: MachineId::from_uuid(Uuid::from_u128(0xb2)),
        sequence,
        hlc: Hlc::new(1_700_000_000_000 + sequence, 0).to_packed(),
        task: task.map(TaskId::uuid),
        scope: None,
        key: name.to_owned(),
        starts_task: false,
        invites: None,
        removes: None,
        sealed: Vec::new(),
        blobs: Vec::new(),
        tombstone: false,
        moved_in: false,
        payload: String::new(),
    };
    let sealed = key
        .seal(
            wire.machine.uuid(),
            sequence,
            &wire.associated_data(),
            encode_event(&event).unwrap().as_bytes(),
        )
        .unwrap();
    wire.payload = STANDARD.encode(sealed);
    wire
}

#[test]
fn an_own_machines_later_events_wait_behind_one_that_cant_open_yet() {
    let (_bo_dir, bo) = store_of(BO);
    let bo_keys = keys(2);
    let adas = task_key(keys(1).key(), task_id().uuid(), 0);
    let own = vec![
        bos_own(1, Some(task_id()), &adas, "task:0"),
        bos_own(2, None, &account_events_key(bo_keys.key()), "account"),
    ];

    let opened = open_page(
        &bo.reader().unwrap(),
        account(BO),
        &bo_keys,
        HashMap::new(),
        own,
        Vec::new(),
    )
    .unwrap()
    .unwrap();

    assert_eq!(opened.own.len(), 0, "the second waits behind the first");
    assert_eq!(opened.waiting.len(), 2);
    assert!(opened.waiting.iter().all(|event| event.own));
}

#[test]
fn an_invitation_that_comes_before_its_tasks_start_waits_and_opens_with_it() {
    let (_ada_dir, wires) = adas_task();
    let (_bo_dir, mut bo) = store_of(BO);
    let bo_keys = keys(2);
    let (invitation, before) = wires.split_last().unwrap();

    // Without the Task's start, nobody is known to have started it, so its
    // keys wait.
    let opened = open_page(
        &bo.reader().unwrap(),
        account(BO),
        &bo_keys,
        trusting_ada(),
        Vec::new(),
        vec![from_ada(invitation)],
    )
    .unwrap()
    .unwrap();
    assert!(matches!(opened.keys.as_slice(), []));
    assert_eq!(opened.waiting.len(), 1);
    bo.update_pending(account(BO), &opened.waiting, &opened.taken)
        .unwrap();
    // The page that brought the invitation pinned Ada's key.
    let pinned = crate::sync::account_key(crate::sync::fingerprints::PINNED_KEY, account(ADA));
    bo.append_with_meta(
        [],
        &[(pinned.as_str(), keys(1).public().to_base64().as_str())],
    )
    .unwrap();

    // The start comes next, from a page that seals Bo nothing.
    let opened = open_page(
        &bo.reader().unwrap(),
        account(BO),
        &bo_keys,
        HashMap::new(),
        Vec::new(),
        before.iter().map(from_ada).collect(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(opened.keys.len(), 1);
    assert_eq!(opened.shared.len(), wires.len());
    assert!(matches!(opened.waiting.as_slice(), []));
}
