//! Linux: notifications through `org.freedesktop.Notifications`, the way
//! Concierge's daemon raises its own (Concierge ADR 0049).
//!
//! One session bus connection, on the I/O runtime, raises every
//! notification and hears what becomes of them: KDE Plasma sends
//! `ActionInvoked` only to the connection that raised it. A notification
//! that names a Workspace has a `default` action, which a click on it
//! invokes, and the app then opens that Workspace.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use futures_util::StreamExt as _;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::sync::oneshot;
use tokio::time::timeout;
use zbus::message::Type;
use zbus::zvariant::Value;
use zbus::{Connection, MatchRule, Message, MessageStream};

use super::{Notice, Opens};
use crate::app::window::APP_ID;
use crate::runtime::Io;
use crate::strings::tray::APP_NAME;

/// The notification server's well-known name and interface.
const NOTIFICATIONS: &str = "org.freedesktop.Notifications";

/// Where the notification server serves it.
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

/// The action a click on a notification invokes, and what a server that
/// shows it labels it.
const DEFAULT_ACTION: &str = "default";
const DEFAULT_LABEL: &str = "Open";

/// How long the notification server gets to answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);

/// How many raised notifications are remembered; past this the oldest is
/// forgotten, and a click on it opens nothing.
const REMEMBERED: usize = 64;

/// The sound a notification that asks for one plays: the freedesktop
/// sound theme's name, which the server plays itself (no audio here).
const SOUND: &str = "message-new-instant";

/// A notice to raise, whether it plays the sound, and who waits for it.
type Posted = (Notice, bool, oneshot::Sender<()>);

/// Raises notifications from a task of its own, so a slow or missing
/// notification server never holds the app up.
#[derive(Debug)]
pub(in crate::app) struct Notifier {
    notices: UnboundedSender<Posted>,
}

impl Notifier {
    /// Starts the notifier on `io`, and hands back the Workspaces clicks
    /// open.
    pub(in crate::app) fn start(io: &Io) -> (Self, UnboundedReceiver<Opens>) {
        let (notices, received) = mpsc::unbounded_channel();
        let clicks = io.forward(move |clicks| deliver(received, clicks));
        (Self { notices }, clicks)
    }

    /// Raises `notice`. The future it answers is ready once the server
    /// took it or gave up on it; dropping it doesn't stop the notice.
    pub(in crate::app) fn post(&self, notice: Notice) -> impl Future<Output = ()> + use<> {
        self.post_with(notice, false)
    }

    /// Raises `notice`, with the notification sound when `sound`.
    pub(in crate::app) fn post_with(
        &self,
        notice: Notice,
        sound: bool,
    ) -> impl Future<Output = ()> + use<> {
        let (raised, answered) = oneshot::channel();
        if self.notices.send((notice, sound, raised)).is_err() {
            tracing::warn!("the notifier has stopped; no notification raised");
        }
        async move {
            let _gone = answered.await;
        }
    }
}

/// What the notifier's task woke for.
enum Event {
    /// A notice to raise, or `None` once the notifier is gone.
    Notice(Option<Posted>),
    /// A signal from the notification server, or `None` once the bus went
    /// away.
    Signal(Option<zbus::Result<Message>>),
}

async fn deliver(mut notices: UnboundedReceiver<Posted>, clicks: UnboundedSender<Opens>) {
    let mut bus: Option<Bus> = None;
    loop {
        let event = match bus.as_mut() {
            Some(bus) => tokio::select! {
                notice = notices.recv() => Event::Notice(notice),
                signal = bus.signals.next() => Event::Signal(signal),
            },
            None => Event::Notice(notices.recv().await),
        };
        match event {
            Event::Notice(None) => return,
            Event::Notice(Some((notice, sound, raised))) => {
                if bus.is_none() {
                    bus = Bus::connect()
                        .await
                        .inspect_err(|error| tracing::warn!(%error, "couldn't reach the session bus; no notification raised"))
                        .ok();
                }
                if let Some(bus) = bus.as_mut()
                    && let Err(reason) = bus.raise(&notice, sound).await
                {
                    tracing::warn!(%reason, "couldn't raise a notification");
                }
                let _waited_for = raised.send(());
            }
            Event::Signal(Some(Ok(message))) => {
                let opened = bus.as_mut().and_then(|bus| bus.raised.heard(&message));
                if let Some(opens) = opened
                    && clicks.send(opens).is_err()
                {
                    return;
                }
            }
            Event::Signal(Some(Err(error))) => {
                tracing::warn!(%error, "couldn't read a signal from the notification server");
            }
            Event::Signal(None) => {
                tracing::warn!(
                    "the session bus went away; notifications reconnect at the next one"
                );
                bus = None;
            }
        }
    }
}

