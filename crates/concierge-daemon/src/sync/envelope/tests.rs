//! Encrypting and opening envelopes (ADR 0098).

use std::collections::HashMap;

use concierge_core::{
    Access, AccessLevel, AccountChoice, AccountId, ApprovalMode, EmailAddress, SessionId, Task,
    TaskId,
};
use concierge_crypto::{AccountKey, CollaboratorKeyPair, seal_task_key, task_key};
use concierge_event::{Author, Event, TaskActivity, TaskEvent};
use concierge_store::{Outgoing, SealedKey, Store};
use tempfile::TempDir;
use uuid::Uuid;

use super::Keyring;
use crate::account::AccountKeys;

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

/// A store signed in to Ada's Account, holding a Task with one message.
fn ada() -> (TempDir, Store) {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("concierge.db")).unwrap();
    store.add_stream(account(ADA)).unwrap();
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
                message("the secret plan"),
            ],
            &[],
        )
        .unwrap();
    (directory, store)
}

fn outgoing(store: &Store) -> Vec<Outgoing> {
    let stream = store
        .stream_for(AccountChoice::Account(account(ADA)))
        .unwrap();
    store
        .reader()
        .unwrap()
        .outgoing_after(stream, 0, usize::MAX, usize::MAX)
        .unwrap()
}

#[test]
fn a_sealed_event_opens_with_the_accounts_key_and_hides_its_text() {
    let (_directory, store) = ada();
    let reader = store.reader().unwrap();
    let ada_keys = keys(1);
    let keyring = Keyring::new(&reader, account(ADA), &ada_keys);

    for event in outgoing(&store) {
        let wire = keyring.seal(&event).unwrap();
        assert_eq!(wire.key, "task:0");
        assert!(!wire.payload.contains("secret"));
        assert_eq!(keyring.open(&wire).unwrap(), Some(event.event.clone()));
        // A retried push encrypts to the same bytes.
        assert_eq!(keyring.seal(&event).unwrap(), wire);
    }
}

#[test]
fn a_changed_envelope_or_another_accounts_key_doesnt_open() {
    let (_directory, store) = ada();
    let reader = store.reader().unwrap();
    let (ada_keys, other) = (keys(1), keys(2));
    let keyring = Keyring::new(&reader, account(ADA), &ada_keys);
    let wire = keyring.seal(&outgoing(&store)[1]).unwrap();

    let mut moved = wire.clone();
    moved.sequence += 1;
    let mut claimed = wire.clone();
    claimed.starts_task = true;
    let mut renamed = wire.clone();
    renamed.scope = Some(Uuid::from_u128(77));
    for changed in [moved, claimed, renamed] {
        assert_eq!(keyring.open(&changed).unwrap(), None);
    }
    let stranger = Keyring::new(&reader, account(ADA), &other);
    assert_eq!(stranger.open(&wire).unwrap(), None);
}

