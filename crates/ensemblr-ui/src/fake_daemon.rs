//! The part of a stand-in daemon both apps' UI tests share: a daemon on a
//! Unix socket in the temp directory, written by hand, that welcomes any
//! client, records every request, answers each with what the test says and
//! pushes updates to the subscriptions the test names. It speaks the wire
//! protocol as plain JSON, since a UI depends on its client only, never on
//! the protocol crate.
//!
//! A frame is a 4-byte big-endian length, then that much JSON. Each app
//! gives its protocol version in its welcome and keeps its own client and
//! canned answers.

#![expect(
    clippy::expect_used,
    reason = "a broken fixture should fail the test that uses it"
)]

use std::fmt;
use std::io::{self, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use gpui::TestAppContext;
use serde_json::{Value, json};

/// How long [`wait_until`] and [`gate`] wait, which only guards against a
/// hang.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// How often the listener looks for a new client or for being dropped, and
/// [`wait_until`] looks again.
const POLL: Duration = Duration::from_millis(5);

/// Gives every fake its own socket.
static NEXT: AtomicU32 = AtomicU32::new(0);

/// How the fake answers a request: the `outcome` of its response frame.
type Responder = dyn Fn(&Value) -> Value + Send + Sync;

/// What the fake welcomes a client with, given its hello.
type Welcome = dyn Fn(&Value) -> Value + Send + Sync;

/// The order a fake daemon takes requests in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answering {
    /// One at a time, each recorded once its answer is made.
    InTurn,
    /// One at a time, each recorded as it arrives.
    RecordedFirst,
    /// Each on a thread of its own, recorded as it arrives, as the real
    /// daemon does, so one held answer doesn't hold back the next.
    Concurrently,
}

/// What every connection of one fake shares.
struct Shared {
    requests: Mutex<Vec<Value>>,
    streams: Mutex<Vec<UnixStream>>,
    stopped: AtomicBool,
    answering: Answering,
    welcome: Box<Welcome>,
    respond: Box<Responder>,
}

/// A daemon that answers on its socket until dropped.
pub struct FakeServer {
    socket: PathBuf,
    shared: Arc<Shared>,
}

impl fmt::Debug for FakeServer {
    /// Writes the socket the fake listens on into `formatter`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FakeServer")
            .field("socket", &self.socket)
            .finish_non_exhaustive()
    }
}

impl FakeServer {
    /// Starts answering on a socket named with `prefix`. `welcome` answers a
    /// client's hello, and `respond` gets each request (the frame's
    /// `request` object) and returns the outcome, taken in the order
    /// `answering` says.
    ///
    /// # Panics
    ///
    /// When the socket can't be bound.
    #[must_use]
    pub fn start(
        prefix: &str,
        answering: Answering,
        welcome: impl Fn(&Value) -> Value + Send + Sync + 'static,
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        let socket = std::env::temp_dir().join(format!(
            "{prefix}-{}-{}.sock",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _stale = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("the test socket can be bound");
        listener
            .set_nonblocking(true)
            .expect("the listener can poll");
        let shared = Arc::new(Shared {
            requests: Mutex::default(),
            streams: Mutex::default(),
            stopped: AtomicBool::new(false),
            answering,
            welcome: Box::new(welcome),
            respond: Box::new(respond),
        });
        let accepting = Arc::clone(&shared);
        thread::spawn(move || accept(&listener, &accepting));
        Self { socket, shared }
    }

    /// Its socket.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// Every frame a request arrived in so far, oldest first, its id beside
    /// its `request`.
    #[must_use]
    pub fn frames(&self) -> Vec<Value> {
        locked(&self.shared.requests).clone()
    }

    /// Every request so far, oldest first, whose `type` is `kind`.
    #[must_use]
    pub fn requests(&self, kind: &str) -> Vec<Value> {
        locked(&self.shared.requests)
            .iter()
            .filter(|frame| frame["request"]["type"] == kind)
            .map(|frame| frame["request"].clone())
            .collect()
    }

    /// The id of the latest request whose `type` is `kind`: for a
    /// subscription, what its updates are sent under.
    #[must_use]
    pub fn id_of(&self, kind: &str) -> Option<u64> {
        locked(&self.shared.requests)
            .iter()
            .rev()
            .find(|frame| frame["request"]["type"] == kind)
            .and_then(|frame| frame["id"].as_u64())
    }

    /// Writes `frame` on every connection.
    ///
    /// # Errors
    ///
    /// The last connection that couldn't be written to, after all were
    /// tried.
    pub fn send(&self, frame: &Value) -> io::Result<()> {
        let mut sent = Ok(());
        for stream in locked(&self.shared.streams).iter_mut() {
            sent = write_frame(stream, frame).and(sent);
        }
        sent
    }

    /// Sends `update` to the subscription `subscription` on every
    /// connection; a closed one is passed over.
    pub fn push(&self, subscription: u64, update: &Value) {
        let frame = json!({"frame": "update", "subscription": subscription, "update": update});
        let _closed = self.send(&frame);
    }

    /// Drops every connection, as a daemon that restarts would.
    pub fn drop_connections(&self) {
        let mut streams = locked(&self.shared.streams);
        for stream in streams.iter() {
            let _closed = stream.shutdown(std::net::Shutdown::Both);
        }
        streams.clear();
    }
}

impl Drop for FakeServer {
    /// Stops listening, drops the connections and removes the socket.
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Relaxed);
        self.drop_connections();
        let _gone = std::fs::remove_file(&self.socket);
    }
}

