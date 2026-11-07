//! How both apps write a key chord for a person to read: ⌘ ⌥ ⇧ on macOS,
//! Ctrl Alt Shift on Linux. A snapshot sets [`KeyStyle`] from the chrome it
//! draws, so a Linux band never shows ⌘ because the build machine is a Mac.

use gpui::{App, Global};

/// Whether keycaps are drawn as macOS draws them, where it isn't this
/// platform's own way: the snapshots of the other platform's chrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyStyle {
    /// ⌘ ⌥ ⇧ rather than Ctrl Alt Shift.
    pub mac: bool,
}

impl Global for KeyStyle {}

/// Whether to draw the Mac's keycaps: the [`KeyStyle`] when one is set,
/// else this platform's.
#[must_use]
pub fn mac(cx: &App) -> bool {
    cx.try_global::<KeyStyle>()
        .map_or(cfg!(target_os = "macos"), |style| style.mac)
}

/// `key` with the secondary modifier, as `mac` writes it: "⌘1", "Ctrl+1".
#[must_use]
pub fn secondary(key: &str, mac: bool) -> String {
    if mac {
        format!("⌘{key}")
    } else {
        format!("Ctrl+{key}")
    }
}

#[cfg(test)]
mod tests {
    use super::secondary;

    #[test]
    fn the_secondary_modifier_is_command_on_the_mac_and_ctrl_on_linux() {
        assert_eq!(secondary("1", true), "⌘1");
        assert_eq!(secondary("1", false), "Ctrl+1");
        assert_eq!(secondary("↵", false), "Ctrl+↵");
    }
}
