use std::collections::HashMap;

use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::sync::SyncEvent;
use ensemblr_core::{
    AccountId, BoardColumn, BranchName, EmailAddress, MachineId, NameState, Ownership, Source,
    WorkspaceName,
};
use ensemblr_crypto::{AccountKey, CollaboratorKeyPair, seal_task_key, subject_key};
use ensemblr_event::{EventId, Hlc, Recorded, Subject};
use ensemblr_sync::wire::SealedKeyFor;
use uuid::Uuid;

use super::{Facts, Keyring, facts_of, key_name, parse_key};

const WORKSPACE: Uuid = Uuid::from_u128(0x3e5e);

fn account() -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(1))
}

fn subject() -> Subject {
    Subject {
        kind: events::WORKSPACE,
        id: WORKSPACE,
    }
}

fn recorded(sequence: u64, event: &WorkspaceEvent) -> Recorded<String> {
    Recorded {
        id: EventId {
            machine: MachineId::from_uuid(Uuid::from_u128(7)),
            sequence,
        },
        at: Hlc::new(1_760_000_000_000, 3),
        subject: Some(subject()),
        payload: ensemblr_event::to_json(event).unwrap(),
    }
}

fn created() -> WorkspaceEvent {
    WorkspaceEvent::Created {
        project: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
        name: WorkspaceName::new("poulenc").unwrap(),
        naming: NameState::default(),
        branch: BranchName::new("octocat/poulenc").unwrap(),
        ownership: Ownership::Cut,
        base: None,
        source: Source::DefaultBranch,
        column: BoardColumn::InProgress,
    }
}

fn invited(who: AccountId) -> WorkspaceEvent {
    WorkspaceEvent::Sync(SyncEvent::CollaboratorInvited {
        account: who,
        email: EmailAddress::parse("bob@example.com").unwrap(),
        fingerprint: "0123".to_owned(),
    })
}

#[test]
fn a_key_id_names_the_subjects_kind_and_epoch_and_an_unknown_one_reads_as_none() {
    assert_eq!(key_name(Some(subject()), 3), "ensemblr/workspace@3");
    assert_eq!(key_name(None, 0), "ensemblr@0");
    assert_eq!(
        parse_key("ensemblr/workspace@3"),
        Some((Some(events::WORKSPACE), 3))
    );
    assert_eq!(
        parse_key("ensemblr/project@0"),
        Some((Some(events::PROJECT), 0))
    );
    assert_eq!(parse_key("ensemblr@0"), Some((None, 0)));
    assert_eq!(parse_key("ensemblr/robot@0"), None);
    assert_eq!(parse_key("task:0"), None);
    assert_eq!(parse_key("ensemblr/workspace@x"), None);
}

#[test]
fn a_workspaces_start_and_invitations_say_so_in_the_envelope() {
    let bob = AccountId::from_uuid(Uuid::from_u128(2));
    assert_eq!(
        facts_of(&recorded(1, &created())),
        Facts {
            starts_task: true,
            ..Facts::default()
        }
    );
    let facts = facts_of(&recorded(2, &invited(bob)));
    assert_eq!(facts.invites, Some(bob));
    assert!(!facts.starts_task);
    let removed = WorkspaceEvent::Sync(SyncEvent::CollaboratorRemoved { account: bob });
    assert_eq!(facts_of(&recorded(3, &removed)).removes, Some(bob));
}

#[test]
fn an_event_sealed_here_opens_with_the_same_account_key_and_seals_the_same_bytes_again() {
    let key = AccountKey::from_bytes([4; 32]);
    let pair = CollaboratorKeyPair::of(&key);
    let keyring = Keyring::new((account(), &key, &pair), HashMap::new());
    let event = recorded(1, &created());

    let wire = keyring.seal(&event, 0, Vec::new()).unwrap();

    assert_eq!(wire.key, "ensemblr/workspace@0");
    assert_eq!((wire.task, wire.scope), (Some(WORKSPACE), Some(WORKSPACE)));
    assert!(wire.starts_task);
    assert!(!wire.payload.contains("poulenc"));
    assert_eq!(keyring.seal(&event, 0, Vec::new()).unwrap(), wire);
    assert_eq!(keyring.open(&wire), Some(event));
    // Another Account's key, another epoch, a changed envelope: no.
    let other = AccountKey::from_bytes([5; 32]);
    let other_pair = CollaboratorKeyPair::of(&other);
    let stranger = Keyring::new((account(), &other, &other_pair), HashMap::new());
    assert_eq!(stranger.open(&wire), None);
    let mut moved = wire.clone();
    moved.key = "ensemblr/workspace@1".to_owned();
    assert_eq!(keyring.open(&moved), None);
    let mut tombstone = wire;
    tombstone.tombstone = true;
    assert_eq!(keyring.open(&tombstone), None);
}

#[test]
fn a_collaborator_opens_the_owners_events_with_the_key_the_invitation_seals_to_it() {
    let (ada_key, bob_key) = (
        AccountKey::from_bytes([4; 32]),
        AccountKey::from_bytes([6; 32]),
    );
    let (ada_pair, bob_pair) = (
        CollaboratorKeyPair::of(&ada_key),
        CollaboratorKeyPair::of(&bob_key),
    );
    let bob = AccountId::from_uuid(Uuid::from_u128(2));
    let ada = Keyring::new((account(), &ada_key, &ada_pair), HashMap::new());
    let workspace_key = subject_key(&ada_key, "ensemblr/workspace", WORKSPACE, 0);
    let sealed = vec![SealedKeyFor {
        account: bob,
        epoch: 0,
        key: seal_task_key(&ada_pair, &bob_pair.public(), WORKSPACE, 0, &workspace_key)
            .unwrap()
            .to_base64(),
    }];
    let invitation = ada.seal(&recorded(2, &invited(bob)), 0, sealed).unwrap();
    let later = ada.seal(&recorded(3, &created()), 0, Vec::new()).unwrap();
    let mut keyring = Keyring::new((bob, &bob_key, &bob_pair), HashMap::new());
    assert_eq!(keyring.open(&later), None);

    // Not from the Account that sealed them, or for a Workspace Bob
    // started: no keys.
    assert_eq!(
        keyring.unseal(&invitation, &bob_pair.public(), false).len(),
        0
    );
    assert_eq!(
        keyring.unseal(&invitation, &ada_pair.public(), true).len(),
        0
    );
    let opened = keyring.unseal(&invitation, &ada_pair.public(), false);

    assert_eq!(opened.len(), 1);
    assert_eq!(keyring.held_epoch(WORKSPACE), Some(0));
    assert!(keyring.open(&later).is_some());
    assert!(keyring.open(&invitation).is_some());
}
