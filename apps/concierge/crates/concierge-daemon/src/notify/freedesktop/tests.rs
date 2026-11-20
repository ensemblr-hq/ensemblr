use std::collections::HashMap;
use std::env;
use std::io::{BufRead as _, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use concierge_core::{Harness, TaskId};
use tokio::sync::mpsc;
use tokio::time::timeout;
use zbus::connection::Builder;
use zbus::message::Header;
use zbus::names::BusName;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{Connection, fdo};

use super::{
    APP_ID, CONTROL_PATH, DEFAULT_ACTION, DesktopNotifier, NOTIFICATIONS, NOTIFICATIONS_PATH, Open,
    REMEMBERED, Raised, notify_arguments,
};
use crate::notify::{Need, Notice, Notifier as _};

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
const OTHER_TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000002";

/// How long a test waits for something to cross the bus.
const PATIENCE: Duration = Duration::from_secs(5);

fn task(id: &str) -> TaskId {
    id.parse().expect("a Task id")
}

fn notice() -> Notice {
    Notice {
        task: task(TASK),
        title: Some("Toy fighter jet".to_owned()),
        harness: Harness::ClaudeCode,
        need: Need::Approval,
        action: "Bash: build the model".to_owned(),
    }
}

#[test]
fn a_click_on_a_notification_opens_its_task_with_the_token_sent_for_it() {
    let mut raised = Raised::default();
    raised.raised(7, task(TASK));
    raised.raised(8, task(OTHER_TASK));

    raised.token(7, "token-7".to_owned());

    assert_eq!(
        raised.invoked(7, DEFAULT_ACTION),
        Some(Open {
            task: task(TASK),
            activation_token: Some("token-7".to_owned()),
        })
    );
    assert_eq!(
        raised.invoked(8, DEFAULT_ACTION),
        Some(Open {
            task: task(OTHER_TASK),
            activation_token: None,
        })
    );
}

#[test]
fn a_notification_opens_its_task_once() {
    let mut raised = Raised::default();
    raised.raised(7, task(TASK));

    assert!(raised.invoked(7, DEFAULT_ACTION).is_some());
    assert_eq!(raised.invoked(7, DEFAULT_ACTION), None);
}

#[test]
fn another_apps_notification_or_another_action_opens_nothing() {
    let mut raised = Raised::default();
    raised.raised(7, task(TASK));
    raised.token(9, "someone-elses".to_owned());

    assert_eq!(raised.invoked(9, DEFAULT_ACTION), None);
    assert_eq!(raised.invoked(7, "reply"), None);
    assert!(raised.tokens.is_empty());
    assert!(raised.invoked(7, DEFAULT_ACTION).is_some());
}

#[test]
fn a_closed_notification_is_forgotten() {
    let mut raised = Raised::default();
    raised.raised(7, task(TASK));
    raised.token(7, "token-7".to_owned());

    raised.closed(7);

    assert_eq!(raised.invoked(7, DEFAULT_ACTION), None);
    assert!(raised.tokens.is_empty());
}

#[test]
fn only_the_newest_notifications_are_remembered() {
    let mut raised = Raised::default();
    let count = u32::try_from(REMEMBERED).expect("a small count") + 1;
    for id in 1..=count {
        raised.raised(id, task(TASK));
    }
    raised.token(1, "too-late".to_owned());

    assert_eq!(raised.tasks.len(), REMEMBERED);
    assert_eq!(raised.invoked(1, DEFAULT_ACTION), None);
    assert!(raised.invoked(count, DEFAULT_ACTION).is_some());
}

#[test]
fn a_notification_has_a_default_action_and_names_the_apps_desktop_entry() {
    let (app, replaces, icon, summary, body, actions, hints, expires) = notify_arguments(&notice());

    assert_eq!(app, "Concierge");
    assert_eq!((replaces, icon, expires), (0, "", -1));
    assert_eq!(summary, "Claude needs your approval in “Toy fighter jet”");
    assert!(body.starts_with("Bash: build the model\n"));
    assert_eq!(actions.first(), Some(&DEFAULT_ACTION));
    assert_eq!(actions.len() % 2, 0, "actions come in key and label pairs");
    assert_eq!(hints["desktop-entry"], Value::from(APP_ID));
    assert_eq!(hints["urgency"], Value::from(1_u8));
}

#[test]
fn a_notification_body_shows_markup_characters_as_written() {
    let mut notice = notice();
    notice.action = "Replace `Vec<String>` & <a href=\"https://x\">open</a>".to_owned();

    let (_, _, _, _, body, ..) = notify_arguments(&notice);

    assert!(
        body.starts_with(
            "Replace `Vec&lt;String&gt;` &amp; &lt;a href=\"https://x\"&gt;open&lt;/a&gt;"
        ),
        "{body}"
    );
}

/// A `dbus-daemon --session` of its own, stopped when dropped. Without
/// `dbus-daemon` the test that asked for it skips, unless
/// `CONCIERGE_REQUIRE_DBUS` is set.
struct PrivateBus {
    daemon: Child,
    address: String,
}

impl PrivateBus {
    fn start() -> Option<Self> {
        let started = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn();
        let mut daemon = match started {
            Ok(daemon) => daemon,
            Err(error) if env::var_os("CONCIERGE_REQUIRE_DBUS").is_none() => {
                eprintln!("skipped: dbus-daemon can't be started ({error})");
                return None;
            }
            Err(error) => panic!("dbus-daemon can't be started: {error}"),
        };
        let stdout = daemon.stdout.take().expect("the daemon's stdout is piped");
        let mut address = String::new();
        BufReader::new(stdout)
            .read_line(&mut address)
            .expect("the daemon prints its address");
        let address = address.trim().to_owned();
        assert!(!address.is_empty(), "dbus-daemon printed no address");
        Some(Self { daemon, address })
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _killed = self.daemon.kill();
        let _reaped = self.daemon.wait();
    }
}

async fn connect(address: String) -> zbus::Result<Connection> {
    Builder::address(address.as_str())?.build().await
}

/// A `Notify` call the fake server took, and the id it answered.
#[derive(Debug)]
struct Raise {
    /// The unique name of the connection that raised it.
    sender: String,
    id: u32,
    app_name: String,
    replaces_id: u32,
    app_icon: String,
    summary: String,
    body: String,
    actions: Vec<String>,
    hints: HashMap<String, OwnedValue>,
    expire_timeout: i32,
}

/// A notification server that hands each `Notify` to the test.
struct FakeServer {
    next: AtomicU32,
    raised: mpsc::UnboundedSender<Raise>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl FakeServer {
    #[expect(
        clippy::too_many_arguments,
        reason = "the freedesktop interface has this many"
    )]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands the header over by value"
    )]
    fn notify(
        &self,
        #[zbus(header)] header: Header<'_>,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> fdo::Result<u32> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let sender = header
            .sender()
            .map(ToString::to_string)
            .ok_or_else(|| fdo::Error::Failed("no sender".to_owned()))?;
        let raise = Raise {
            sender,
            id,
            app_name,
            replaces_id,
            app_icon,
            summary,
            body,
            actions,
            hints,
            expire_timeout,
        };
        self.raised
            .send(raise)
            .map_err(|_closed| fdo::Error::Failed("the test is over".to_owned()))?;
        Ok(id)
    }

    #[zbus(signal)]
    async fn activation_token(
        emitter: &SignalEmitter<'_>,
        id: u32,
        activation_token: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(
        emitter: &SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}

/// The running UI's Control object, as far as a notification needs it.
struct FakeApp {
    opened: mpsc::UnboundedSender<(String, HashMap<String, OwnedValue>)>,
}

#[zbus::interface(name = "dev.soldunov.concierge.Control")]
impl FakeApp {
    fn open_task(&self, task: String, platform_data: HashMap<String, OwnedValue>) {
        let _sent = self.opened.send((task, platform_data));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn clicking_a_notification_asks_the_running_app_to_open_its_task() {
    let Some(bus) = PrivateBus::start() else {
        return;
    };
    let (on_notify, mut notifications) = mpsc::unbounded_channel();
    let server = connect(bus.address.clone()).await.expect("a connection");
    server
        .object_server()
        .at(
            NOTIFICATIONS_PATH,
            FakeServer {
                next: AtomicU32::new(1),
                raised: on_notify,
            },
        )
        .await
        .expect("the server serves");
    server
        .request_name(NOTIFICATIONS)
        .await
        .expect("the server's name");
    let (on_open, mut opened) = mpsc::unbounded_channel();
    let app = connect(bus.address.clone()).await.expect("a connection");
    app.object_server()
        .at(CONTROL_PATH, FakeApp { opened: on_open })
        .await
        .expect("the app serves");
    app.request_name(APP_ID).await.expect("the app's name");
    let address = bus.address.clone();
    let notifier = DesktopNotifier::on(move || connect(address.clone()));

    notifier.user_needed(notice());
    let raise = timeout(PATIENCE, notifications.recv())
        .await
        .expect("the notification is raised")
        .expect("the server is up");
    // As KDE Plasma does: the token, then the click, to the raiser alone.
    let emitter = SignalEmitter::new(&server, NOTIFICATIONS_PATH)
        .expect("an emitter")
        .set_destination(BusName::try_from(raise.sender.clone()).expect("a unique name"));
    FakeServer::activation_token(&emitter, raise.id, "token-1")
        .await
        .expect("the token is sent");
    FakeServer::action_invoked(&emitter, raise.id, DEFAULT_ACTION)
        .await
        .expect("the click is sent");
    let (task, platform_data) = timeout(PATIENCE, opened.recv())
        .await
        .expect("the app is asked to open the Task")
        .expect("the app is up");

    assert_eq!(raise.app_name, "Concierge");
    assert_eq!(
        (
            raise.replaces_id,
            raise.app_icon.as_str(),
            raise.expire_timeout
        ),
        (0, "", -1)
    );
    assert_eq!(raise.summary, notice().summary());
    assert_eq!(raise.body, notice().body());
    assert_eq!(raise.actions, [DEFAULT_ACTION, "Open"]);
    assert_eq!(
        raise.hints["desktop-entry"].downcast_ref::<&str>(),
        Ok(APP_ID)
    );
    assert_eq!(raise.hints["urgency"].downcast_ref::<u8>(), Ok(1));
    assert_eq!(task, TASK);
    assert_eq!(
        platform_data["activation-token"].downcast_ref::<&str>(),
        Ok("token-1")
    );
}
