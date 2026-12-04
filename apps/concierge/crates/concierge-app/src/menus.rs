//! The menu bar's menus on macOS (ADR 0063): the app menu, then File, Edit,
//! View, Window and Help, as every Mac app has them. Each item does
//! something the app already does elsewhere: a button, a shortcut, the
//! menu-bar icon's menu or a link in Settings.
//!
//! The Edit menu's editing items carry their OS actions, so AppKit fills in
//! their keys and the text fields' own actions do the work. The items the
//! in-app shortcuts also reach carry those shortcuts' actions, so the menu
//! shows the keys the user picked for them, and is set again when the user
//! picks others.
//!
//! The app menu has no Quit. Quit's shortcut, ⌘Q, closes the windows and
//! Concierge stays in the menu bar; the menu-bar icon's Quit ends it (ADR
//! 0063).

use ensemblr_lang::Msg;
use ensemblr_ui::timeline::rail::{NextPrompt, PreviousPrompt};
use gpui::{App, KeyBinding, Menu, MenuItem, OsAction, SystemMenuType, actions};
use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};

use crate::ui::main_window::{
    NewChat, NextTask, OpenSettings, PreviousTask, Quit, SearchTasks, ToggleOutputs, ToggleSidebar,
};
use crate::words::msg;

actions!(
    concierge_menu,
    [
        /// Shows Settings' About section.
        About,
        /// Asks the daemon to check for updates now.
        CheckForUpdates,
        /// Hides Concierge's windows.
        HideApp,
        /// Hides every other app's windows.
        HideOthers,
        /// Shows every app's windows again.
        ShowAll,
        /// Asks for a Folder, then starts a Cowork task in it.
        NewCoworkTask,
        /// Shows the sidebar's box to name a new Project.
        NewProject,
        /// Opens the editor for a new Automation.
        NewAutomation,
        /// Closes the window the user is in, as its close button does.
        CloseWindow,
        /// Minimizes the Main window to the Dock.
        Minimize,
        /// Zooms the Main window, as a double click on its title bar can.
        Zoom,
        /// Opens the Quick panel, or brings it forward.
        OpenQuickPanel,
        /// Shows Settings' list of shortcuts.
        ShowShortcuts,
        /// Shows Settings' Diagnostics.
        ShowDiagnostics,
        /// Opens Claude Code's setup guide in the browser.
        OpenSetupGuide,
        /// Opens Concierge's source on GitHub in the browser.
        OpenSource
    ]
);

/// The menu bar's menus, left to right.
const TITLES: [Msg; 6] = [
    msg("menus-title-app"),
    msg("menus-title-file"),
    msg("menus-title-edit"),
    msg("menus-title-view"),
    msg("menus-title-window"),
    msg("menus-title-help"),
];

/// Binds the keys every Mac app gives its own menu items. Call it before
/// the in-app shortcuts are bound: a later binding wins, so a shortcut the
/// user put on one of these keys keeps it.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-m", Minimize, None),
    ]);
}

/// Puts Concierge's menus in the menu bar, each item with the key the
/// keymap has for it now, and on macOS hands AppKit the Window menu, which
/// GPUI registers only under the literal title `Window`.
pub(crate) fn set(cx: &App) {
    cx.set_menus(menus());
    #[cfg(target_os = "macos")]
    ensemblr_ui::appkit::set_windows_menu(TITLES[4].get());
}

