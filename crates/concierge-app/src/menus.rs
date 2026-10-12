//! The menu bar's menus on macOS (ADR 0063): the app menu and the Edit
//! menu every Mac app has.
//!
//! The Edit menu's items carry their OS actions, so AppKit fills in their
//! keys and the text fields' own actions do the work. Settings… and Close
//! All Windows are the in-app shortcuts' actions, so the menu shows the keys
//! the user picked for them.
//!
//! The app menu has no Quit. Quit's shortcut, ⌘Q, closes the windows and
//! Concierge stays in the menu bar; the menu-bar icon's Quit ends it (ADR
//! 0063).

use gpui::{App, KeyBinding, Menu, MenuItem, OsAction, actions};
use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};

use crate::ui::main_window::{OpenSettings, Quit};

actions!(
    concierge_menu,
    [
        /// Shows Settings' About section.
        About,
        /// Hides Concierge's windows.
        HideApp,
        /// Hides every other app's windows.
        HideOthers,
        /// Shows every app's windows again.
        ShowAll
    ]
);

/// Puts Concierge's menus in the menu bar, with the keys every Mac app
/// hides itself and the others with.
pub(crate) fn set(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
    ]);
    cx.set_menus([
        Menu::new("Concierge").items([
            MenuItem::action("About Concierge", About),
            MenuItem::separator(),
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Hide Concierge", HideApp),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
            MenuItem::action("Close All Windows", Quit),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
        ]),
    ]);
}
