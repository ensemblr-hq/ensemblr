//! Notifications through `org.freedesktop.Notifications`, and the Task a
//! click opens (ADR 0049).
//!
//! One session bus connection raises every notification and hears what
//! becomes of them: KDE Plasma sends `ActionInvoked` and `ActivationToken`
//! only to the connection that raised the notification. Each notification
//! has a `default` action, which a click on it invokes. The daemon then
//! asks the running Linux UI, at its single-instance name (ADR 0020), to
//! open the notification's Task with `OpenTask`, passing on the activation
//! token the server gave for the click. With no UI running nothing opens,
//! and the log says so.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::time::Duration;

use concierge_core::TaskId;
use futures_util::StreamExt as _;
use tokio::sync::mpsc;
use tokio::time::timeout;
use zbus::message::Type;
use zbus::zvariant::Value;
use zbus::{Connection, MatchRule, Message, MessageStream};

use super::{Notice, Notifier};

/// The notification server's well-known name and interface.
const NOTIFICATIONS: &str = "org.freedesktop.Notifications";

/// Where the notification server serves it.
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

/// The app id (ADR 0037): the Linux UI's desktop entry, and the name the
/// running UI owns on the session bus (ADR 0020).
const APP_ID: &str = "dev.soldunov.concierge";

/// Where the running UI serves its Control object.
const CONTROL_PATH: &str = "/dev/soldunov/concierge";

/// The Control object's interface.
const CONTROL: &str = "dev.soldunov.concierge.Control";

/// The action a click on a notification invokes.
const DEFAULT_ACTION: &str = "default";

/// What a server that shows the default action labels it.
const DEFAULT_LABEL: &str = "Open";

/// The key `OpenTask`'s `platform_data` carries the activation token under.
const ACTIVATION_TOKEN: &str = "activation-token";

/// How long the notification server and the UI get to answer.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);

/// How many raised notifications are remembered. Past this the oldest is
/// forgotten, so a server that never says a notification closed can't grow
/// the daemon without bound; clicking that one opens nothing.
const REMEMBERED: usize = 64;

/// Raises notifications on the session bus from a task of its own, so a
/// slow or missing notification server never holds up a Task, and opens a
/// notification's Task when the user clicks it.
#[derive(Debug, Clone)]
pub struct DesktopNotifier {
    notices: mpsc::UnboundedSender<Notice>,
}

impl DesktopNotifier {
    /// Starts the notifier's task. Call it inside a tokio runtime.
    #[must_use]
    #[expect(
        clippy::new_without_default,
        reason = "it starts a task, which a Default shouldn't"
    )]
    pub fn new() -> Self {
        Self::on(Connection::session)
    }

    /// Starts the notifier's task, reaching the bus with `connect`. It
    /// connects at the first notice, and again at the next one after the
    /// bus went away.
    fn on<C, F>(connect: C) -> Self
    where
        C: Fn() -> F + Send + Sync + 'static,
        F: Future<Output = zbus::Result<Connection>> + Send + 'static,
    {
        let (notices, received) = mpsc::unbounded_channel();
        tokio::spawn(deliver(received, connect));
        Self { notices }
    }
}

impl Notifier for DesktopNotifier {
    fn user_needed(&self, notice: Notice) {
        if self.notices.send(notice).is_err() {
            tracing::warn!("the notifier has stopped; no notification raised");
        }
    }
}

/// What the notifier's task woke for.
enum Event {
    /// A notice to raise, or `None` once the notifier is gone.
    Notice(Option<Notice>),
    /// A signal from the notification server, or `None` once the bus went
    /// away.
    Signal(Option<zbus::Result<Message>>),
}

