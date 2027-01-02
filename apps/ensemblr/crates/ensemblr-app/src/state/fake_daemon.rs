//! A daemon on a Unix socket for the tests that need to see the app's
//! requests (Concierge's pattern; phase 7, Builder B): `ensemblr-ui`'s
//! [`FakeServer`], welcoming with Ensemblr's protocol version, and this
//! app's canned answers.

pub(crate) mod activity;
pub(crate) mod cloning;
pub(crate) mod retry;

use std::ops::Deref;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

use ensemblr_client::PROTOCOL_VERSION;
use ensemblr_ui::fake_daemon::{Answering, FakeServer};
pub(crate) use ensemblr_ui::fake_daemon::{
    PATIENCE, done, gate, read_frame, wait_until, write_frame,
};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value, json};

/// A route to a fake daemon that can turn a dial away as a Fleet does when it
/// doesn't admit this Machine: a failure no retry on a timer fixes.
#[cfg(test)]
pub(crate) struct Unadmitted {
    socket: std::path::PathBuf,
    turning_away: std::sync::atomic::AtomicBool,
    turned_away: std::sync::atomic::AtomicBool,
    shut: std::sync::atomic::AtomicBool,
}

#[cfg(test)]
impl Unadmitted {
    /// A route to `socket` that turns nothing away yet.
    pub(crate) fn new(socket: impl Into<std::path::PathBuf>) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            socket: socket.into(),
            turning_away: std::sync::atomic::AtomicBool::default(),
            turned_away: std::sync::atomic::AtomicBool::default(),
            shut: std::sync::atomic::AtomicBool::default(),
        })
    }

    /// Turns the next dial away.
    pub(crate) fn turn_away_once(&self) {
        self.turning_away
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Turns every dial from now on away.
    pub(crate) fn shut(&self) {
        self.shut.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Whether a dial was turned away.
    pub(crate) fn turned_away(&self) -> bool {
        self.turned_away.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
impl ensemblr_client::Dial for Unadmitted {
    /// Connects to the socket, unless this dial is the one to turn away.
    fn dial(&self) -> ensemblr_client::Dialing<'_> {
        Box::pin(async move {
            let once = self
                .turning_away
                .swap(false, std::sync::atomic::Ordering::SeqCst);
            if once || self.shut.load(std::sync::atomic::Ordering::SeqCst) {
                self.turned_away
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                return Err(ensemblr_client::DialError::Fleet {
                    target: self.describe(),
                    failure: ensemblr_client::TunnelFailure::NotAdmitted,
                });
            }
            let socket = ensemblr_client::SocketDial {
                socket: self.socket.clone(),
            };
            let (reader, writer) = socket.dial().await?;
            Ok((reader, writer))
        })
    }

    /// The socket's path.
    fn describe(&self) -> String {
        self.socket.display().to_string()
    }

    /// The fake daemon runs on this Machine.
    fn can_go_silent(&self) -> bool {
        false
    }
}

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
    /// Starts answering. `respond` gets each request (the frame's
    /// `request` object) and returns the outcome; see [`done`].
    pub(crate) fn start(respond: impl Fn(&Value) -> Value + Send + Sync + 'static) -> Self {
        Self::welcoming(Answering::RecordedFirst, respond)
    }

    /// [`Self::start`], answering each request on a thread of its own as the
    /// daemon does, so a test can answer them out of order. Returns the fake
    /// daemon using `respond` for its requests.
    pub(crate) fn concurrent(respond: impl Fn(&Value) -> Value + Send + Sync + 'static) -> Self {
        Self::welcoming(Answering::Concurrently, respond)
    }

    /// Returns a fake daemon that takes requests in the order `answering`
    /// says and answers them with `respond`.
    fn welcoming(
        answering: Answering,
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        Self(FakeServer::start(
            "ensemblr-app-test",
            answering,
            |_| json!({"outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake"}),
            respond,
        ))
    }

    /// Lets the app's client answers wake GPUI's test executor `cx` from
    /// other threads.
    pub(crate) fn allow(cx: &TestAppContext) {
        cx.executor().allow_parking();
    }

    /// Sends integrations `info` to every recorded integrations subscription.
    pub(crate) fn integrations_changed(&self, info: &Value) {
        self.integrations_say(&json!({"integrations": "changed", "info": info}));
    }

    /// Tells every recorded integrations subscription that a tracker's cache
    /// changed, and no account.
    #[cfg(test)]
    pub(crate) fn trackers_changed(&self) {
        self.integrations_say(&json!({"integrations": "linear_changed", "written": []}));
    }

    /// Sends `change` to every recorded integrations subscription.
    fn integrations_say(&self, change: &Value) {
        let mut update = change.clone();
        update["type"] = json!("integrations");
        for frame in self
            .frames()
            .iter()
            .filter(|frame| frame["request"]["integrations"] == "subscribe")
        {
            self.send(&json!({"frame": "update", "subscription": frame["id"], "update": update}))
                .expect("the test feed accepts an update");
        }
    }
}

/// Waits until `window` has no dialog open, answers included.
#[cfg(test)]
pub(crate) fn wait_closed(window: &mut VisualTestContext) {
    use gpui::AppContext as _;
    use gpui_component::WindowExt as _;

    let handle = window.update(|window, _| window.window_handle());
    wait_until(window, |cx| {
        !cx.update_window(handle, |_, window, cx| window.has_active_dialog(cx))
            .expect("the window stays")
    });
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

/// The outcome of a summaries subscription that starts from `projects` and
/// `workspaces`.
pub(crate) fn subscribed(projects: &Value, workspaces: &Value) -> Value {
    json!({"ok": {
        "type": "workspaces_subscribed",
        "projects": projects,
        "workspaces": workspaces,
        "sessions": [],
        "harnesses": [],
    }})
}

/// Accepts a client on `listener`, welcomes it and answers its first request,
/// a Subscribe, with `outcome`. Returns the connection and that request's
/// frame, or `None` when a step of the exchange fails.
pub(crate) fn serve_subscribe(
    listener: &UnixListener,
    outcome: &Value,
) -> Option<(UnixStream, Value)> {
    let (mut stream, _addr) = listener.accept().ok()?;
    read_frame(&mut stream)?;
    let welcome = json!({"outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake"});
    write_frame(&mut stream, &welcome).ok()?;
    let request = read_frame(&mut stream)?;
    let response = json!({"frame": "response", "id": request["id"], "outcome": outcome});
    write_frame(&mut stream, &response).ok()?;
    Some((stream, request))
}

/// Runs the window of `cx` until `done` holds, as the fake answers in real
/// time: [`wait_until`] for a window's context.
///
/// # Panics
///
/// When `done` still doesn't hold after [`PATIENCE`].
#[track_caller]
pub(crate) fn wait_until_window(
    cx: &mut VisualTestContext,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let started = Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(started.elapsed() < PATIENCE, "the window never got there");
        std::thread::sleep(Duration::from_millis(5));
    }
}
