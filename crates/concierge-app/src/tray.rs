//! The icon that keeps the app in reach with no window open: the tray icon
//! on Linux, over `StatusNotifierItem`, and the menu-bar icon on macOS, an
//! `NSStatusItem` with a template image (ADR 0063).
//!
//! Both offer the same menu, and both ask for attention while a Task waits
//! for the user, to allow something or to answer Claude's Questions: the
//! mark turns the brand's orange and the tooltip says how many Tasks wait.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
pub(crate) use linux::start;
#[cfg(target_os = "macos")]
pub(crate) use macos::start;

use crate::command::UiCommand;

/// What the tray tells the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrayEvent {
    /// The desktop shows the icon.
    Shown,
    /// The icon couldn't be registered.
    Unavailable(String),
    /// The user clicked the icon or chose an item that opens something.
    Command(UiCommand),
    /// The user chose "Quit".
    Quit,
}

/// The icon's menu, top to bottom: each item's label and what it asks for,
/// and `None` for a separator.
const MENU: [Option<(&str, TrayEvent)>; 6] = [
    Some(("Open Concierge", TrayEvent::Command(UiCommand::OpenMain))),
    Some(("Quick panel", TrayEvent::Command(UiCommand::OpenQuickPanel))),
    Some(("New Chat", TrayEvent::Command(UiCommand::NewChat))),
    None,
    Some((
        "Settings\u{2026}",
        TrayEvent::Command(UiCommand::OpenSettings),
    )),
    Some(("Quit", TrayEvent::Quit)),
];

/// The mark's colour while a Task waits for the user: the brand's orange,
/// which reads on light and dark panels alike.
const ATTENTION_RGB: [u8; 3] = [0xe8, 0x8c, 0x3b];

/// What the tooltip says while `waiting` Tasks wait for the user, if any
/// do.
fn waiting_note(waiting: usize) -> Option<String> {
    match waiting {
        0 => None,
        1 => Some("A Task needs you".to_owned()),
        waiting => Some(format!("{waiting} Tasks need you")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tooltip_says_how_many_tasks_wait() {
        assert_eq!(waiting_note(0), None);
        assert_eq!(waiting_note(1).as_deref(), Some("A Task needs you"));
        assert_eq!(waiting_note(3).as_deref(), Some("3 Tasks need you"));
    }

    #[test]
    fn the_menu_opens_the_app_and_ends_with_quit() {
        let labels: Vec<&str> = MENU.iter().flatten().map(|(label, _)| *label).collect();
        assert_eq!(
            labels,
            [
                "Open Concierge",
                "Quick panel",
                "New Chat",
                "Settings\u{2026}",
                "Quit"
            ]
        );
        assert_eq!(MENU.last(), Some(&Some(("Quit", TrayEvent::Quit))));
    }
}
