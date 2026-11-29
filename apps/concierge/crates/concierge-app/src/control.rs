//! One Concierge per session. The first `concierge-app` owns the session's
//! single instance; a second finds it taken, asks the owner to do what it
//! was launched for and exits. That is how `concierge-app --quick-panel`
//! reaches the running UI, how every app that shares something with
//! Concierge does (ADR 0039), and how the daemon opens the Task a clicked
//! notification is about (ADR 0049).
//!
//! Linux owns the D-Bus name `dev.ensemblr.concierge` (ADR 0020); macOS
//! listens on a Unix socket in the app's data directory (ADR 0063). Either
//! way the owner checks every request again, and the same [`Forward`]s
//! travel. Run [`claim`] on the tokio runtime.

use concierge_core::Share;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::command::{Received, ShareRequest, ShareTarget, UiCommand};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", test))]
mod socket;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

pub(crate) use platform::{Connection, claim};

/// What a launch asks the running UI to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Bring the Main window forward.
    Main,
    /// Open the Quick panel, or close it if it is open.
    QuickPanel,
    /// Open the Share picker with the text selected on screen.
    ShareSelection,
}

impl Action {
    /// Every action, in the order the error for an unknown one lists them.
    const ALL: [Self; 3] = [Self::Main, Self::QuickPanel, Self::ShareSelection];

    /// The name a request carries it by.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::QuickPanel => "quick-panel",
            Self::ShareSelection => "share-selection",
        }
    }

    /// The action a request named, if it is one.
    pub(crate) fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.name() == name)
    }

    /// The action named `name`, or why the owner refuses it: the actions it
    /// knows, by name.
    fn named(name: &str) -> Result<Self, String> {
        Self::parse(name).ok_or_else(|| {
            let known: Vec<String> = Self::ALL
                .iter()
                .map(|action| format!("{:?}", action.name()))
                .collect();
            format!("unknown action {name:?}; use one of {}", known.join(", "))
        })
    }

    /// What the UI does for it.
    pub(crate) const fn command(self) -> UiCommand {
        match self {
            Self::Main => UiCommand::OpenMain,
            Self::QuickPanel => UiCommand::ToggleQuickPanel,
            Self::ShareSelection => UiCommand::ShareSelection,
        }
    }
}

/// What a launch hands the running UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Forward {
    /// `Activate(action)`.
    Activate(Action),
    /// `Share(share)`.
    Share(ShareRequest),
}

/// Who this process turned out to be. `C` is what the owner keeps open to
/// serve requests: this platform's [`Connection`].
#[derive(Debug)]
pub(crate) enum Claim<C = Connection> {
    /// The running Concierge. `connection` serves requests until it is
    /// dropped, and the commands it receives arrive on `commands`.
    Owner {
        connection: C,
        commands: UnboundedReceiver<Received>,
    },
    /// Another Concierge is running and was asked to do what this launch was
    /// for.
    Forwarded,
    /// Another Concierge owns the single instance but didn't take the
    /// request.
    Refused(String),
    /// The single instance can't be set up, as when the session bus can't
    /// be reached. The app runs anyway; a second launch starts a second app.
    Alone(String),
}

/// A Share as a request carries it, before the owner checks it: what both
/// platforms' requests hold, under the same names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ShareFields {
    files: Vec<String>,
    links: Vec<String>,
    text: String,
    title: String,
    /// The Task it goes to, as the request wrote its id.
    task: Option<String>,
    /// It goes to a new Chat.
    new: bool,
}

impl ShareFields {
    /// What a request carries for `request`.
    fn of(request: &ShareRequest) -> Self {
        let share = &request.share;
        let (task, new) = match request.target {
            ShareTarget::Picker => (None, false),
            ShareTarget::Task(task) => (Some(task.to_string()), false),
            ShareTarget::NewChat => (None, true),
        };
        Self {
            files: share
                .files()
                .iter()
                .map(|file| file.to_string_lossy().into_owned())
                .collect(),
            links: share.links().to_vec(),
            text: share.text().to_owned(),
            title: share.title().unwrap_or_default().to_owned(),
            task,
            new,
        }
    }

    /// The Share, checked as any Share is, or why the owner refuses it. A
    /// Task named wins over `new`.
    fn check(self) -> Result<ShareRequest, String> {
        let mut share = self.files.iter().fold(Share::new(), Share::with_file);
        share = self
            .links
            .iter()
            .fold(share, |share, link| share.with_link(link));
        share = share.with_text(&self.text).with_title(&self.title);
        let target = match (self.task, self.new) {
            (Some(task), _) => ShareTarget::Task(
                task.parse()
                    .map_err(|_| format!("{task:?} isn't a Task id"))?,
            ),
            (None, true) => ShareTarget::NewChat,
            (None, false) => ShareTarget::Picker,
        };
        if share.is_empty() {
            return Err("there's nothing to share: give files, links or text".to_owned());
        }
        Ok(ShareRequest { share, target })
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::Share;

    use super::{Action, ShareFields};
    use crate::command::{ShareRequest, ShareTarget, UiCommand};

    #[test]
    fn an_action_is_found_by_the_name_a_request_carries() {
        for action in Action::ALL {
            assert_eq!(Action::parse(action.name()), Some(action));
        }
        assert_eq!(Action::parse("quit"), None);
        assert_eq!(Action::parse("Quick-Panel"), None);
    }

    #[test]
    fn an_unknown_action_is_refused_with_the_ones_the_owner_knows() {
        let refused = Action::named("frobnicate").unwrap_err();

        assert!(refused.contains("frobnicate"), "{refused}");
        assert!(refused.contains("\"quick-panel\""), "{refused}");
    }

    #[test]
    fn the_quick_panel_action_toggles_like_the_hotkey() {
        assert_eq!(Action::QuickPanel.command(), UiCommand::ToggleQuickPanel);
        assert_eq!(Action::Main.command(), UiCommand::OpenMain);
        assert_eq!(Action::ShareSelection.command(), UiCommand::ShareSelection);
    }

    #[test]
    fn a_shares_fields_check_back_into_the_same_share() {
        let task = "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap();
        for target in [
            ShareTarget::Picker,
            ShareTarget::Task(task),
            ShareTarget::NewChat,
        ] {
            let sent = ShareRequest {
                share: Share::new()
                    .with_file("/tmp/a.png")
                    .with_link("https://example.com")
                    .with_text("hello")
                    .with_title("Example"),
                target,
            };

            assert_eq!(ShareFields::of(&sent).check(), Ok(sent));
        }
    }

    #[test]
    fn checking_a_share_drops_what_no_share_takes_and_refuses_an_empty_one() {
        let fields = ShareFields {
            files: vec!["relative.txt".to_owned()],
            links: vec!["javascript:x".to_owned()],
            text: "hi\u{202E}".to_owned(),
            ..ShareFields::default()
        };

        let checked = fields.check().unwrap();

        assert_eq!(checked.share.text(), "hi");
        assert_eq!(checked.share.files().len(), 0);
        assert_eq!(checked.share.links().len(), 0);
        assert!(ShareFields::default().check().is_err());
        let bad_task = ShareFields {
            text: "hi".to_owned(),
            task: Some("nope".to_owned()),
            ..ShareFields::default()
        };
        assert!(bad_task.check().unwrap_err().contains("Task id"));
    }
}
