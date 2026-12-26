//! The single instance on Linux, reached over D-Bus (ADR 0020).
//!
//! The running UI owns the bus name `dev.ensemblr.concierge` and serves
//! `Activate(action, platform_data)`, `Share(share, platform_data)` and
//! `OpenTask(task, platform_data)` at `/dev/ensemblr/concierge`. A second
//! `concierge-app` finds the name taken, asks the owner to do what it was
//! launched for and exits. That is how `concierge-app --quick-panel`,
//! bound to a key in a compositor without the `GlobalShortcuts` portal,
//! reaches the running UI, and how every app that shares something with
//! Concierge does (ADR 0039). The daemon calls `OpenTask` when the user
//! clicks one of its notifications (ADR 0049). Run it on the tokio runtime.
//!
//! `share` is an `a{sv}`: `files` and `links` (`as`), `text` and `title`
//! (`s`), and `task` (`s`, a Task id) or `new` (`b`) to skip the Share
//! picker. Every key is optional, and the owner checks all of it again, so
//! `gdbus call` can share too.
//!
//! `platform_data` is the `a{sv}` of the freedesktop Application interface:
//! the second launch passes the `activation-token` it was started with
//! (`XDG_ACTIVATION_TOKEN`) and the `desktop-startup-id` (`DESKTOP_STARTUP_ID`)
//! so the owner can be given focus. The owner reads them but GPUI has no way
//! to focus an open window with someone else's token yet (ADR 0020).

use std::collections::HashMap;
use std::env;
use std::time::Duration;

use concierge_core::TaskId;
use tokio::sync::mpsc::{self, UnboundedSender};
use zbus::fdo::{self, RequestNameFlags, RequestNameReply};
use zbus::zvariant::{OwnedValue, Value};

use super::{Action, Claim, Forward, ShareFields};
use crate::command::{Received, ShareRequest, Source, UiCommand};

/// What the owner keeps open to serve requests: its session bus
/// connection, which holds the name.
pub(crate) type Connection = zbus::Connection;

/// The well-known name the running UI owns: the app id.
pub(crate) const BUS_NAME: &str = crate::app::APP_ID;

/// Where the control object lives.
pub(crate) const OBJECT_PATH: &str = "/dev/ensemblr/concierge";

/// The control object's interface.
pub(crate) const INTERFACE: &str = "dev.ensemblr.concierge.Control";

/// How long a second launch waits for the running UI to answer.
const FORWARD_TIMEOUT: Duration = Duration::from_secs(5);

/// A Share as `Share` takes it.
fn share_to_wire(request: &ShareRequest) -> HashMap<&'static str, Value<'static>> {
    let fields = ShareFields::of(request);
    let mut wire = HashMap::from([
        ("files", Value::from(fields.files)),
        ("links", Value::from(fields.links)),
        ("text", Value::from(fields.text)),
    ]);
    if !fields.title.is_empty() {
        wire.insert("title", Value::from(fields.title));
    }
    if let Some(task) = fields.task {
        wire.insert("task", Value::from(task));
    }
    if fields.new {
        wire.insert("new", Value::from(true));
    }
    wire
}

/// What a `Share` call carried, checked as any Share is. Keys it doesn't
/// know are ignored.
fn share_from_wire(wire: &HashMap<String, OwnedValue>) -> Result<ShareRequest, String> {
    let text = |key: &str| {
        wire.get(key)
            .and_then(|value| value.downcast_ref::<&str>().ok())
            .unwrap_or_default()
            .to_owned()
    };
    let list = |key: &str| {
        wire.get(key)
            .and_then(|value| value.try_clone().ok())
            .and_then(|value| Vec::<String>::try_from(value).ok())
            .unwrap_or_default()
    };
    ShareFields {
        files: list("files"),
        links: list("links"),
        text: text("text"),
        title: text("title"),
        task: wire.get("task").map(|_| text("task")),
        new: wire
            .get("new")
            .and_then(|value| value.downcast_ref::<bool>().ok())
            .unwrap_or(false),
    }
    .check()
}

