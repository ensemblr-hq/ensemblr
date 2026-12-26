//! Encrypting and opening envelopes (ADR 0098).

use std::collections::HashMap;

use concierge_core::{
    Access, AccessLevel, AccountChoice, AccountId, ApprovalMode, EmailAddress, SessionId, Task,
    TaskId,
};
use concierge_event::{Author, Event, TaskActivity, TaskEvent};
use concierge_store::{Outgoing, SealedKey, Store, TaskKey};
use ensemblr_crypto::{AccountKey, seal_task_key, task_key};
use tempfile::TempDir;
use uuid::Uuid;

use super::Keyring;
use crate::account::AccountKeys;

pub(in crate::sync) const ADA: u128 = 0xa1;
pub(in crate::sync) const BO: u128 = 0xb0;

/// The Account numbered `n`.
pub(in crate::sync) fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

/// The keys of the Account whose key is all `byte`.
pub(in crate::sync) fn keys(byte: u8) -> AccountKeys {
    AccountKeys::new(AccountKey::from_bytes([byte; 32]))
}

/// The one Task these tests write in.
pub(in crate::sync) fn task_id() -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(9))
}

/// A message of the user in the Task of [`task_id`] saying `text`.
pub(in crate::sync) fn message(text: &str) -> Event {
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

/// A store that knows nothing yet, as another Account's Machine has.
fn empty() -> (TempDir, Store) {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("concierge.db")).unwrap();
    store.add_stream(account(BO)).unwrap();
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

/// Appends to `store` Ada's invitation of Bo into the Task of [`task_id`],
/// with the Task's first key sealed to Bo.
pub(in crate::sync) fn invite_bo(store: &mut Store) {
    let (ada_keys, bo_public) = (keys(1), keys(2).public());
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
}

/// Bo's Machine has a store of its own, which knows nothing of the Task, and
/// opens nothing without Ada's public key. With it, the key comes from the
/// invitation and then the Task opens. Eve's key pair opens nothing, even when
/// the key is addressed to her.
#[test]
fn an_invitation_hands_the_task_key_to_the_invited_account_alone() {
    let (_directory, mut store) = ada();
    let ada_keys = keys(1);
    let (bo_keys, eve_keys) = (keys(2), keys(3));
    invite_bo(&mut store);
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
    let (_bo_dir, bo_store) = empty();
    let reader = bo_store.reader().unwrap();

    let mut unsure = Keyring::new(&reader, account(BO), &bo_keys);
    assert_eq!(unsure.open_sealed(from_ada()).unwrap(), []);

    let mut bo = Keyring::new(&reader, account(BO), &bo_keys).trusting(trusting_ada());
    assert_eq!(
        bo.open(&wires[said]).unwrap(),
        None,
        "not before the invitation"
    );
    let kept = bo.open_sealed(from_ada()).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(bo.open(&wires[said]).unwrap().unwrap(), events[said].event);

    let mut eve = Keyring::new(&reader, account(BO), &eve_keys).trusting(trusting_ada());
    assert_eq!(eve.open_sealed(from_ada()).unwrap(), []);
    assert_eq!(eve.open(&wires[said]).unwrap(), None);
}

/// The server makes up a whole invitation: a Task key of its own, sealed to Bo
/// with a key pair it holds, and the event encrypted with that key, all passed
/// off as Ada's, with the event that starts the Task and names her as its
/// starter. Bo's Machine, which pinned her real key, takes none of it. Only a
/// Machine handed the server's key as hers would, which is what the
/// fingerprints show when the server swaps her key.
#[test]
fn an_invitation_a_server_forges_with_a_key_pair_of_its_own_is_refused() {
    let (_directory, store) = empty();
    let reader = store.reader().unwrap();
    let (ada_keys, bo_keys, server_keys) = (keys(1), keys(2), keys(4));
    let task = task_id().uuid();
    let forged_key = task_key(server_keys.key(), task, 0);
    let event = Event::Task(TaskEvent::CollaboratorInvited {
        task: task_id(),
        account: account(BO),
        email: EmailAddress::parse("bo@example.com").unwrap(),
        public_key: Some(bo_keys.public().to_base64()),
    });
    let invitation = sealed_under(
        ensemblr_sync::wire::WireEvent {
            hlc: concierge_event::Hlc::new(1_700_000_000_000, 0).to_packed(),
            invites: Some(account(BO)),
            sealed: vec![sealed_for(
                &server_keys,
                &bo_keys,
                account(BO),
                0,
                &forged_key,
            )],
            ..blank(ADA, 1, "task:0")
        },
        &forged_key,
        &event,
    );
    let start = ensemblr_sync::wire::WireEvent {
        starts_task: true,
        invites: None,
        sealed: Vec::new(),
        sequence: 0,
        ..invitation.clone()
    };

    let mut bo = Keyring::new(&reader, account(BO), &bo_keys)
        .trusting(HashMap::from([(account(ADA), ada_keys.public())]));
    assert_eq!(
        bo.open_sealed([(&start, account(ADA)), (&invitation, account(ADA))])
            .unwrap(),
        []
    );
    assert_eq!(bo.open(&invitation).unwrap(), None);

    let mut fooled = Keyring::new(&reader, account(BO), &bo_keys)
        .trusting(HashMap::from([(account(ADA), server_keys.public())]));
    assert_eq!(
        fooled
            .open_sealed([(&start, account(ADA)), (&invitation, account(ADA))])
            .unwrap()
            .len(),
        1
    );
}

const EVE: u128 = 0xe0;

/// An envelope of `task_id()` from `machine`, under the key `name`, with
/// no facts and no payload yet.
fn blank(machine: u128, sequence: u64, name: &str) -> ensemblr_sync::wire::WireEvent {
    ensemblr_sync::wire::WireEvent {
        machine: concierge_core::MachineId::from_uuid(Uuid::from_u128(machine)),
        sequence,
        hlc: concierge_event::Hlc::new(1_700_000_000_000 + sequence, 0).to_packed(),
        task: Some(task_id().uuid()),
        scope: Some(task_id().uuid()),
        key: name.to_owned(),
        starts_task: false,
        invites: None,
        removes: None,
        sealed: Vec::new(),
        blobs: Vec::new(),
        tombstone: false,
        moved_in: false,
        payload: String::new(),
    }
}

/// `wire` with `event` encrypted under `key`, as a Machine that holds it
/// would send it.
fn sealed_under(
    mut wire: ensemblr_sync::wire::WireEvent,
    key: &ensemblr_crypto::EventKey,
    event: &Event,
) -> ensemblr_sync::wire::WireEvent {
    let sealed = key
        .seal(
            wire.machine.uuid(),
            wire.sequence,
            &wire.associated_data(),
            concierge_event::encode_event(event).unwrap().as_bytes(),
        )
        .unwrap();
    wire.payload = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, sealed);
    wire
}

