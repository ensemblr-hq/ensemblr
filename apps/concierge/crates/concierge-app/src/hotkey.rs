//! The global hotkey: the shortcuts that reach Concierge from any app.
//!
//! Linux asks the desktop for them over the XDG `GlobalShortcuts` portal,
//! and the desktop owns their keys (ADR 0020, 0040). macOS registers them
//! with the system itself, through `RegisterEventHotKey`, on the keys
//! [`SHORTCUTS`] suggest; that needs no Accessibility permission (ADR
//! 0063). Either way [`start`] reports the keys each shortcut is on, then
//! every press.

use crate::command::{Received, UiCommand};
use crate::model::status::Trigger;
use crate::words::msg;
use ensemblr_lang::Msg;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", test))]
mod symbols;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

pub(crate) use platform::start;

/// Set to anything, the app binds no global shortcut, and on Linux shows no
/// dialog asking to confirm one. A developer knob, for running a build on a
/// desktop whose shortcut settings shouldn't change, such as while measuring.
pub(crate) const OFF_SWITCH: &str = "CONCIERGE_NO_GLOBAL_SHORTCUTS";

/// A shortcut the app asks the desktop for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shortcut {
    /// The id presses are reported by. Keep it stable: the desktop
    /// remembers the keys the user chose under it.
    pub(crate) id: &'static str,
    /// What the desktop's shortcut settings call it.
    pub(crate) description: Msg,
    /// The keys suggested, in the XDG shortcuts notation. On Linux the
    /// desktop may pick others, and the user can change them; macOS binds
    /// these, with Control and Option for `CTRL` and `ALT`.
    pub(crate) preferred_trigger: &'static str,
    /// What a press does.
    pub(crate) command: UiCommand,
    /// The command line that does the same, for a desktop without the
    /// portal to bind to the keys instead.
    pub(crate) fallback: &'static str,
}

/// Every global shortcut, bound together.
pub(crate) const SHORTCUTS: &[Shortcut] = &[
    Shortcut {
        id: "quick-panel",
        description: msg("app-open-or-close-the-concierge-quick-panel"),
        preferred_trigger: "CTRL+ALT+space",
        command: UiCommand::ToggleQuickPanel,
        fallback: "concierge-app --quick-panel",
    },
    // The Share picker opens first and reads the selection once it has the
    // keyboard: on Wayland only the focused client gets it (ADR 0039).
    Shortcut {
        id: "share-selection",
        // macOS has no selection apart from the clipboard, so there the
        // picker reads what was copied.
        description: if cfg!(target_os = "macos") {
            msg("app-send-copied-text-to-concierge")
        } else {
            msg("app-send-selection-to-concierge")
        },
        preferred_trigger: "CTRL+ALT+S",
        command: UiCommand::ShareSelection,
        fallback: "concierge-app --share-selection",
    },
];

/// What the shortcut with `id` does, if it is one of [`SHORTCUTS`].
pub(crate) fn command_for(id: &str) -> Option<UiCommand> {
    SHORTCUTS
        .iter()
        .find(|shortcut| shortcut.id == id)
        .map(|shortcut| shortcut.command.clone())
}

/// What binding the shortcuts reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HotkeyEvent {
    /// The shortcuts are bound, or the desktop changed their keys.
    Bound {
        /// The keys of each shortcut bound.
        triggers: Vec<Trigger>,
        /// The desktop's settings for them can be opened, to change them.
        configurable: bool,
        /// They were bound just now, in a new session, rather than
        /// reported on new keys.
        fresh: bool,
    },
    /// No shortcut could be bound; the reason is for the notice.
    Unavailable(String),
    /// [`OFF_SWITCH`] is set.
    Off,
    /// The user pressed a shortcut.
    Pressed(Received),
    /// The desktop's settings for the shortcuts couldn't be opened, as when
    /// its portal back end lacks `ConfigureShortcuts`; the reason is for
    /// Settings.
    ConfigureFailed(String),
}

/// What the UI asks of the shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HotkeyRequest {
    /// Open the desktop's settings for the app's shortcuts, to change
    /// their keys. Asked while nothing is bound, it is dropped.
    Configure,
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{SHORTCUTS, command_for};
    use crate::command::UiCommand;

    #[test]
    fn the_quick_panel_shortcut_toggles_the_quick_panel() {
        assert_eq!(
            command_for("quick-panel"),
            Some(UiCommand::ToggleQuickPanel)
        );
    }

    #[test]
    fn the_selection_shortcut_opens_the_share_picker_for_the_selection() {
        assert_eq!(
            command_for("share-selection"),
            Some(UiCommand::ShareSelection)
        );
    }

    #[test]
    fn a_shortcut_the_app_never_bound_does_nothing() {
        assert_eq!(command_for("computer-use"), None);
        assert_eq!(command_for(""), None);
    }

    #[test]
    fn every_shortcut_has_its_own_id() {
        let ids: HashSet<_> = SHORTCUTS.iter().map(|shortcut| shortcut.id).collect();
        assert_eq!(ids.len(), SHORTCUTS.len());
    }
}