/// The key `platform_data` carries the activation token under.
const ACTIVATION_TOKEN: &str = "activation-token";

/// The key `platform_data` carries the legacy startup id under.
const STARTUP_ID: &str = "desktop-startup-id";

/// What the desktop gave a launch so the window it asks for can take focus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PlatformData {
    /// `XDG_ACTIVATION_TOKEN`.
    pub(crate) activation_token: Option<String>,
    /// `DESKTOP_STARTUP_ID`.
    pub(crate) startup_id: Option<String>,
}

impl PlatformData {
    /// What this process was started with.
    pub(crate) fn from_environment() -> Self {
        let read = |name| env::var(name).ok().filter(|value| !value.is_empty());
        Self {
            activation_token: read("XDG_ACTIVATION_TOKEN"),
            startup_id: read("DESKTOP_STARTUP_ID"),
        }
    }

    /// The `a{sv}` `Activate` takes.
    fn to_wire(&self) -> HashMap<&'static str, Value<'_>> {
        [
            (ACTIVATION_TOKEN, self.activation_token.as_deref()),
            (STARTUP_ID, self.startup_id.as_deref()),
        ]
        .into_iter()
        .filter_map(|(key, value)| Some((key, Value::from(value?))))
        .collect()
    }

    /// What an `Activate` call carried. Anything else in it is ignored.
    fn from_wire(wire: &HashMap<String, OwnedValue>) -> Self {
        let text = |key: &str| {
            wire.get(key)
                .and_then(|value| value.downcast_ref::<&str>().ok())
                .map(str::to_owned)
        };
        Self {
            activation_token: text(ACTIVATION_TOKEN),
            startup_id: text(STARTUP_ID),
        }
    }
}

/// Takes the bus name on the session bus, or hands `forward` to whoever has
/// it, along with what the desktop gave this launch to take focus with.
pub(crate) async fn claim(forward: Option<Forward>) -> Claim {
    match Connection::session().await {
        Ok(connection) => claim_on(connection, forward, &PlatformData::from_environment()).await,
        Err(error) => Claim::Alone(error.to_string()),
    }
}

/// [`claim`] on `connection`.
async fn claim_on(
    connection: Connection,
    forward: Option<Forward>,
    platform: &PlatformData,
) -> Claim {
    let (sender, commands) = mpsc::unbounded_channel();
    let owned = async {
        // Serve first, so a call arriving the moment the name is ours isn't
        // lost.
        connection
            .object_server()
            .at(OBJECT_PATH, Control { commands: sender })
            .await?;
        connection
            .request_name_with_flags(BUS_NAME, RequestNameFlags::DoNotQueue.into())
            .await
    };
    match owned.await {
        Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => Claim::Owner {
            connection,
            commands,
        },
        // zbus reports a taken name as an error when asked not to queue.
        Ok(RequestNameReply::Exists | RequestNameReply::InQueue) | Err(zbus::Error::NameTaken) => {
            hand_over(&connection, forward, platform).await
        }
        Err(error) => Claim::Alone(error.to_string()),
    }
}

/// Asks the Concierge that owns the name to do `forward`.
async fn hand_over(
    connection: &Connection,
    forward: Option<Forward>,
    platform: &PlatformData,
) -> Claim {
    let Some(forward) = forward else {
        return Claim::Forwarded;
    };
    match tokio::time::timeout(FORWARD_TIMEOUT, call(connection, &forward, platform)).await {
        Ok(Ok(())) => Claim::Forwarded,
        Ok(Err(error)) => Claim::Refused(error.to_string()),
        Err(_elapsed) => Claim::Refused("it didn't answer".to_owned()),
    }
}

