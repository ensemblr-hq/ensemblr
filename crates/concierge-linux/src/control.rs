//! One Concierge per session, reached over D-Bus (ADR 0020).
//!
//! The running UI owns the bus name `com.theswisscheese.concierge` and
//! serves `Activate(action, platform_data)` at `/com/theswisscheese/concierge`.
//! A second `concierge-linux` finds the name taken, asks the owner to do what
//! it was launched for and exits. That is how `concierge-linux --quick-panel`,
//! bound to a key in a compositor without the `GlobalShortcuts` portal,
//! reaches the running UI. Run it on the tokio runtime.
//!
//! `platform_data` is the `a{sv}` of the freedesktop Application interface:
//! the second launch passes the `activation-token` it was started with
//! (`XDG_ACTIVATION_TOKEN`) and the `desktop-startup-id` (`DESKTOP_STARTUP_ID`)
//! so the owner can be given focus. The owner reads them but GPUI has no way
//! to focus an open window with someone else's token yet (ADR 0020).

use std::collections::HashMap;
use std::env;
use std::time::Duration;

use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use zbus::Connection;
use zbus::fdo::{self, RequestNameFlags, RequestNameReply};
use zbus::zvariant::{OwnedValue, Value};

use crate::command::{Received, Source, UiCommand};

/// The well-known name the running UI owns: the app id.
pub(crate) const BUS_NAME: &str = "com.theswisscheese.concierge";

/// Where the control object lives.
pub(crate) const OBJECT_PATH: &str = "/com/theswisscheese/concierge";

/// The control object's interface.
pub(crate) const INTERFACE: &str = "com.theswisscheese.concierge.Control";

/// How long a second launch waits for the running UI to answer.
const FORWARD_TIMEOUT: Duration = Duration::from_secs(5);

/// What a launch asks the running UI to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Bring the Main window forward.
    Main,
    /// Open the Quick panel, or close it if it is open.
    QuickPanel,
}

impl Action {
    /// The name `Activate` takes.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::QuickPanel => "quick-panel",
        }
    }

    /// The action `Activate` was called with, if it is one.
    pub(crate) fn parse(name: &str) -> Option<Self> {
        [Self::Main, Self::QuickPanel]
            .into_iter()
            .find(|action| action.name() == name)
    }

    /// What the UI does for it.
    pub(crate) const fn command(self) -> UiCommand {
        match self {
            Self::Main => UiCommand::OpenMain,
            Self::QuickPanel => UiCommand::ToggleQuickPanel,
        }
    }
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

/// Who this process turned out to be.
#[derive(Debug)]
pub(crate) enum Claim {
    /// The running Concierge. The connection serves `Activate` until it is
    /// dropped, and the commands it receives arrive on `commands`.
    Owner {
        connection: Connection,
        commands: UnboundedReceiver<Received>,
    },
    /// Another Concierge is running and was asked to do what this launch was
    /// for.
    Forwarded,
    /// Another Concierge owns the name but didn't take the request.
    Refused(String),
    /// The session bus can't be reached, so there is no single instance.
    /// The app runs anyway; a second launch starts a second app.
    Alone(String),
}

/// Takes the bus name on the session bus, or hands `forward` to whoever has
/// it, along with what the desktop gave this launch to take focus with.
pub(crate) async fn claim(forward: Option<Action>) -> Claim {
    match Connection::session().await {
        Ok(connection) => claim_on(connection, forward, &PlatformData::from_environment()).await,
        Err(error) => Claim::Alone(error.to_string()),
    }
}

/// [`claim`] on `connection`.
async fn claim_on(
    connection: Connection,
    forward: Option<Action>,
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
    forward: Option<Action>,
    platform: &PlatformData,
) -> Claim {
    let Some(action) = forward else {
        return Claim::Forwarded;
    };
    match tokio::time::timeout(FORWARD_TIMEOUT, activate(connection, action, platform)).await {
        Ok(Ok(())) => Claim::Forwarded,
        Ok(Err(error)) => Claim::Refused(error.to_string()),
        Err(_elapsed) => Claim::Refused("it didn't answer".to_owned()),
    }
}

/// Calls `Activate(action, platform_data)` on the running UI.
async fn activate(
    connection: &Connection,
    action: Action,
    platform: &PlatformData,
) -> zbus::Result<()> {
    connection
        .call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "Activate",
            &(action.name(), platform.to_wire()),
        )
        .await?;
    Ok(())
}

/// The object a second launch calls.
#[derive(Debug)]
struct Control {
    commands: UnboundedSender<Received>,
}

#[zbus::interface(name = "com.theswisscheese.concierge.Control")]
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
        let Some(parsed) = Action::parse(action) else {
            return Err(fdo::Error::InvalidArgs(format!(
                "unknown action {action:?}; use \"main\" or \"quick-panel\""
            )));
        };
        let platform = PlatformData::from_wire(&platform_data);
        tracing::debug!(
            action,
            activation_token = platform.activation_token.is_some(),
            startup_id = platform.startup_id.is_some(),
            "asked to activate"
        );
        self.commands
            .send(Received::now(parsed.command(), Source::DBus))
            .map_err(|_closed| fdo::Error::Failed("Concierge is quitting.".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::Duration;

    use tokio::time::timeout;
    use zbus::zvariant::{OwnedValue, Value};

    use super::{Action, BUS_NAME, Claim, INTERFACE, OBJECT_PATH, PlatformData, claim_on};
    use crate::command::{Source, UiCommand};
    use crate::test_bus::PrivateBus;

    #[test]
    fn an_action_is_found_by_the_name_activate_takes() {
        for action in [Action::Main, Action::QuickPanel] {
            assert_eq!(Action::parse(action.name()), Some(action));
        }
        assert_eq!(Action::parse("quit"), None);
        assert_eq!(Action::parse("Quick-Panel"), None);
    }

    #[test]
    fn the_quick_panel_action_toggles_like_the_hotkey() {
        assert_eq!(Action::QuickPanel.command(), UiCommand::ToggleQuickPanel);
        assert_eq!(Action::Main.command(), UiCommand::OpenMain);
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

        let first = claim_on(bus.connect().await, Some(Action::Main), &platform).await;
        let Claim::Owner {
            connection,
            mut commands,
        } = first
        else {
            panic!("expected the first launch to own the name, got {first:?}");
        };
        let second = claim_on(bus.connect().await, Some(Action::QuickPanel), &platform).await;

        assert!(matches!(second, Claim::Forwarded), "{second:?}");
        let received = timeout(Duration::from_secs(5), commands.recv())
            .await
            .expect("the owner hears the request")
            .expect("the channel is open");
        assert_eq!(received.command, UiCommand::ToggleQuickPanel);
        assert_eq!(received.source, Source::DBus);
        drop(connection);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_login_autostart_asks_a_running_app_for_nothing() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let Claim::Owner {
            connection,
            mut commands,
        } = claim_on(bus.connect().await, None, &PlatformData::default()).await
        else {
            panic!("expected to own the name");
        };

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
            Some(Action::Main),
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
        for _ in 0..50 {
            second = claim_on(bus.connect().await, None, &PlatformData::default()).await;
            if matches!(second, Claim::Owner { .. }) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        assert!(matches!(second, Claim::Owner { .. }), "{second:?}");
    }
}
