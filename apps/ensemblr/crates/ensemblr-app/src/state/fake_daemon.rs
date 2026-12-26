//! A daemon on a Unix socket for the tests that need to see the app's
//! requests (Concierge's pattern; phase 7, Builder B): `ensemblr-ui`'s
//! [`FakeServer`], welcoming with Ensemblr's protocol version, and this
//! app's canned answers.

pub(crate) mod activity;
pub(crate) mod cloning;

use std::io::{self, Read as _, Write as _};
use std::ops::Deref;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

use ensemblr_client::PROTOCOL_VERSION;
use ensemblr_ui::fake_daemon::{Answering, FakeServer};
pub(crate) use ensemblr_ui::fake_daemon::{PATIENCE, done, gate, wait_until};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::{Value, json};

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
        Self::start_with_offer(false, respond)
    }

    /// Welcomes desktop clients with a cutover offer when `pending` is true.
    /// Returns the fake daemon using `respond` for its requests.
    pub(crate) fn start_with_offer(
        pending: bool,
        respond: impl Fn(&Value) -> Value + Send + Sync + 'static,
    ) -> Self {
        Self(FakeServer::start(
            "ensemblr-app-test",
            Answering::RecordedFirst,
            move |hello| {
                json!({
                    "outcome": "welcome", "protocol": PROTOCOL_VERSION, "daemon": "fake",
                    "cutover_review_pending": pending && hello["offer_cutover_review"] == true,
                })
            },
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

/// Returns the next frame on `stream`, a 4-byte big-endian length and that
/// much JSON; `None` once it ends or carries something else.
pub(crate) fn read_frame(stream: &mut UnixStream) -> Option<Value> {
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
pub(crate) fn write_frame(stream: &mut UnixStream, frame: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(frame).map_err(io::Error::other)?;
    let length = u32::try_from(body.len()).map_err(io::Error::other)?;
    stream.write_all(&length.to_be_bytes())?;
    stream.write_all(&body)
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