/// Calls `Activate(action, platform_data)` or `Share(share,
/// platform_data)` on the running UI.
async fn call(
    connection: &Connection,
    forward: &Forward,
    platform: &PlatformData,
) -> zbus::Result<()> {
    let path = OBJECT_PATH;
    match forward {
        Forward::Activate(action) => {
            let body = (action.name(), platform.to_wire());
            connection
                .call_method(Some(BUS_NAME), path, Some(INTERFACE), "Activate", &body)
                .await?
        }
        Forward::Share(request) => {
            let body = (share_to_wire(request), platform.to_wire());
            connection
                .call_method(Some(BUS_NAME), path, Some(INTERFACE), "Share", &body)
                .await?
        }
    };
    Ok(())
}

/// The object a second launch calls.
#[derive(Debug)]
struct Control {
    commands: UnboundedSender<Received>,
}

#[zbus::interface(name = "dev.ensemblr.concierge.Control")]
impl Control {
    /// Does `action`: "main" brings the Main window forward, "quick-panel"
    /// opens the Quick panel or closes it. `platform_data` may carry the
    /// caller's `activation-token` and `desktop-startup-id`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands a method's arguments over by value"
    )]
    fn activate(
        &self,
        action: &str,
        platform_data: HashMap<String, OwnedValue>,
    ) -> fdo::Result<()> {
        let parsed = Action::named(action).map_err(fdo::Error::InvalidArgs)?;
        let platform = PlatformData::from_wire(&platform_data);
        tracing::debug!(
            action,
            activation_token = platform.activation_token.is_some(),
            startup_id = platform.startup_id.is_some(),
            "asked to activate"
        );
        self.commands
            .send(Received::now(parsed.command(), Source::SecondLaunch))
            .map_err(|_closed| fdo::Error::Failed("Concierge is quitting.".to_owned()))
    }

    /// Puts `share` in a Task's Composer as a draft, asking which Task in
    /// the Share picker unless it names one; never sends it. Its keys are
    /// in this module's documentation.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands a method's arguments over by value"
    )]
    fn share(
        &self,
        share: HashMap<String, OwnedValue>,
        platform_data: HashMap<String, OwnedValue>,
    ) -> fdo::Result<()> {
        let request = share_from_wire(&share).map_err(fdo::Error::InvalidArgs)?;
        let platform = PlatformData::from_wire(&platform_data);
        tracing::debug!(
            files = request.share.files().len(),
            links = request.share.links().len(),
            text = request.share.text().len(),
            activation_token = platform.activation_token.is_some(),
            "asked to share"
        );
        self.commands
            .send(Received::now(
                UiCommand::Share(Box::new(request)),
                Source::SecondLaunch,
            ))
            .map_err(|_closed| fdo::Error::Failed("Concierge is quitting.".to_owned()))
    }

    /// Opens the Task with the id `task` in the Main window and brings the
    /// window forward. The daemon calls it when the user clicks one of its
    /// notifications, with the click's `activation-token` in
    /// `platform_data` when the notification server gave one.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "zbus hands a method's arguments over by value"
    )]
    fn open_task(&self, task: &str, platform_data: HashMap<String, OwnedValue>) -> fdo::Result<()> {
        let task: TaskId = task
            .parse()
            .map_err(|_| fdo::Error::InvalidArgs(format!("{task:?} isn't a Task id")))?;
        let platform = PlatformData::from_wire(&platform_data);
        tracing::debug!(
            %task,
            activation_token = platform.activation_token.is_some(),
            "asked to open a Task"
        );
        self.commands
            .send(Received::now(
                UiCommand::OpenTask(task),
                Source::SecondLaunch,
            ))
            .map_err(|_closed| fdo::Error::Failed("Concierge is quitting.".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::Duration;

    use tokio::sync::mpsc;
    use tokio::time::timeout;
    use zbus::zvariant::{OwnedValue, Value};

    use concierge_core::Share;

    use super::{
        Action, BUS_NAME, Claim, Forward, INTERFACE, OBJECT_PATH, PlatformData, claim_on,
        share_from_wire, share_to_wire,
    };
    use crate::command::{Received, ShareRequest, ShareTarget, Source, UiCommand};
    use ensemblr_host::test_bus::PrivateBus;

    /// Claims the name on `bus`, or fails the test. Returns the connection
    /// that holds it and the commands that reach it.
    async fn own(bus: &PrivateBus) -> (zbus::Connection, mpsc::UnboundedReceiver<Received>) {
        match claim_on(bus.connect().await, None, &PlatformData::default()).await {
            Claim::Owner {
                connection,
                commands,
            } => (connection, commands),
            _ => panic!("expected to own the name"),
        }
    }

    /// `wire` as the owner receives it.
    fn received(wire: HashMap<&str, Value<'_>>) -> HashMap<String, OwnedValue> {
        wire.into_iter()
            .map(|(key, value)| (key.to_owned(), OwnedValue::try_from(value).unwrap()))
            .collect()
    }

    fn request(target: ShareTarget) -> ShareRequest {
        ShareRequest {
            share: Share::new()
                .with_file("/tmp/a.png")
                .with_link("https://example.com")
                .with_text("hello")
                .with_title("Example"),
            target,
        }
    }

    #[test]
    fn a_share_travels_as_an_a_sv_and_comes_back() {
        let task = "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap();
        for target in [
            ShareTarget::Picker,
            ShareTarget::Task(task),
            ShareTarget::NewChat,
        ] {
            let sent = request(target);

            let back = share_from_wire(&received(share_to_wire(&sent).into_iter().collect()));

            assert_eq!(back, Ok(sent));
        }
    }

    #[test]
    fn the_owner_checks_a_share_again_and_refuses_an_empty_one() {
        let wire = received(HashMap::from([
            ("files", Value::from(vec!["relative.txt".to_owned()])),
            ("text", Value::from("hi\u{202E}")),
            ("links", Value::from(vec!["javascript:x".to_owned()])),
            ("other", Value::from(7_u32)),
        ]));

        let checked = share_from_wire(&wire).unwrap();

        assert_eq!(checked.share.text(), "hi");
        assert_eq!(checked.share.files().len(), 0);
        assert_eq!(checked.share.links().len(), 0);
        assert!(share_from_wire(&HashMap::new()).is_err());
        assert!(
            share_from_wire(&received(HashMap::from([
                ("text", Value::from("hi")),
                ("task", Value::from("nope")),
            ])))
            .unwrap_err()
            .contains("Task id")
        );
    }

    #[test]
    fn what_the_desktop_gave_a_launch_travels_as_an_a_sv_and_comes_back() {
        let given = PlatformData {
            activation_token: Some("token-1".to_owned()),
            startup_id: Some("startup-1".to_owned()),
        };
        let wire: HashMap<String, OwnedValue> = given
            .to_wire()
            .into_iter()
            .map(|(key, value)| (key.to_owned(), OwnedValue::try_from(value).unwrap()))
            .collect();

        assert_eq!(
            wire["activation-token"].downcast_ref::<&str>(),
            Ok("token-1")
        );
        assert_eq!(PlatformData::from_wire(&wire), given);
        assert!(PlatformData::default().to_wire().is_empty());
        assert_eq!(
            PlatformData::from_wire(&HashMap::new()),
            PlatformData::default()
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_first_launch_owns_the_name_and_a_second_hands_it_the_request() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let platform = PlatformData {
            activation_token: Some("token-1".to_owned()),
            startup_id: None,
        };

        let first = claim_on(
            bus.connect().await,
            Some(Forward::Activate(Action::Main)),
            &platform,
        )
        .await;
        let Claim::Owner {
            connection,
            mut commands,
        } = first
        else {
            panic!("expected the first launch to own the name, got {first:?}");
        };
        let second = claim_on(
            bus.connect().await,
            Some(Forward::Activate(Action::QuickPanel)),
            &platform,
        )
        .await;

        assert!(matches!(second, Claim::Forwarded), "{second:?}");
        let received = timeout(crate::state::fake_daemon::PATIENCE, commands.recv())
            .await
            .expect("the owner hears the request")
            .expect("the channel is open");
        assert_eq!(received.command, UiCommand::ToggleQuickPanel);
        assert_eq!(received.source, Source::SecondLaunch);
        drop(connection);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_second_launch_hands_its_share_to_the_running_app() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let (connection, mut commands) = own(&bus).await;
        let sent = request(ShareTarget::Picker);

        let second = claim_on(
            bus.connect().await,
            Some(Forward::Share(sent.clone())),
            &PlatformData::default(),
        )
        .await;

        assert!(matches!(second, Claim::Forwarded), "{second:?}");
        let received = timeout(crate::state::fake_daemon::PATIENCE, commands.recv())
            .await
            .expect("the owner hears the share")
            .expect("the channel is open");
        assert_eq!(received.command, UiCommand::Share(Box::new(sent)));
        drop(connection);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_login_autostart_asks_a_running_app_for_nothing() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let (connection, mut commands) = own(&bus).await;

        let again = claim_on(bus.connect().await, None, &PlatformData::default()).await;

        assert!(matches!(again, Claim::Forwarded), "{again:?}");
        assert!(commands.try_recv().is_err());
        drop(connection);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_name_held_by_something_that_doesnt_answer_refuses_the_request() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        // Owns the name but serves no Control object.
        let squatter = bus.connect().await;
        squatter.request_name(BUS_NAME).await.unwrap();

        let claim = claim_on(
            bus.connect().await,
            Some(Forward::Activate(Action::Main)),
            &PlatformData::default(),
        )
        .await;

        assert!(matches!(claim, Claim::Refused(_)), "{claim:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_action_the_owner_doesnt_know_is_refused_by_name() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let Claim::Owner { connection, .. } =
            claim_on(bus.connect().await, None, &PlatformData::default()).await
        else {
            panic!("expected to own the name");
        };
        let caller = bus.connect().await;
        let nothing: HashMap<&str, Value<'_>> = HashMap::new();

        let answer = caller
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "Activate",
                &("frobnicate", nothing),
            )
            .await;

        let error = answer.unwrap_err().to_string();
        assert!(error.contains("frobnicate"), "{error}");
        drop(connection);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_clicked_notification_opens_its_task_and_a_bad_id_is_refused() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let (connection, mut commands) = own(&bus).await;
        let daemon = bus.connect().await;
        let task = "0190f0e2-6c1e-7b1a-9f00-000000000001";
        let token = HashMap::from([("activation-token", Value::from("token-1"))]);

        daemon
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "OpenTask",
                &(task, token),
            )
            .await
            .unwrap();
        let refused = daemon
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(INTERFACE),
                "OpenTask",
                &("nope", HashMap::<&str, Value<'_>>::new()),
            )
            .await;

        let received = timeout(crate::state::fake_daemon::PATIENCE, commands.recv())
            .await
            .expect("the owner hears the request")
            .expect("the channel is open");
        assert_eq!(received.command, UiCommand::OpenTask(task.parse().unwrap()));
        assert_eq!(received.source, Source::SecondLaunch);
        let error = refused.unwrap_err().to_string();
        assert!(error.contains("isn't a Task id"), "{error}");
        assert!(commands.try_recv().is_err());
        drop(connection);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_name_is_free_again_once_the_owner_is_gone() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let first = claim_on(bus.connect().await, None, &PlatformData::default()).await;
        let Claim::Owner { connection, .. } = first else {
            panic!("expected to own the name");
        };
        drop(connection);

        // The bus releases the name when the connection closes; give it a
        // moment to notice.
        let mut second = Claim::Forwarded;
        let deadline = tokio::time::Instant::now() + crate::state::fake_daemon::PATIENCE;
        while tokio::time::Instant::now() < deadline {
            second = claim_on(bus.connect().await, None, &PlatformData::default()).await;
            if matches!(second, Claim::Owner { .. }) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        assert!(matches!(second, Claim::Owner { .. }), "{second:?}");
    }
}
