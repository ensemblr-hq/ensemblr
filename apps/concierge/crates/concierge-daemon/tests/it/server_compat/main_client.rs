//! What a Machine running Concierge's `master` (commit b4ff6402) sends and
//! gets back, pinned in `tests/fixtures/main_client/` before the log moved
//! to `ensemblr-event` and `ensemblr-log` (TSC-315). A server built from
//! here must answer those requests as `master`'s did, so Machines that
//! haven't updated keep syncing.
//!
//! The ignored `record_main_client` wrote the requests with `master`'s
//! wire types and the answers `master`'s server gave, run from a copy of
//! `master`; never run it again to make this test pass. The checker sends
//! the requests as JSON, so none of this branch's wire types is involved.

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use std::fs;
use std::path::{Path, PathBuf};

use concierge_core::{
    Access, AccessLevel, ApprovalMode, Name, Project, ProjectId, SessionId, Task, TaskId,
};
use concierge_event::{
    BlobHash, BlobRef, Event, FilesEvent, Hlc, ProjectEvent, TaskActivity, TaskEvent,
};
use ensemblr_sync::wire::{BlobList, EventBatch, PullRequest};
use serde_json::{Value, json};
use uuid::Uuid;

use super::envelope::{opaque, sealed};
use super::support::{TestServer, machine};

const ADA: &str = "ada@example.com";

/// Each exchange: its name, the path, and which of the Account's two
/// Machines sends it, in the order they are sent.
const EXCHANGES: [(&str, &str, u128); 3] = [
    ("push", "/v1/events", 1),
    ("missing", "/v1/blobs/missing", 1),
    ("pull", "/v1/events/pull", 2),
];

pub(crate) fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/server_compat/fixtures/main_client")
}

pub(crate) fn read(directory: &Path, name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(directory.join(name)).unwrap()).unwrap()
}

/// Sends every exchange's request from `requests` to a new server, as the
/// Machines of one Account, and answers what the server said to each.
fn exchange(requests: impl Fn(&str) -> Value) -> Vec<(&'static str, Value)> {
    exchange_on(&TestServer::start(), ADA, requests)
}

/// The same on `server`, as the Machines of `email`'s Account.
pub(crate) fn exchange_on(
    server: &TestServer,
    email: &str,
    requests: impl Fn(&str) -> Value,
) -> Vec<(&'static str, Value)> {
    let tokens = [
        server.sign_in(email, machine(1)),
        server.sign_in(email, machine(2)),
    ];
    EXCHANGES
        .into_iter()
        .map(|(name, path, from)| {
            let token = &tokens[usize::try_from(from - 1).unwrap()];
            let answer = server.post_as(path, token, &requests(name));
            (
                name,
                json!({ "status": answer.status, "body": answer.body }),
            )
        })
        .collect()
}

#[test]
fn a_server_from_here_answers_a_machine_running_main_as_mains_did() {
    let directory = fixtures();

    let answers = exchange(|name| read(&directory, &format!("{name}.request.json")));

    answered_as_main_was(&answers);
}

/// Fails unless `answers` are what `master`'s server answered.
pub(crate) fn answered_as_main_was(answers: &[(&'static str, Value)]) {
    let directory = fixtures();
    for (name, answer) in answers {
        let expected = read(&directory, &format!("{name}.response.json"));
        assert_eq!(answer, &expected, "{name} is answered otherwise");
    }
    let pushed = read(&directory, "push.request.json");
    let pulled = &answers[2].1["body"];
    let payloads = |events: &Value| -> Vec<Value> {
        events
            .as_array()
            .unwrap()
            .iter()
            .map(|event| event["payload"].clone())
            .collect()
    };
    assert_eq!(payloads(&pulled["events"]), payloads(&pushed["events"]));
}

/// The events Machine 1 pushes: a Task started, its message and transcript, a
/// Project, and an event of a kind no Concierge knows yet. Returns the batch and
/// the hash of the transcript's blob.
fn batch() -> (EventBatch, BlobHash) {
    let task = TaskId::from_uuid(Uuid::from_u128(9));
    let transcript = BlobHash::of(b"transcript");
    let events: [Event; 4] = [
        TaskEvent::Created(Task::new(
            task,
            SessionId::from_uuid(Uuid::from_u128(10)),
            Access::new(AccessLevel::FolderAccess),
            ApprovalMode::Ask,
        ))
        .into(),
        TaskActivity::Message {
            task,
            author: concierge_event::Author::User,
            text: "Plan the trip".to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            subagent: None,
        }
        .into(),
        Event::Files(FilesEvent::SessionStored {
            task,
            session: SessionId::from_uuid(Uuid::from_u128(10)),
            part: 0,
            blob: BlobRef {
                hash: transcript,
                size: 10,
                seal: None,
            },
        }),
        ProjectEvent::Created(Project::new(
            ProjectId::from_uuid(Uuid::from_u128(11)),
            Name::new("Journal").unwrap(),
        ))
        .into(),
    ];
    let at = |n: u64| Hlc::new(1_760_000_000_000 + n, 0);
    let mut wire: Vec<_> = (1_u64..)
        .zip(&events)
        .map(|(sequence, event)| sealed(machine(1), sequence, at(sequence), event))
        .collect();
    wire.push(opaque(
        machine(1),
        5,
        at(5),
        br#"{"group":"calendar","kind":"booked","at":"tomorrow"}"#,
    ));
    (EventBatch { events: wire }, transcript)
}

/// Writes the requests and `master`'s answers into
/// `$CONCIERGE_WRITE_FIXTURES`, an absolute directory, and does nothing
/// without it. Run once, from a copy of `master` with this file and its
/// `mod` line copied in: `CONCIERGE_WRITE_FIXTURES=<dir> cargo nextest run
/// -p concierge-server --run-ignored only -E 'test(record_main_client)'`.
#[test]
#[ignore = "writes the fixtures, which are made once, from master"]
fn record_main_client() {
    let Some(out) = std::env::var_os("CONCIERGE_WRITE_FIXTURES") else {
        return;
    };
    let out = PathBuf::from(out);
    assert!(out.is_absolute(), "give an absolute directory");
    fs::create_dir_all(&out).unwrap();
    let (batch, transcript) = batch();
    let request = |name: &str| match name {
        "push" => serde_json::to_value(&batch).unwrap(),
        "missing" => serde_json::to_value(BlobList {
            hashes: vec![transcript, BlobHash::of(b"never stored")],
        })
        .unwrap(),
        "pull" => serde_json::to_value(PullRequest {
            holds: Vec::new(),
            shared_applied: None,
            removed_after: None,
        })
        .unwrap(),
        _ => unreachable!("no such exchange"),
    };

    let answers = exchange(request);

    let write = |name: String, value: &Value| {
        fs::write(
            out.join(name),
            serde_json::to_string_pretty(value).unwrap() + "\n",
        )
        .unwrap();
    };
    for (name, answer) in &answers {
        write(format!("{name}.request.json"), &request(name));
        write(format!("{name}.response.json"), answer);
    }
}