/// The connection that raises notifications, the server's signals, and
/// what was raised on it.
struct Bus {
    connection: Connection,
    signals: MessageStream,
    raised: Raised,
}

impl Bus {
    /// Connects and listens for the server's signals before anything is
    /// raised, so none is missed.
    async fn connect() -> zbus::Result<Self> {
        let connection = Connection::session().await?;
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface(NOTIFICATIONS)?
            .path(NOTIFICATIONS_PATH)?
            .build();
        let signals = MessageStream::for_match_rule(rule, &connection, None).await?;
        Ok(Self {
            connection,
            signals,
            raised: Raised::default(),
        })
    }

    /// Raises `notice`, with the sound when `sound`, and remembers what it
    /// opens.
    async fn raise(&mut self, notice: &Notice, sound: bool) -> Result<(), String> {
        let actions = if notice.opens.is_some() {
            vec![DEFAULT_ACTION, DEFAULT_LABEL]
        } else {
            Vec::new()
        };
        // The hints name the app's desktop entry, so the desktop shows its
        // name and icon, and ask for normal urgency.
        let mut hints = HashMap::from([
            ("desktop-entry", Value::from(APP_ID)),
            ("urgency", Value::from(1_u8)),
        ]);
        if sound {
            hints.insert("sound-name", Value::from(SOUND));
        }
        let arguments = (
            APP_NAME,
            0_u32,
            "",
            notice.summary.as_str(),
            notice.body.as_str(),
            actions,
            hints,
            -1_i32,
        );
        let call = self.connection.call_method(
            Some(NOTIFICATIONS),
            NOTIFICATIONS_PATH,
            Some(NOTIFICATIONS),
            "Notify",
            &arguments,
        );
        let reply = timeout(ANSWER_TIMEOUT, call)
            .await
            .map_err(|_elapsed| "the notification server didn't answer in time".to_owned())?
            .map_err(|error| error.to_string())?;
        let id: u32 = reply
            .body()
            .deserialize()
            .map_err(|error| format!("the notification server's answer isn't an id: {error}"))?;
        if let Some(opens) = notice.opens {
            self.raised.raised(id, opens);
        }
        Ok(())
    }
}

/// The notifications raised here that may still be on screen, by the id
/// the server gave them, and what each opens.
#[derive(Debug, Default)]
struct Raised(BTreeMap<u32, Opens>);

impl Raised {
    /// Notification `id` opens `opens`.
    fn raised(&mut self, id: u32, opens: Opens) {
        self.0.insert(id, opens);
        while self.0.len() > REMEMBERED {
            self.0.pop_first();
        }
    }

    /// Takes in the server's `message`: what a click opens, or a
    /// notification gone.
    fn heard(&mut self, message: &Message) -> Option<Opens> {
        let header = message.header();
        let body = message.body();
        match header.member()?.as_str() {
            "ActionInvoked" => {
                let (id, action) = body.deserialize::<(u32, String)>().ok()?;
                self.invoked(id, &action)
            }
            "NotificationClosed" => {
                let (id, _reason) = body.deserialize::<(u32, u32)>().ok()?;
                self.0.remove(&id);
                None
            }
            _ => None,
        }
    }

    /// The user invoked `action` on notification `id`: what to open, when
    /// it is the default action of one raised here.
    fn invoked(&mut self, id: u32, action: &str) -> Option<Opens> {
        (action == DEFAULT_ACTION)
            .then(|| self.0.remove(&id))
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::{Opens, REMEMBERED, Raised};

    fn opens() -> Opens {
        Opens {
            workspace: "0192f2a0-7c1e-7d3a-9b4e-000000000001".parse().unwrap(),
            session: Some("0192f2a0-7c1e-7d3a-9b4e-000000000002".parse().unwrap()),
        }
    }

    #[test]
    fn a_click_opens_the_workspace_its_notification_named_once() {
        let workspace = opens();
        let mut raised = Raised::default();
        raised.raised(7, workspace);

        assert_eq!(raised.invoked(7, "other"), None);
        assert_eq!(raised.invoked(7, "default"), Some(workspace));
        assert_eq!(raised.invoked(7, "default"), None);
    }

    #[test]
    fn only_the_latest_notifications_are_remembered() {
        let workspace = opens();
        let mut raised = Raised::default();
        for id in 0..=u32::try_from(REMEMBERED).unwrap() {
            raised.raised(id, workspace);
        }

        assert_eq!(raised.invoked(0, "default"), None);
        assert_eq!(raised.invoked(1, "default"), Some(workspace));
    }
}