/// `mutex`, whatever a test that panicked while holding it left.
fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Serves each client `listener` takes on a thread of its own, until the
/// fake of `shared` is dropped.
fn accept(listener: &UnixListener, shared: &Arc<Shared>) {
    while !shared.stopped.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).expect("the stream can block");
                let writer = stream.try_clone().expect("the stream can be shared");
                locked(&shared.streams).push(writer);
                let shared = Arc::clone(shared);
                thread::spawn(move || serve(stream, &shared));
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => thread::sleep(POLL),
            Err(_) => return,
        }
    }
}

/// Welcomes the client on `stream`, then answers its requests until it goes,
/// as `shared` says.
fn serve(mut stream: UnixStream, shared: &Arc<Shared>) {
    let Some(hello) = read_frame(&mut stream) else {
        return;
    };
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    if write_frame(&mut writer, &(shared.welcome)(&hello)).is_err() {
        return;
    }
    while let Some(frame) = read_frame(&mut stream) {
        if shared.answering == Answering::InTurn {
            let response = response(shared, &frame);
            locked(&shared.requests).push(frame);
            if write_locked(shared, &mut writer, &response).is_err() {
                return;
            }
            continue;
        }
        locked(&shared.requests).push(frame.clone());
        if shared.answering == Answering::RecordedFirst {
            if write_locked(shared, &mut writer, &response(shared, &frame)).is_err() {
                return;
            }
            continue;
        }
        let Ok(mut writer) = stream.try_clone() else {
            return;
        };
        let shared = Arc::clone(shared);
        thread::spawn(move || {
            let response = response(&shared, &frame);
            let _closed = write_locked(&shared, &mut writer, &response);
        });
    }
}

/// The response frame to the request frame `frame`, with the answer the
/// responder in `shared` gives.
fn response(shared: &Shared, frame: &Value) -> Value {
    let outcome = (shared.respond)(&frame["request"]);
    json!({"frame": "response", "id": frame["id"], "outcome": outcome})
}

/// Writes `frame` to `writer` under the lock in `shared` that the pushing side
/// holds, so frames never interleave.
///
/// # Errors
///
/// What writing failed with.
fn write_locked(shared: &Shared, writer: &mut UnixStream, frame: &Value) -> io::Result<()> {
    let _held = locked(&shared.streams);
    write_frame(writer, frame)
}

/// Returns the next frame on `stream`, a 4-byte big-endian length and that
/// much JSON; `None` once it ends or carries something else.
pub fn read_frame(stream: &mut UnixStream) -> Option<Value> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).ok()?;
    let mut body = vec![0; usize::try_from(u32::from_be_bytes(length)).ok()?];
    stream.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

/// Writes `frame` to `stream`, its length ahead of it.
///
/// # Errors
///
/// What writing failed with, or a frame too long for its length.
pub fn write_frame(stream: &mut UnixStream, frame: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(frame).map_err(io::Error::other)?;
    let length = u32::try_from(body.len()).map_err(io::Error::other)?;
    stream.write_all(&length.to_be_bytes())?;
    stream.write_all(&body)
}

/// Runs the app until `done` holds. The fake answers on threads of its own
/// and the client reads on the I/O runtime, so the answers reach GPUI's test
/// executor in real time, not as soon as it parks.
///
/// # Panics
///
/// When `done` still doesn't hold after [`PATIENCE`].
pub fn wait_until(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    let started = Instant::now();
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
pub fn gate() -> (Sender<()>, impl Fn() + Send + Sync + 'static) {
    let (release, receiver) = mpsc::channel();
    let receiver = Mutex::new(receiver);
    let hold = move || {
        let _released = locked(&receiver).recv_timeout(PATIENCE);
    };
    (release, hold)
}

/// The outcome of a request that did what it asked.
#[must_use]
pub fn done() -> Value {
    json!({"ok": {"type": "done"}})
}