/// The menus, in [`TITLES`]' order.
fn menus() -> [Menu; 6] {
    let [app, file, edit, view, window, help] = TITLES;
    [
        Menu::new(app).items([
            MenuItem::action(msg("menus-about"), About),
            MenuItem::action(ensemblr_ui::updates::CHECK_COMMAND, CheckForUpdates),
            MenuItem::separator(),
            MenuItem::action(msg("menus-settings"), OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu(msg("menus-services"), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(msg("menus-hide-app"), HideApp),
            MenuItem::action(msg("menus-hide-others"), HideOthers),
            MenuItem::action(msg("menus-show-all"), ShowAll),
            MenuItem::separator(),
            MenuItem::action(msg("menus-close-all-windows"), Quit),
        ]),
        Menu::new(file).items([
            MenuItem::action(msg("menus-new-chat"), NewChat),
            MenuItem::action(msg("menus-new-cowork-task"), NewCoworkTask),
            MenuItem::action(msg("menus-new-project"), NewProject),
            MenuItem::action(msg("menus-new-automation"), NewAutomation),
            MenuItem::separator(),
            MenuItem::action(msg("menus-close-window"), CloseWindow),
        ]),
        Menu::new(edit).items([
            MenuItem::os_action(msg("menus-undo"), Undo, OsAction::Undo),
            MenuItem::os_action(msg("menus-redo"), Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action(msg("menus-cut"), Cut, OsAction::Cut),
            MenuItem::os_action(msg("menus-copy"), Copy, OsAction::Copy),
            MenuItem::os_action(msg("menus-paste"), Paste, OsAction::Paste),
            MenuItem::os_action(msg("menus-select-all"), SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action(msg("menus-search-tasks"), SearchTasks),
        ]),
        Menu::new(view).items([
            MenuItem::action(msg("menus-toggle-sidebar"), ToggleSidebar),
            MenuItem::action(msg("menus-toggle-outputs"), ToggleOutputs),
            MenuItem::separator(),
            MenuItem::action(msg("menus-previous-task"), PreviousTask),
            MenuItem::action(msg("menus-next-task"), NextTask),
            MenuItem::separator(),
            MenuItem::action(msg("menus-previous-prompt"), PreviousPrompt),
            MenuItem::action(msg("menus-next-prompt"), NextPrompt),
        ]),
        Menu::new(window).items([
            MenuItem::action(msg("menus-minimize"), Minimize),
            MenuItem::action(msg("menus-zoom"), Zoom),
            MenuItem::separator(),
            MenuItem::action(msg("menus-quick-panel"), OpenQuickPanel),
        ]),
        Menu::new(help).items([
            MenuItem::action(msg("menus-keyboard-shortcuts"), ShowShortcuts),
            MenuItem::action(msg("menus-diagnostics"), ShowDiagnostics),
            MenuItem::separator(),
            MenuItem::action(msg("menus-setup-guide"), OpenSetupGuide),
            MenuItem::action(msg("menus-concierge-on-github"), OpenSource),
        ]),
    ]
}

#[cfg(test)]
mod tests {
    use gpui::{Menu, MenuItem};

    use super::{TITLES, menus};

    /// The names of `menu`'s items, separators left out.
    fn labels(menu: &Menu) -> Vec<&str> {
        menu.items
            .iter()
            .filter_map(|item| match item {
                MenuItem::Action { name, .. } => Some(name.as_ref()),
                MenuItem::Submenu(submenu) => Some(submenu.name.as_ref()),
                MenuItem::SystemMenu(system) => Some(system.name.as_ref()),
                MenuItem::Separator => None,
            })
            .collect()
    }

    #[test]
    fn the_menu_bar_has_the_menus_every_mac_app_has() {
        let names: Vec<String> = menus().iter().map(|menu| menu.name.to_string()).collect();
        assert_eq!(names, TITLES);
    }

    #[test]
    fn the_app_menu_opens_with_about_and_ends_with_closing_the_windows() {
        let [app, ..] = menus();
        let labels = labels(&app);
        assert_eq!(labels.first(), Some(&"About Concierge"));
        assert_eq!(labels.get(1), Some(&"Check for Updates"));
        assert_eq!(labels.last(), Some(&"Close All Windows"));
        assert!(
            !labels.iter().any(|label| label.starts_with("Quit")),
            "only the menu-bar icon quits (ADR 0063): {labels:?}"
        );
    }

    #[test]
    fn no_menu_starts_or_ends_with_a_separator_or_doubles_one() {
        for menu in menus() {
            let separators: Vec<bool> = menu
                .items
                .iter()
                .map(|item| matches!(item, MenuItem::Separator))
                .collect();
            assert_eq!(separators.first(), Some(&false), "{}", menu.name);
            assert_eq!(separators.last(), Some(&false), "{}", menu.name);
            assert!(
                !separators.windows(2).any(|pair| pair == [true, true]),
                "{}",
                menu.name
            );
        }
    }
}
