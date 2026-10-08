//! One Concierge per session, reached over D-Bus (ADR 0020).
//!
//! The running UI owns the bus name `com.theswisscheese.concierge` and
//! serves `Activate(action)` at `/com/theswisscheese/concierge`. A second
//! `concierge-linux` finds the name taken, asks the owner to do what it was
//! launched for and exits. That is how `concierge-linux --quick-panel`, bound
//! to a key in a compositor without the `GlobalShortcuts` portal, reaches the
//! running UI. Run it on the tokio runtime.

use std::time::Duration;

use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use zbus::Connection;
use zbus::fdo::{self, RequestNameFlags, RequestNameReply};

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

/// Takes the bus name, or hands `forward` to whoever has it.
pub(crate) async fn claim(forward: Option<Action>) -> Claim {
    let connection = match Connection::session().await {
        Ok(connection) => connection,
        Err(error) => return Claim::Alone(error.to_string()),
    };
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
            hand_over(&connection, forward).await
        }
        Err(error) => Claim::Alone(error.to_string()),
    }
}

/// Asks the Concierge that owns the name to do `forward`.
async fn hand_over(connection: &Connection, forward: Option<Action>) -> Claim {
    let Some(action) = forward else {
        return Claim::Forwarded;
    };
    match tokio::time::timeout(FORWARD_TIMEOUT, activate(connection, action)).await {
        Ok(Ok(())) => Claim::Forwarded,
        Ok(Err(error)) => Claim::Refused(error.to_string()),
        Err(_elapsed) => Claim::Refused("it didn't answer".to_owned()),
    }
}

/// Calls `Activate(action)` on the running UI.
async fn activate(connection: &Connection, action: Action) -> zbus::Result<()> {
    connection
        .call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "Activate",
            &(action.name(),),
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
    /// opens the Quick panel or closes it.
    fn activate(&self, action: &str) -> fdo::Result<()> {
        let Some(parsed) = Action::parse(action) else {
            return Err(fdo::Error::InvalidArgs(format!(
                "unknown action {action:?}; use \"main\" or \"quick-panel\""
            )));
        };
        self.commands
            .send(Received::now(parsed.command(), Source::DBus))
            .map_err(|_closed| fdo::Error::Failed("Concierge is quitting.".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::Action;
    use crate::command::UiCommand;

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
}
