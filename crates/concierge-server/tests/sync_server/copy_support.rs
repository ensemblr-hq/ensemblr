//! What the Published copy and removal tests share: copies to publish,
//! events to push, and a look at the server's blob files.

#![expect(
    clippy::unwrap_used,
    reason = "an unexpected answer should fail a test"
)]

use std::fs;
use std::path::Path;

use concierge_core::{Access, AccessLevel, AccountId, ApprovalMode, Name, SessionId, Task, TaskId};
use concierge_event::{
    BlobHash, BlobRef, Event, FileContent, FilesEvent, Hlc, ScratchFile, TaskEvent, encode_event,
};
use concierge_server::Clock as _;
use concierge_sync::wire::{
    EventBatch, MachineToken, PublishedCopy, PublishedCopyInfo, PublishedEntry, PublishedEntryKind,
    PublishedFile, WireEvent,
};
use uuid::Uuid;

use crate::support::{TestServer, machine};

pub(crate) const ADA: &str = "ada@example.com";
pub(crate) const BOB: &str = "bob@example.com";

pub(crate) fn task(n: u128) -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(n))
}

/// Uploads `bytes` as `token`'s blob.
pub(crate) fn upload(server: &TestServer, token: &MachineToken, bytes: &[u8]) -> BlobHash {
    let hash = BlobHash::of(bytes);
    let source = server.files().join(format!("upload-{hash}"));
    fs::write(&source, bytes).unwrap();
    server
        .run(server.client().put_blob(token, &hash, &source))
        .unwrap();
    hash
}

pub(crate) fn file(path: &str, bytes: &[u8], blob: Option<BlobHash>) -> PublishedFile {
    PublishedFile {
        path: path.to_owned(),
        size: bytes.len() as u64,
        blob,
    }
}

fn entry(kind: PublishedEntryKind) -> PublishedEntry {
    PublishedEntry {
        at: 1,
        subagent: None,
        kind,
    }
}

/// A copy of `id` where the user says `text` and Claude makes each of
/// `files`.
pub(crate) fn copy_of(id: TaskId, text: &str, files: Vec<PublishedFile>) -> PublishedCopy {
    let mut entries = vec![
        entry(PublishedEntryKind::UserMessage {
            text: text.to_owned(),
            sender: None,
        }),
        entry(PublishedEntryKind::ClaudeMessage {
            text: "Done.".to_owned(),
        }),
    ];
    entries.extend((0..files.len()).map(|file| {
        entry(PublishedEntryKind::Output {
            file: u32::try_from(file).unwrap(),
            created: true,
        })
    }));
    PublishedCopy {
        task: id,
        title: Some("A trip".to_owned()),
        working: false,
        entries,
        files,
    }
}

pub(crate) fn publish(
    server: &TestServer,
    token: &MachineToken,
    copy: &PublishedCopy,
) -> PublishedCopyInfo {
    server.run(server.client().publish(token, copy)).unwrap()
}

/// Whether the server keeps a file for the blob `hash`, whichever Account's.
pub(crate) fn on_disk(server: &TestServer, hash: &BlobHash) -> bool {
    fn find(directory: &Path, name: &str) -> bool {
        let Ok(entries) = fs::read_dir(directory) else {
            return false;
        };
        entries.flatten().any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                find(&path, name)
            } else {
                path.file_name().is_some_and(|found| found == name)
            }
        })
    }
    find(&server.blobs_dir(), &hash.to_string())
}

fn wire(server: &TestServer, writer: u128, sequence: u64, id: TaskId, event: &Event) -> WireEvent {
    WireEvent {
        machine: machine(writer),
        sequence,
        task: Some(id),
        hlc: Hlc::new(u64::try_from(server.clock.now()).unwrap(), 0).to_packed(),
        payload: encode_event(event).unwrap(),
    }
}

pub(crate) fn created(server: &TestServer, writer: u128, sequence: u64, id: TaskId) -> WireEvent {
    wire(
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

pub(crate) fn renamed(server: &TestServer, writer: u128, sequence: u64, id: TaskId) -> WireEvent {
    wire(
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

/// The Account `token`'s Machine is signed in to.
pub(crate) fn account_of(server: &TestServer, token: &MachineToken) -> AccountId {
    server.get("/v1/account", Some(token.as_str())).body["account"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

/// The event that invites `target`, the Account at `email`, to `id`.
pub(crate) fn invited(
    server: &TestServer,
    (writer, sequence): (u128, u64),
    id: TaskId,
    (target, email): (AccountId, &str),
) -> WireEvent {
    wire(
        server,
        writer,
        sequence,
        id,
        &Event::Task(TaskEvent::CollaboratorInvited {
            task: id,
            account: target,
            email: crate::support::address(email),
        }),
    )
}

/// An event that names `hash` in `id`'s Scratch.
pub(crate) fn scratch_stored(
    server: &TestServer,
    (writer, sequence): (u128, u64),
    id: TaskId,
    hash: BlobHash,
) -> WireEvent {
    wire(
        server,
        writer,
        sequence,
        id,
        &Event::Files(FilesEvent::ScratchStored {
            task: id,
            files: vec![ScratchFile {
                path: "notes.md".into(),
                content: FileContent::Stored(BlobRef { hash, size: 3 }),
            }],
        }),
    )
}

pub(crate) fn push(server: &TestServer, token: &MachineToken, events: Vec<WireEvent>) {
    server
        .run(server.client().push_events(token, &EventBatch { events }))
        .unwrap();
}