#[test]
fn an_invitation_hands_the_task_key_to_the_invited_account_alone() {
    let (_directory, mut store) = ada();
    let ada_keys = keys(1);
    let (bo_keys, eve_keys) = (keys(2), keys(3));
    let bo_public = CollaboratorKeyPair::of(bo_keys.key()).public();
    let task = task_id().uuid();
    let sealed = seal_task_key(
        ada_keys.pair(),
        &bo_public,
        task,
        0,
        &task_key(ada_keys.key(), task, 0),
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
    let reader = store.reader().unwrap();
    let events = outgoing(&store);
    let wires: Vec<_> = {
        let keyring = Keyring::new(&reader, account(ADA), &ada_keys);
        events
            .iter()
            .map(|event| keyring.seal(event).unwrap())
            .collect()
    };
    let invitation = wires
        .iter()
        .find(|wire| wire.invites == Some(account(BO)))
        .unwrap();
    assert_eq!(invitation.sealed.len(), 1);
    let said = events
        .iter()
        .position(|event| event.event.payload.contains("secret plan"))
        .unwrap();

    let from_ada = || wires.iter().map(|wire| (wire, account(ADA)));
    let trusting_ada = || HashMap::from([(account(ADA), ada_keys.public())]);

    // Without Ada's public key, Bo's Machine opens nothing.
    let mut unsure = Keyring::new(&reader, account(BO), &bo_keys);
    assert_eq!(unsure.open_sealed(from_ada()).unwrap(), []);

    // Bo's Machine opens the key from the invitation, then the Task.
    let mut bo = Keyring::new(&reader, account(BO), &bo_keys).trusting(trusting_ada());
    assert_eq!(
        bo.open(&wires[said]).unwrap(),
        None,
        "not before the invitation"
    );
    let kept = bo.open_sealed(from_ada()).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(bo.open(&wires[said]).unwrap().unwrap(), events[said].event);

    // Eve's key pair opens nothing, even when the key is addressed to her.
    let mut eve = Keyring::new(&reader, account(BO), &eve_keys).trusting(trusting_ada());
    assert_eq!(eve.open_sealed(from_ada()).unwrap(), []);
    assert_eq!(eve.open(&wires[said]).unwrap(), None);
}

#[test]
fn an_invitation_a_server_forges_with_a_key_pair_of_its_own_is_refused() {
    let (_directory, store) = ada();
    let reader = store.reader().unwrap();
    let (ada_keys, bo_keys, server_keys) = (keys(1), keys(2), keys(4));
    let task = task_id().uuid();
    // A whole invitation the server made up: a Task key of its own, sealed
    // to Bo with a key pair it holds, and the event encrypted with that key,
    // all passed off as Ada's.
    let forged_key = task_key(server_keys.key(), task, 0);
    let forged =
        seal_task_key(server_keys.pair(), &bo_keys.public(), task, 0, &forged_key).unwrap();
    let mut invitation = concierge_sync::wire::WireEvent {
        machine: concierge_core::MachineId::from_uuid(Uuid::from_u128(0xa1)),
        sequence: 1,
        hlc: concierge_event::Hlc::new(1_700_000_000_000, 0).to_packed(),
        task: Some(task_id()),
        scope: Some(task),
        key: "task:0".to_owned(),
        starts_task: false,
        invites: Some(account(BO)),
        removes: None,
        sealed: vec![concierge_sync::wire::SealedKeyFor {
            account: account(BO),
            epoch: 0,
            key: forged.to_base64(),
        }],
        blobs: Vec::new(),
        tombstone: false,
        payload: String::new(),
    };
    let event = Event::Task(TaskEvent::CollaboratorInvited {
        task: task_id(),
        account: account(BO),
        email: EmailAddress::parse("bo@example.com").unwrap(),
        public_key: Some(bo_keys.public().to_base64()),
    });
    let sealed = forged_key
        .seal(
            invitation.machine.uuid(),
            invitation.sequence,
            &invitation.associated_data(),
            concierge_event::encode_event(&event).unwrap().as_bytes(),
        )
        .unwrap();
    invitation.payload = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, sealed);

    // Bo's Machine, which pinned Ada's real key, takes none of it.
    let mut bo = Keyring::new(&reader, account(BO), &bo_keys)
        .trusting(HashMap::from([(account(ADA), ada_keys.public())]));
    assert_eq!(bo.open_sealed([(&invitation, account(ADA))]).unwrap(), []);
    assert_eq!(bo.open(&invitation).unwrap(), None);

    // Only a Machine handed the server's key as Ada's would: what the
    // fingerprints show when the server swaps her key.
    let mut fooled = Keyring::new(&reader, account(BO), &bo_keys)
        .trusting(HashMap::from([(account(ADA), server_keys.public())]));
    assert_eq!(
        fooled
            .open_sealed([(&invitation, account(ADA))])
            .unwrap()
            .len(),
        1
    );
}
