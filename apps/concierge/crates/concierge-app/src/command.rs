//! [`UiCommand`]: what the tray, the global hotkey, a second launch and on
//! macOS the menu bar's Quick panel item ask the running UI to do. One
//! consumer in `app` carries them out, whichever way they came in.

use std::time::Instant;

use concierge_core::{Share, TaskId};

/// Something the user asked for from outside a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UiCommand {
    /// Bring the Main window forward, opening it if it isn't open.
    OpenMain,
    /// Start a Chat in the Main window.
    NewChat,
    /// Open Settings in the Main window and bring the window forward,
    /// opening it if it isn't open.
    OpenSettings,
    /// Open the Quick panel, or bring it forward if it is open.
    OpenQuickPanel,
    /// Open the Quick panel, or close it if it is open. The hotkey does this.
    ToggleQuickPanel,
    /// Put what another app sent in a Task's Composer (ADR 0039).
    Share(Box<ShareRequest>),
    /// Open the Share picker with the text selected on screen, read once
    /// the picker has the keyboard.
    ShareSelection,
    /// Open this Task in the Main window and bring the window forward: the
    /// user clicked a notification the daemon raised for it (ADR 0049).
    OpenTask(TaskId),
}

/// What another app sent, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShareRequest {
    pub(crate) share: Share,
    pub(crate) target: ShareTarget,
}

/// Where a Share goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShareTarget {
    /// The Share picker asks the user.
    Picker,
    /// This Task's Composer, without asking. Only the command line and the
    /// session bus name one; a `concierge://share` link can't.
    Task(TaskId),
    /// A new Chat's Composer, without asking.
    NewChat,
}

/// Where a command came from, for the latency log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The tray icon or its menu.
    Tray,
    /// The XDG `GlobalShortcuts` portal.
    Hotkey,
    /// Another `concierge-app`, over D-Bus on Linux and the running app's
    /// socket on macOS, or on Linux a click on one of the daemon's
    /// notifications.
    SecondLaunch,
    /// This process's own command line.
    Launch,
    /// Files or a link macOS asked the app to open, from the Share extension,
    /// Finder or a web page (ADR 0292).
    Opened,
    /// The menu bar's menus on macOS.
    #[cfg_attr(
        all(not(target_os = "macos"), not(test)),
        expect(dead_code, reason = "only macOS has the menu bar's menus")
    )]
    MenuBar,
}

/// How the latency log names [`Source::SecondLaunch`]: the way it came.
const SECOND_LAUNCH: &str = if cfg!(target_os = "macos") {
    "socket"
} else {
    "dbus"
};

impl Source {
    /// How the latency log names it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Tray => "tray",
            Self::Hotkey => "hotkey",
            Self::SecondLaunch => SECOND_LAUNCH,
            Self::Launch => "launch",
            Self::Opened => "opened",
            Self::MenuBar => "menu",
        }
    }
}

/// A command and when it reached this process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Received {
    pub(crate) command: UiCommand,
    pub(crate) source: Source,
    /// When it arrived, before any of the UI's own work.
    pub(crate) at: Instant,
}

impl Received {
    /// `command` from `source`, arriving now.
    pub(crate) fn now(command: UiCommand, source: Source) -> Self {
        Self {
            command,
            source,
            at: Instant::now(),
        }
    }
}