async fn deliver<C, F>(mut notices: mpsc::UnboundedReceiver<Notice>, connect: C)
where
    C: Fn() -> F,
    F: Future<Output = zbus::Result<Connection>>,
{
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
            Event::Notice(Some(notice)) => {
                if bus.is_none() {
                    bus = match Bus::connect(&connect).await {
                        Ok(connected) => Some(connected),
                        Err(error) => {
                            tracing::warn!(%error, "couldn't reach the session bus; no notification raised");
                            continue;
                        }
                    };
                }
                if let Some(bus) = bus.as_mut()
                    && let Err(reason) = bus.raise(&notice).await
                {
                    tracing::warn!(%reason, "couldn't raise a notification");
                }
            }
            Event::Signal(Some(Ok(message))) => {
                if let Some(bus) = bus.as_mut() {
                    bus.heard(&message);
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

/// The session bus connection that raises notifications, with the
/// notification server's signals and what was raised on it.
struct Bus {
    connection: Connection,
    signals: MessageStream,
    raised: Raised,
}

impl Bus {
    /// Connects with `connect` and listens for the notification server's
    /// signals before anything is raised, so none is missed.
    async fn connect<C, F>(connect: &C) -> zbus::Result<Self>
    where
        C: Fn() -> F,
        F: Future<Output = zbus::Result<Connection>>,
    {
        let connection = connect().await?;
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

    /// Raises `notice` and remembers which Task it is for.
    async fn raise(&mut self, notice: &Notice) -> Result<(), String> {
        let arguments = notify_arguments(notice);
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
        self.raised.raised(id, notice.task);
        Ok(())
    }

    /// Takes in a signal from the notification server: a token for a click,
    /// the click itself, or a notification gone.
    fn heard(&mut self, message: &Message) {
        let header = message.header();
        let Some(member) = header.member() else {
            return;
        };
        let body = message.body();
        match member.as_str() {
            "ActivationToken" => {
                if let Ok((id, token)) = body.deserialize::<(u32, String)>() {
                    self.raised.token(id, token);
                }
            }
            "ActionInvoked" => {
                if let Ok((id, action)) = body.deserialize::<(u32, String)>()
                    && let Some(open) = self.raised.invoked(id, &action)
                {
                    tokio::spawn(open_task(self.connection.clone(), open));
                }
            }
            "NotificationClosed" => {
                if let Ok((id, _reason)) = body.deserialize::<(u32, u32)>() {
                    self.raised.closed(id);
                }
            }
            _ => {}
        }
    }
}

/// `Notify`'s arguments, `susssasa{sv}i`: the app name, no notification to
/// replace, no icon, the summary, the body, the default action, the hints
/// and the server's own timeout.
type NotifyArguments = (
    &'static str,
    u32,
    &'static str,
    String,
    String,
    Vec<&'static str>,
    HashMap<&'static str, Value<'static>>,
    i32,
);

/// What `Notify` is called with for `notice`. The hints name the app's
/// desktop entry, so the desktop shows Concierge's name and icon, and ask
/// for normal urgency.
fn notify_arguments(notice: &Notice) -> NotifyArguments {
    let hints = HashMap::from([
        ("desktop-entry", Value::from(APP_ID)),
        ("urgency", Value::from(1_u8)),
    ]);
    (
        "Concierge",
        0,
        "",
        notice.summary(),
        escape_markup(&notice.body()),
        vec![DEFAULT_ACTION, DEFAULT_LABEL],
        hints,
        -1,
    )
}

/// `text` with what body markup reads escaped: a server that advertises
/// `body-markup` would otherwise drop `<String>` from a question, and make a
/// link of an `<a>` a Task put there. The summary takes no markup.
fn escape_markup(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Asks the running UI to open `open`'s Task in the Main window.
async fn open_task(connection: Connection, open: Open) {
    let platform_data: HashMap<&str, Value<'_>> = open
        .activation_token
        .as_deref()
        .map(|token| (ACTIVATION_TOKEN, Value::from(token)))
        .into_iter()
        .collect();
    let arguments = (open.task.to_string(), platform_data);
    let call = connection.call_method(
        Some(APP_ID),
        CONTROL_PATH,
        Some(CONTROL),
        "OpenTask",
        &arguments,
    );
    match timeout(ANSWER_TIMEOUT, call).await {
        Ok(Ok(_reply)) => {
            tracing::debug!(task = %open.task, "opened the Task a notification was for");
        }
        Ok(Err(error)) => tracing::warn!(
            task = %open.task,
            %error,
            "couldn't open the Task a notification was for; is the Concierge app running?"
        ),
        Err(_elapsed) => tracing::warn!(
            task = %open.task,
            "the Concierge app didn't answer when asked to open a notification's Task"
        ),
    }
}

/// A Task to open, and the token the click came with.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Open {
    task: TaskId,
    activation_token: Option<String>,
}

/// The notifications this connection raised that may still be on screen,
/// by the id the server gave them, and the activation tokens the server
/// sent for clicks on them.
#[derive(Debug, Default)]
struct Raised {
    /// Ordered, so the oldest goes first when there are too many.
    tasks: BTreeMap<u32, TaskId>,
    tokens: HashMap<u32, String>,
}

impl Raised {
    /// Notification `id` is for `task`.
    fn raised(&mut self, id: u32, task: TaskId) {
        self.tasks.insert(id, task);
        while self.tasks.len() > REMEMBERED {
            if let Some((oldest, _task)) = self.tasks.pop_first() {
                self.tokens.remove(&oldest);
            }
        }
    }

    /// The server sent `token` for a click on notification `id`, ahead of
    /// the click itself. A token for a notification this connection didn't
    /// raise is dropped.
    fn token(&mut self, id: u32, token: String) {
        if self.tasks.contains_key(&id) {
            self.tokens.insert(id, token);
        }
    }

    /// The user invoked `action` on notification `id`: the Task to open
    /// when it is the default action of a notification raised here.
    fn invoked(&mut self, id: u32, action: &str) -> Option<Open> {
        if action != DEFAULT_ACTION {
            return None;
        }
        let task = self.tasks.remove(&id)?;
        Some(Open {
            task,
            activation_token: self.tokens.remove(&id),
        })
    }

    /// Notification `id` is gone.
    fn closed(&mut self, id: u32) {
        self.tasks.remove(&id);
        self.tokens.remove(&id);
    }
}

#[cfg(test)]
mod tests;