/// A key `from` seals to `to` for `task_id()`'s `epoch`.
fn sealed_for(
    from: &AccountKeys,
    to: &AccountKeys,
    to_account: AccountId,
    epoch: u32,
    key: &ensemblr_crypto::EventKey,
) -> ensemblr_sync::wire::SealedKeyFor {
    let sealed = seal_task_key(from.pair(), &to.public(), task_id().uuid(), epoch, key).unwrap();
    ensemblr_sync::wire::SealedKeyFor {
        account: to_account,
        epoch,
        key: sealed.to_base64(),
    }
}

#[test]
fn a_collaborator_cant_hand_the_starter_a_key_for_her_own_task() {
    let (_directory, mut store) = ada();
    let (ada_keys, bo_keys) = (keys(1), keys(2));
    let task = task_id().uuid();
    let before: Vec<_> = {
        let reader = store.reader().unwrap();
        let keyring = Keyring::new(&reader, account(ADA), &ada_keys);
        outgoing(&store)
            .iter()
            .map(|event| keyring.seal(event).unwrap())
            .collect()
    };
    // Bo, a Collaborator, plants a key of his own for the next epoch,
    // sealed to Ada, in a removal encrypted with it.
    let planted = task_key(bo_keys.key(), task, 1);
    let mut wire = blank(0xb2, 1, "task:1");
    wire.removes = Some(account(EVE));
    wire.sealed = vec![sealed_for(&bo_keys, &ada_keys, account(ADA), 1, &planted)];
    let wire = sealed_under(wire, &planted, &message("Bo's"));
    {
        let reader = store.reader().unwrap();
        let mut keyring = Keyring::new(&reader, account(ADA), &ada_keys)
            .trusting(HashMap::from([(account(BO), bo_keys.public())]));
        assert_eq!(keyring.open_sealed([(&wire, account(BO))]).unwrap(), []);
        assert_eq!(keyring.open(&wire).unwrap(), None);
    }

    // A key the store holds for her Task anyway never replaces her own.
    store
        .keep_task_keys(
            account(ADA),
            &[TaskKey {
                task: task_id(),
                epoch: 0,
                key: task_key(bo_keys.key(), task, 0).to_base64(),
            }],
        )
        .unwrap();
    let reader = store.reader().unwrap();
    let keyring = Keyring::new(&reader, account(ADA), &ada_keys);
    let after: Vec<_> = outgoing(&store)
        .iter()
        .map(|event| keyring.seal(event).unwrap())
        .collect();
    assert_eq!(after, before);
}

#[test]
fn a_collaborator_who_didnt_start_the_task_hands_out_no_key() {
    let (_directory, store) = empty();
    let reader = store.reader().unwrap();
    let (ada_keys, bo_keys, eve_keys) = (keys(1), keys(2), keys(3));
    let task = task_id().uuid();
    let real = task_key(ada_keys.key(), task, 0);
    let mut start = blank(0xa2, 1, "task:0");
    start.starts_task = true;
    let start = sealed_under(start, &real, &message("Ada starts"));
    let mut invitation = blank(0xa2, 2, "task:0");
    invitation.invites = Some(account(BO));
    invitation.sealed = vec![sealed_for(&ada_keys, &bo_keys, account(BO), 0, &real)];
    let invitation = sealed_under(invitation, &real, &message("Ada invites Bo"));
    // Eve, another Collaborator, hands Bo a next epoch of her own.
    let planted = task_key(eve_keys.key(), task, 1);
    let mut planting = blank(0xe2, 1, "task:1");
    planting.removes = Some(account(0xc0));
    planting.sealed = vec![sealed_for(&eve_keys, &bo_keys, account(BO), 1, &planted)];
    let planting = sealed_under(planting, &planted, &message("Eve's"));

    let mut bo = Keyring::new(&reader, account(BO), &bo_keys).trusting(HashMap::from([
        (account(ADA), ada_keys.public()),
        (account(EVE), eve_keys.public()),
    ]));
    let kept = bo
        .open_sealed([
            (&start, account(ADA)),
            (&invitation, account(ADA)),
            (&planting, account(EVE)),
        ])
        .unwrap();

    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].epoch, 0);
    assert_eq!(bo.open(&planting).unwrap(), None);
    assert!(bo.open(&start).unwrap().is_some());
}
