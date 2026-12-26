//! A stand-in daemon for the tests that need to see what the UI asks for.
//!
//! It speaks the wire protocol (ADR 0012) as plain JSON over a Unix socket
//! in the temp directory: it welcomes any client, records every request,
//! answers each with what the test says, and pushes updates to the
//! subscriptions the test names. The UI depends on `concierge-client` only,
//! never on the protocol crate, so the frames here are written by hand.

use std::io::{self, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use concierge_client::{Client, PROTOCOL_VERSION};
use gpui::TestAppContext;
use serde_json::{Value, json};
use tokio::runtime::Runtime;

/// How the fake answers a request: the `outcome` of its response frame.
type Responder = dyn Fn(&Value) -> Value + Send + Sync;

/// How often the listener looks for a new client or for being dropped.
const POLL: Duration = Duration::from_millis(5);

/// How long [`wait_until`] waits for the fake's answers to come back.
pub(crate) const PATIENCE: Duration = Duration::from_secs(10);

/// Gives every fake its own socket.
static NEXT: AtomicU32 = AtomicU32::new(0);

/// A daemon that answers on its socket until dropped.
pub(crate) struct FakeDaemon {
    socket: PathBuf,
    requests: Arc<Mutex<Vec<Value>>>,
    streams: Arc<Mutex<Vec<UnixStream>>>,
    stopped: Arc<AtomicBool>,
}

impl FakeDaemon {
    /// Starts answering. `respond` gets each request (the frame's `request`
    /// object) and returns the outcome; see [`done`] and [`refused`].
    pub(crate) fn start(respond: impl Fn(&Value) -> Value + Send + Sync + 'static) -> Self {
        Self::serving(respond, false)
    }

    /// Starts answering each request on a thread of its own, as the real
    /// daemon does, so one held answer doesn't hold back the next. A request
    /// is recorded as it arrives, before it is answered.
    pub(crate) fn start_concurrent(
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        Self::serving(respond, true)
    }

    fn serving(
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
        concurrent: bool,
    ) -> Self {
        let socket = std::env::temp_dir().join(format!(
            "concierge-app-test-{}-{}.sock",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _stale = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("the test socket can be bound");
        listener
            .set_nonblocking(true)
            .expect("the listener can poll");
        let fake = Self {
            socket,
            requests: Arc::default(),
            streams: Arc::default(),
            stopped: Arc::default(),
        };
        let respond: Arc<Responder> = Arc::new(respond);
        let (requests, streams, stopped) = (
            Arc::clone(&fake.requests),
            Arc::clone(&fake.streams),
            Arc::clone(&fake.stopped),
        );
        thread::spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(false).expect("the stream can block");
                        let writer = stream.try_clone().expect("the stream can be shared");
                        streams
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(writer);
                        let (requests, streams, respond) = (
                            Arc::clone(&requests),
                            Arc::clone(&streams),
                            Arc::clone(&respond),
                        );
                        thread::spawn(move || {
                            if concurrent {
                                serve_concurrently(stream, &requests, &streams, &respond);
                            } else {
                                serve(stream, &requests, &streams, &*respond);
                            }
                        });
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => thread::sleep(POLL),
                    Err(_) => return,
                }
            }
        });
        fake
    }

    /// A client connected to this fake, with `runtime` running its I/O.
    /// Its answers wake GPUI from other threads, which the test executor
    /// would take for a test that isn't deterministic, so this tells it to
    /// expect them.
    pub(crate) fn client(&self, runtime: &Runtime, cx: &TestAppContext) -> Client {
        cx.executor().allow_parking();
        runtime
            .block_on(Client::connect(&self.socket, "concierge-app tests"))
            .expect("the fake daemon welcomes the client")
    }

    /// Every request so far, oldest first, whose `type` is `kind`.
    pub(crate) fn requests(&self, kind: &str) -> Vec<Value> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|frame| frame["request"]["type"] == kind)
            .map(|frame| frame["request"].clone())
            .collect()
    }

    /// The id of the latest request whose `type` is `kind`: for a
    /// subscription, what its updates are sent under.
    pub(crate) fn id_of(&self, kind: &str) -> Option<u64> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .rev()
            .find(|frame| frame["request"]["type"] == kind)
            .and_then(|frame| frame["id"].as_u64())
    }

    /// Sends `update` to the subscription `subscription` on every connection.
    pub(crate) fn push(&self, subscription: u64, update: &Value) {
        let frame = json!({"frame": "update", "subscription": subscription, "update": update});
        for stream in self
            .streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter_mut()
        {
            let _closed = write_frame(stream, &frame);
        }
    }
}

