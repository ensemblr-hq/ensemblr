//! What the Published copy and removal tests share: copies to publish,
//! events to push, and a look at the server's blob files.

#![expect(
    clippy::unwrap_used,
    reason = "an unexpected answer should fail a test"
)]

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use concierge_core::{Access, AccessLevel, AccountId, ApprovalMode, Name, SessionId, Task, TaskId};
use concierge_event::{
    BlobHash, BlobRef, Event, FileContent, FilesEvent, Hlc, ScratchFile, TaskEvent,
};
use concierge_server::Clock as _;
use concierge_sync::wire::{
    EventBatch, MachineToken, PublishedCopyInfo, PublishedFile, PublishedUpload,
    PublishedUploadFile, WireEvent,
};
use uuid::Uuid;

use crate::envelope::sealed;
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

/// A new copy id: 32 bytes in URL-safe base64, a different one each call.
pub(crate) fn new_id() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let mut bytes = [0xAB_u8; 32];
    bytes[..4].copy_from_slice(&NEXT.fetch_add(1, Ordering::Relaxed).to_be_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

/// What stands in for a sealed page in these tests: the server can't tell
/// it from ciphertext, and keeps and serves it as it came.
pub(crate) fn sealed_page(text: &str) -> Vec<u8> {
    format!("{:>28}{text}", "nonce and tag").into_bytes()
}

/// A copy of `id` whose page says `text` and lists each of `files` that
/// has a blob, by its place.
pub(crate) fn copy_of(id: TaskId, text: &str, files: Vec<PublishedFile>) -> PublishedUpload {
    PublishedUpload {
        id: new_id(),
        task: id,
        document: STANDARD.encode(sealed_page(text)),
        files: files
            .into_iter()
            .zip(0_u32..)
            .filter_map(|(file, number)| file.blob.map(|blob| PublishedUploadFile { number, blob }))
            .collect(),
    }
}

pub(crate) fn publish(
    server: &TestServer,
    token: &MachineToken,
    copy: &PublishedUpload,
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
    let hlc = Hlc::new(u64::try_from(server.clock.now()).unwrap(), 0);
    let mut wire = sealed(machine(writer), sequence, hlc, event);
    wire.task = Some(id);
    wire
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
            public_key: None,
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
                content: FileContent::Stored(BlobRef {
                    hash,
                    size: 3,
                    seal: None,
                }),
            }],
        }),
    )
}

pub(crate) fn push(server: &TestServer, token: &MachineToken, events: Vec<WireEvent>) {
    server
        .run(server.client().push_events(token, &EventBatch { events }))
        .unwrap();
}
