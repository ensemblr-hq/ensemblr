use ensemblr_base::MachineId;
use ensemblr_event::{BlobHash, BlobRef, EventId};

use super::{BundleRecord, ContextContent, GitOid, SyncEvent, WorkspaceSync, fold};
use crate::events::WorkspaceEvent;
use crate::{BranchName, RepoPath};

fn machine(n: u128) -> MachineId {
    format!("00000000-0000-0000-0000-{n:012x}").parse().unwrap()
}

fn id(n: u128, sequence: u64) -> EventId {
    EventId {
        machine: machine(n),
        sequence,
    }
}

fn oid(digit: char) -> GitOid {
    GitOid::parse(&digit.to_string().repeat(40)).unwrap()
}

fn blob(bytes: &[u8]) -> BlobRef {
    BlobRef {
        hash: BlobHash::of(bytes),
        size: bytes.len() as u64,
        seal: None,
    }
}

fn part(part: u32) -> BundleRecord {
    BundleRecord {
        part,
        head: oid('a'),
        branch: BranchName::new("octocat/poulenc").unwrap(),
        base: None,
        wip: oid('b'),
        prerequisites: Vec::new(),
        refs: Vec::new(),
        chunks: vec![blob(&part.to_le_bytes())],
        size: 4,
    }
}

fn folded(events: &[(EventId, SyncEvent)]) -> WorkspaceSync {
    events
        .iter()
        .fold(WorkspaceSync::default(), |state, (id, event)| {
            fold(state, *id, event)
        })
}

#[test]
fn an_oid_is_forty_or_sixty_four_lowercase_hex_characters() {
    assert!(GitOid::parse(&"0".repeat(40)).is_ok());
    assert!(GitOid::parse(&"f".repeat(64)).is_ok());
    for text in ["", "--upload-pack=x", &"A".repeat(40), &"0".repeat(41)] {
        assert!(GitOid::parse(text).is_err(), "{text:?}");
    }
    assert!(serde_json::from_str::<GitOid>("\"-x\"").is_err());
}

#[test]
fn a_sync_event_rides_a_workspace_event_tagged_sync() {
    let event = WorkspaceEvent::Sync(SyncEvent::LeaseTaken {
        machine: machine(1),
        cut_off: None,
    });
    let text = serde_json::to_string(&event).unwrap();
    assert!(
        text.starts_with(r#"{"type":"sync","sync":"lease_taken""#),
        "{text}"
    );
    assert_eq!(
        serde_json::from_str::<WorkspaceEvent>(&text).unwrap(),
        event
    );
}

#[test]
fn a_release_frees_the_lease_and_a_part_zero_starts_the_chain_again() {
    let state = folded(&[
        (
            id(1, 1),
            SyncEvent::LeaseTaken {
                machine: machine(1),
                cut_off: None,
            },
        ),
        (id(1, 2), SyncEvent::BundleStored { bundle: part(0) }),
        (id(1, 3), SyncEvent::BundleStored { bundle: part(1) }),
        (
            id(2, 1),
            SyncEvent::HandOverAsked {
                machine: machine(2),
                name: "laptop".to_owned(),
                stop: false,
            },
        ),
    ]);
    assert_eq!(state.holder, Some(machine(1)));
    assert_eq!(state.chain.len(), 2);
    assert_eq!(
        state.wanted_by.as_ref().map(|asked| asked.machine),
        Some(machine(2))
    );

    let released = fold(
        state,
        id(1, 4),
        &SyncEvent::WorkspaceReleased {
            to: Some(machine(2)),
            bundle: part(0),
        },
    );
    assert_eq!(released.holder, None);
    assert_eq!(released.wanted_by, None);
    assert_eq!(released.chain, [part(0)]);
    assert!(
        released
            .latest
            .is_some_and(|latest| latest.released && latest.event == id(1, 4))
    );
}

#[test]
fn every_blob_an_event_names_is_listed_for_its_envelope() {
    let path = RepoPath::parse("plan.md").unwrap();
    let context = SyncEvent::ContextStored {
        files: vec![
            super::ContextFile {
                path: path.clone(),
                content: ContextContent::Stored {
                    blob: blob(b"plan"),
                },
            },
            super::ContextFile {
                path,
                content: ContextContent::TooLarge { size: 1 << 30 },
            },
        ],
    };
    assert_eq!(context.blobs(), [blob(b"plan")]);
    assert_eq!(
        SyncEvent::BundleStored { bundle: part(3) }.blobs(),
        part(3).chunks
    );
    assert_eq!(
        SyncEvent::CollaboratorRemoved {
            account: "00000000-0000-0000-0000-000000000005".parse().unwrap(),
        }
        .blobs(),
        Vec::<BlobRef>::new()
    );
}
