//! A daemon on a Unix socket, written by hand, for the tests that need to
//! see the app's requests (Concierge's pattern; phase 7, Builder B).
//!
//! It speaks the wire protocol as plain JSON over a socket in the temp
//! directory: it welcomes any client, records every request, answers each
//! with what the test says, and pushes updates to the subscriptions the
//! test names. The app depends on `ensemblr-client` only, never on the
//! protocol crate, so the frames here are written by hand.

pub(crate) mod activity;
pub(crate) mod cloning;

use std::io::{self, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use ensemblr_client::PROTOCOL_VERSION;
use gpui::TestAppContext;
use serde_json::{Value, json};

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
    /// Starts answering. `respond` gets each request (the frame's
    /// `request` object) and returns the outcome; see [`done`].
    pub(crate) fn start(respond: impl Fn(&Value) -> Value + Send + Sync + 'static) -> Self {
        Self::start_with_offer(false, respond)
    }

    /// Welcomes desktop clients with a cutover offer when `pending` is true.
    /// Returns the fake daemon using `respond` for its requests.
    pub(crate) fn start_with_offer(
        pending: bool,
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        let socket = std::env::temp_dir().join(format!(
            "ensemblr-app-test-{}-{}.sock",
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
                            serve(stream, &requests, &streams, &*respond, pending);
                        });
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => thread::sleep(POLL),
                    Err(_) => return,
                }
            }
        });
        fake
    }

    /// Its socket.
    pub(crate) fn socket(&self) -> &Path {
        &self.socket
    }

    /// Lets the app's client answers wake GPUI's test executor from other
    /// threads.
    pub(crate) fn allow(cx: &TestAppContext) {
        cx.executor().allow_parking();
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

    /// Sends integrations `info` to every recorded integrations subscription; returns nothing.
    pub(crate) fn integrations_changed(&self, info: &Value) {
        let ids = self
            .requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|frame| frame["request"]["integrations"] == "subscribe")
            .map(|frame| frame["id"].clone())
            .collect::<Vec<_>>();
        let mut streams = self.streams.lock().unwrap_or_else(PoisonError::into_inner);
        for stream in streams.iter_mut() {
            for id in &ids {
                write_frame(stream, &json!({"frame":"update", "subscription":id, "update": {"type":"integrations", "integrations":"changed", "info":info}})).expect("the test feed accepts an update");
            }
        }
    }

    /// Drops every connection, as a daemon that restarts would.
    pub(crate) fn drop_connections(&self) {
        let mut streams = self.streams.lock().unwrap_or_else(PoisonError::into_inner);
        for stream in streams.iter() {
            let _closed = stream.shutdown(std::net::Shutdown::Both);
        }
        streams.clear();
    }
}

impl Drop for FakeDaemon {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.drop_connections();
        let _gone = std::fs::remove_file(&self.socket);
    }
}

/// Runs the app until `done` holds. The fake answers on threads of its own
/// and the client reads on the I/O runtime, so the answers reach GPUI's
/// test executor in real time, not as soon as it parks.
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

/// Waits until `window` has no dialog open, answers included.
#[cfg(test)]
pub(crate) fn wait_closed(window: &mut gpui::VisualTestContext) {
    use gpui::AppContext as _;
    use gpui_component::WindowExt as _;

    let handle = window.update(|window, _| window.window_handle());
    wait_until(window, |cx| {
        !cx.update_window(handle, |_, window, cx| window.has_active_dialog(cx))
            .expect("the window stays")
    });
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

/// The outcome of an integrations overview holding one connected Linear
/// account per `linear` and Kaneo account per `kaneo`, each an account number
/// and its organization's id.
pub(crate) fn overview(linear: &[(u128, &str)], kaneo: &[(u128, &str)]) -> Value {
    let id = |number: u128| uuid::Uuid::from_u128(number).to_string();
    let linear: Vec<Value> = linear
        .iter()
        .map(|(number, organization)| {
            json!({"id": id(*number), "organization": organization,
                "organization_name": organization, "url_key": organization,
                "viewer_name": "Ada", "state": "connected"})
        })
        .collect();
    let kaneo: Vec<Value> = kaneo
        .iter()
        .map(|(number, organization)| {
            json!({"id": id(*number), "state": {"state": "connected"},
                "organizations": [{"id": organization}]})
        })
        .collect();
    json!({"ok": {"type": "integrations", "integrations": "info", "info": {
        "keyring": {"keyring": "memory"}, "linear_client_id": true,
        "linear": linear, "kaneo": kaneo, "infisical": [],
    }}})
}

/// The outcome of a summaries subscription that starts from `workspaces`.
pub(crate) fn subscribed(projects: &Value, workspaces: &Value) -> Value {
    json!({"ok": {
        "type": "workspaces_subscribed",
        "projects": projects,
        "workspaces": workspaces,
        "sessions": [],
        "harnesses": [],
    }})
}

/// Welcomes the client on `stream` using `pending` and answers through `respond`.
/// Records each request frame in `requests` before it is answered, and serializes response writes with
/// the push side through the `streams` lock so frames never interleave.
fn serve(
    mut stream: UnixStream,
    requests: &Mutex<Vec<Value>>,
    streams: &Mutex<Vec<UnixStream>>,
    respond: &Responder,
    pending: bool,
) {
    let Some(hello) = read_frame(&mut stream) else {
        return;
    };
    let welcome = json!({
        "outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake",
        "cutover_review_pending": pending && hello["offer_cutover_review"] == true,
    });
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
        let outcome = respond(&frame["request"]);
        let response = json!({"frame": "response", "id": frame["id"], "outcome": outcome});
        let _held = streams.lock().unwrap_or_else(PoisonError::into_inner);
        if write_frame(&mut writer, &response).is_err() {
            return;
        }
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
