//! Events as a Machine sends them: an envelope the server reads and a
//! payload it doesn't (ADR 0098). The payload here is the event's JSON in
//! base64, under the key `"plain"`, as the daemon sends it before it
//! encrypts.

#![expect(
    clippy::unwrap_used,
    reason = "a payload that doesn't encode should fail the test"
)]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use concierge_core::{MachineId, TaskId};
use concierge_event::{BlobHash, Event, FileContent, FilesEvent, Hlc, TaskEvent, encode_event};
use concierge_sync::wire::WireEvent;
use uuid::Uuid;

/// An event with an envelope that says nothing but who wrote it and when:
/// the server can only store it.
pub(crate) fn opaque(machine: MachineId, sequence: u64, hlc: Hlc, payload: &[u8]) -> WireEvent {
    WireEvent {
        machine,
        sequence,
        hlc: hlc.to_packed(),
        task: None,
        scope: None,
        key: "plain".to_owned(),
        starts_task: false,
        invites: None,
        removes: None,
        sealed: Vec::new(),
        blobs: Vec::new(),
        tombstone: false,
        payload: STANDARD.encode(payload),
    }
}

/// `event` as the daemon sends it: the facts the server needs in the
/// envelope, the JSON in the payload.
pub(crate) fn sealed(machine: MachineId, sequence: u64, hlc: Hlc, event: &Event) -> WireEvent {
    let task = event.task();
    let (starts_task, invites, removes) = match event {
        Event::Task(TaskEvent::Created(_)) => (true, None, None),
        Event::Task(TaskEvent::CollaboratorInvited { account, .. }) => {
            (false, Some(*account), None)
        }
        Event::Task(TaskEvent::CollaboratorRemoved { account, .. }) => {
            (false, None, Some(*account))
        }
        _ => (false, None, None),
    };
    WireEvent {
        task,
        scope: task.map(TaskId::uuid),
        starts_task,
        invites,
        removes,
        blobs: blobs(event),
        ..opaque(
            machine,
            sequence,
            hlc,
            encode_event(event).unwrap().as_bytes(),
        )
    }
}

/// The blobs a `files` event names.
pub(crate) fn blobs(event: &Event) -> Vec<BlobHash> {
    match event {
        Event::Files(FilesEvent::ScratchStored { files, .. }) => files
            .iter()
            .filter_map(|file| match &file.content {
                FileContent::Stored(blob) => Some(blob.hash),
                _ => None,
            })
            .collect(),
        Event::Files(FilesEvent::SessionStored { blob, .. }) => vec![blob.hash],
        _ => Vec::new(),
    }
}

/// A scope that is no Task's: a Project's id, say.
pub(crate) fn scope(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
