//! A stand-in daemon for the tests that need to see what the UI asks for:
//! `ensemblr-ui`'s [`FakeServer`], welcoming with Concierge's protocol
//! version, and this app's client and canned answers.

use std::ops::Deref;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use concierge_client::{Client, PROTOCOL_VERSION};
use ensemblr_ui::fake_daemon::{Answering, FakeServer};
pub(crate) use ensemblr_ui::fake_daemon::{PATIENCE, done, gate, wait_until};
use gpui::{Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::state::app::{AppState, ListFeed};

/// A daemon that answers on its socket until dropped.
pub(crate) struct FakeDaemon(FakeServer);

impl Deref for FakeDaemon {
    type Target = FakeServer;

    /// The shared server, for what the tests ask of it.
    fn deref(&self) -> &FakeServer {
        &self.0
    }
}

impl FakeDaemon {
    /// Starts answering. `respond` gets each request (the frame's `request`
    /// object) and returns the outcome; see [`done`] and [`refused`].
    pub(crate) fn start(respond: impl Fn(&Value) -> Value + Send + Sync + 'static) -> Self {
        Self::serving(respond, Answering::InTurn)
    }

    /// Starts answering each request with `respond` on a thread of its own, as
    /// the real daemon does, so one held answer doesn't hold back the next. A
    /// request is recorded as it arrives, before it is answered. Returns the
    /// running fake.
    pub(crate) fn start_concurrent(
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        Self::serving(respond, Answering::Concurrently)
    }

    /// Starts answering with `respond`, in the order `answering` says.
    fn serving(
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
        answering: Answering,
    ) -> Self {
        Self(FakeServer::start(
            "concierge-app-test",
            answering,
            |_hello| json!({"outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake"}),
            respond,
        ))
    }

    /// A client connected to this fake, with `runtime` running its I/O.
    /// Its answers wake GPUI from other threads, which the test executor
    /// would take for a test that isn't deterministic, so this tells `cx` to
    /// expect them.
    pub(crate) fn client(&self, runtime: &Runtime, cx: &TestAppContext) -> Client {
        cx.executor().allow_parking();
        runtime
            .block_on(Client::connect(self.socket(), "concierge-app tests"))
            .expect("the fake daemon welcomes the client")
    }

    /// Connects `app` to this fake, as the daemon answering with no Tasks
    /// does, with `runtime` running its I/O.
    pub(crate) fn connect(
        &self,
        app: &Entity<AppState>,
        runtime: &Runtime,
        cx: &mut TestAppContext,
    ) {
        let client = self.client(runtime, cx);
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        });
    }
}

/// The outcome of a request the daemon refused.
pub(crate) fn refused(kind: &str, message: &str) -> Value {
    json!({"err": {"kind": kind, "message": message}})
}

/// A daemon that holds its answer to a message until the test sends on the
/// returned channel, then refuses it saying "the Task is busy"; and whether
/// the message has arrived.
pub(crate) fn refusing_when_released() -> (FakeDaemon, Sender<()>, Arc<AtomicBool>) {
    answering_when_released(refused("invalid_request", "the Task is busy"))
}

/// A daemon that holds its answer to a message until the test sends on the
/// returned channel, then takes it; and whether the message has arrived.
pub(crate) fn accepting_when_released() -> (FakeDaemon, Sender<()>, Arc<AtomicBool>) {
    answering_when_released(done())
}

/// A daemon that answers a message with `outcome` once the test sends on the
/// returned channel; and whether the message has arrived.
fn answering_when_released(outcome: Value) -> (FakeDaemon, Sender<()>, Arc<AtomicBool>) {
    let (release, hold) = gate();
    let arrived = Arc::new(AtomicBool::new(false));
    let arrival = Arc::clone(&arrived);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("send_message") => {
            arrival.store(true, Ordering::SeqCst);
            hold();
            outcome.clone()
        }
        _ => refused("unsupported", "not in this test"),
    });
    (fake, release, arrived)
}

/// The outcome of a `storage` request that measured `report`.
pub(crate) fn storage(report: &Value) -> Value {
    json!({"ok": {"type": "storage", "report": report}})
}

/// The outcome of a `task_storage` request that found `task`.
pub(crate) fn task_storage(task: &Value) -> Value {
    json!({"ok": {"type": "task_storage", "task": task}})
}

/// The outcome of a `trash_files` request that moved `trashed`, taking
/// `freed` bytes, left each of `refused` with its reason, and measured
/// `report` afterwards.
pub(crate) fn trashed(
    trashed: &[&str],
    freed: u64,
    refused: &[(&str, &str)],
    report: &Value,
) -> Value {
    let refused: Vec<Value> = refused
        .iter()
        .map(|(path, reason)| json!({"path": path, "reason": reason}))
        .collect();
    json!({"ok": {"type": "trashed", "outcome": {
        "trashed": trashed,
        "freed": freed,
        "refused": refused,
        "report": report,
    }}})
}

/// A `StorageItem` as the daemon sends it: `kind` is its tagged kind, such
/// as `{"type": "scratch", "attachments": 0}`.
pub(crate) fn storage_item(path: &str, kind: &Value, size: u64, cleanup: bool) -> Value {
    json!({
        "path": path,
        "kind": kind,
        "exists": true,
        "directory": kind["type"] == "scratch",
        "size": size,
        "removable": true,
        "cleanup": cleanup,
    })
}

/// The outcome of a `find_files` request that found `found`, each a path
/// in the Task's Scratch, shown and mentioned as it is given.
pub(crate) fn files(found: &[&str]) -> Value {
    let files: Vec<Value> = found
        .iter()
        .map(|file| {
            json!({
                "path": format!("/scratch/{file}"),
                "place": "scratch",
                "shown": file,
                "mention": file,
            })
        })
        .collect();
    json!({"ok": {"type": "files", "files": files}})
}