impl Drop for FakeDaemon {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        for stream in self
            .streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            let _closed = stream.shutdown(std::net::Shutdown::Both);
        }
        let _gone = std::fs::remove_file(&self.socket);
    }
}

/// Runs the app until `done` holds. The fake answers on threads of its own
/// and the client reads on the I/O runtime, so the answers reach GPUI's test
/// executor in real time, not as soon as it parks.
pub(crate) fn wait_until(
    cx: &mut TestAppContext,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    let started = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(started.elapsed() < PATIENCE, "the app never got there");
        thread::sleep(POLL);
    }
}

/// Holds a fake daemon's answer until the test lets it go.
///
/// Returns the test's end and the handler's: a call of the second waits
/// until the test sends on the first, which lets one call through, or drops
/// it, which lets every call through, so a failing test doesn't hang. A call
/// gives up after [`PATIENCE`].
pub(crate) fn gate() -> (Sender<()>, impl Fn() + Send + Sync + 'static) {
    let (release, receiver) = mpsc::channel();
    let receiver = Mutex::new(receiver);
    let hold = move || {
        let _released = receiver
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv_timeout(PATIENCE);
    };
    (release, hold)
}

/// The outcome of a request that did what it asked.
pub(crate) fn done() -> Value {
    json!({"ok": {"type": "done"}})
}

/// The outcome of a request the daemon refused.
pub(crate) fn refused(kind: &str, message: &str) -> Value {
    json!({"err": {"kind": kind, "message": message}})
}

/// A daemon that holds its answer to a message until the test sends on the
/// returned channel, then refuses it saying "the Task is busy"; and whether
/// the message has arrived.
pub(crate) fn refusing_when_released() -> (FakeDaemon, Sender<()>, Arc<AtomicBool>) {
    let (release, hold) = gate();
    let arrived = Arc::new(AtomicBool::new(false));
    let arrival = Arc::clone(&arrived);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("send_message") => {
            arrival.store(true, Ordering::SeqCst);
            hold();
            refused("invalid_request", "the Task is busy")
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
/// as `{"type": "scratch"}`.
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

/// Welcomes one client, then answers its requests until it goes.
fn serve(
    mut stream: UnixStream,
    requests: &Mutex<Vec<Value>>,
    streams: &Mutex<Vec<UnixStream>>,
    respond: &Responder,
) {
    if read_frame(&mut stream).is_none() {
        return;
    }
    let welcome = json!({"outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake"});
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    if write_frame(&mut writer, &welcome).is_err() {
        return;
    }
    while let Some(frame) = read_frame(&mut stream) {
        let outcome = respond(&frame["request"]);
        let response = json!({"frame": "response", "id": frame["id"], "outcome": outcome});
        requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(frame);
        // Writes share the pushing side's lock so frames never interleave.
        let _held = streams.lock().unwrap_or_else(PoisonError::into_inner);
        if write_frame(&mut writer, &response).is_err() {
            return;
        }
    }
}

/// Welcomes one client, then answers each of its requests on a thread of
/// its own until it goes.
fn serve_concurrently(
    mut stream: UnixStream,
    requests: &Mutex<Vec<Value>>,
    streams: &Arc<Mutex<Vec<UnixStream>>>,
    respond: &Arc<Responder>,
) {
    if read_frame(&mut stream).is_none() {
        return;
    }
    let welcome = json!({"outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake"});
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    if write_frame(&mut writer, &welcome).is_err() {
        return;
    }
    while let Some(frame) = read_frame(&mut stream) {
        requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(frame.clone());
        let Ok(mut writer) = stream.try_clone() else {
            return;
        };
        let (streams, respond) = (Arc::clone(streams), Arc::clone(respond));
        thread::spawn(move || {
            let outcome = respond(&frame["request"]);
            let response = json!({"frame": "response", "id": frame["id"], "outcome": outcome});
            let _held = streams.lock().unwrap_or_else(PoisonError::into_inner);
            let _closed = write_frame(&mut writer, &response);
        });
    }
}

/// One frame: a 4-byte big-endian length, then that much JSON.
fn read_frame(stream: &mut UnixStream) -> Option<Value> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).ok()?;
    let mut body = vec![0; usize::try_from(u32::from_be_bytes(length)).ok()?];
    stream.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn write_frame(stream: &mut UnixStream, frame: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(frame).map_err(io::Error::other)?;
    let length = u32::try_from(body.len()).map_err(io::Error::other)?;
    stream.write_all(&length.to_be_bytes())?;
    stream.write_all(&body)
}
