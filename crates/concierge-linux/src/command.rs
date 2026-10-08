//! [`UiCommand`]: what the tray, the global hotkey and a second launch ask
//! the running UI to do. One consumer in `app` carries them out, whichever
//! way they came in.

use std::time::Instant;

/// Something the user asked for from outside a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UiCommand {
    /// Bring the Main window forward, opening it if it isn't open.
    OpenMain,
    /// Start a Chat in the Main window.
    NewChat,
    /// Open the Quick panel, or bring it forward if it is open.
    OpenQuickPanel,
    /// Open the Quick panel, or close it if it is open. The hotkey does this.
    ToggleQuickPanel,
}

/// Where a command came from, for the latency log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The tray icon or its menu.
    Tray,
    /// The XDG `GlobalShortcuts` portal.
    Hotkey,
    /// Another `concierge-linux`, over D-Bus.
    DBus,
    /// This process's own command line.
    Launch,
}

impl Source {
    /// How the latency log names it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Tray => "tray",
            Self::Hotkey => "hotkey",
            Self::DBus => "dbus",
            Self::Launch => "launch",
        }
    }
}

/// A command and when it reached this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
