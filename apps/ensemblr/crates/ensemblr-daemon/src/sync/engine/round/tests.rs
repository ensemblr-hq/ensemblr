//! A pull's local writes, on a store in a temporary directory.

use std::collections::HashMap;

use ensemblr_core::paths::Places;
use ensemblr_core::{AccountId, EmailAddress, MachineId};
use ensemblr_event::BlobHash;
use ensemblr_sync::wire::{Pulled, SharedEvent, WireEvent};
use uuid::Uuid;

use super::{Opened, take_in};
use crate::config::Config;
use crate::shared::Shared;

/// Another Account's event in the shared Workspace `task`, naming `blob`.
fn shared_event(task: Uuid, blob: BlobHash) -> SharedEvent {
    SharedEvent {
        event: WireEvent {
            machine: MachineId::from_uuid(Uuid::from_u128(7)),
            sequence: 1,
            hlc: 1,
            task: Some(task),
            scope: None,
            key: "k".to_owned(),
            starts_task: false,
            invites: None,
            removes: None,
            sealed: Vec::new(),
            blobs: vec![blob],
            tombstone: false,
            moved_in: false,
            payload: String::new(),
        },
        account: AccountId::from_uuid(Uuid::from_u128(8)),
        email: EmailAddress::parse("grace@example.com").unwrap(),
    }
}

#[tokio::test]
async fn a_shared_blobs_workspace_is_known_after_a_restart() {
    let temp = tempfile::tempdir().unwrap();
    let config = Config {
        harnesses: false,
        ..Config::new(Places::under(temp.path()))
    };
    let (task, blob) = (Uuid::now_v7(), BlobHash::of(b"a part of the Workspace"));
    let answer = Pulled {
        events: Vec::new(),
        more: false,
        yours: 0,
        shared: vec![shared_event(task, blob)],
        shared_through: Some(1),
        removed: Vec::new(),
        removals: Vec::new(),
        removed_through: None,
    };
    let opened = Opened {
        events: Vec::new(),
        ids: Vec::new(),
        waiting: Vec::new(),
        keys: Vec::new(),
        epochs: HashMap::new(),
    };
    let before = Shared::open(config.clone()).unwrap();
    take_in(&mut before.state.store(), &answer, &opened).unwrap();
    before.close();
    drop(before);

    // A daemon started again on the same places: nothing in memory.
    let after = Shared::open(config).unwrap();
    super::super::started(&after);
    assert_eq!(after.sync.engine.blob_subject(&blob), Some(task));
    assert_eq!(
        after.sync.engine.blob_subject(&BlobHash::of(b"other")),
        None
    );
    after.close();
}
