//! What the menu bar's items do on macOS (ADR 0063). `crate::menus` lays
//! the menus out; the items the in-app shortcuts reach too, such as New
//! Chat, act through `act_on_shortcuts`.
//!
//! AppKit hands a picked item to GPUI, which dispatches its action through
//! the window the user is in, the Main window as a rule, and holds that
//! window until the dispatch is over. Reaching the window before then fails
//! as if it had closed: About Concierge opened a second Main window that
//! way. So every item here acts once the dispatch is over (`docs/gpui.md`,
//! "Menus").

use gpui::{Action, App, Context, Window};

use super::{
    Concierge, check_for_updates, close_quick_panel, in_main_window, on_command, resident,
    show_main_window, show_settings,
};
use crate::command::{Received, Source, UiCommand};
use crate::menus::{
    self, About, CheckForUpdates, CloseWindow, HideApp, HideOthers, Minimize, NewAutomation,
    NewCoworkTask, NewProject, OpenQuickPanel, OpenSetupGuide, OpenSource, ShowAll,
    ShowDiagnostics, ShowShortcuts, Zoom,
};
use crate::model::about;
use crate::model::fix::setup_guide;
use crate::model::selection::SettingsSection;
use crate::state::app::AppState;
use crate::state::shortcuts;
use crate::ui::main_window::MainWindow;

/// Puts the menus in the menu bar and acts on their items. The menus show
/// the keys the in-app shortcuts have, so call it once they are bound; the
/// menus are set again whenever the user changes one.
pub(super) fn start(cx: &mut App) {
    menus::set(cx);
    if let Some(shortcuts) = shortcuts::shortcuts(cx) {
        cx.observe(&shortcuts, |_, cx| menus::set(cx)).detach();
    }
    on_pick::<About>(cx, |cx| show_settings(Some(SettingsSection::About), cx));
    on_pick::<CheckForUpdates>(cx, check_for_updates);
    on_pick::<HideApp>(cx, |cx| cx.hide());
    on_pick::<HideOthers>(cx, |cx| cx.hide_other_apps());
    on_pick::<ShowAll>(cx, |cx| cx.unhide_other_apps());
    on_pick::<NewCoworkTask>(cx, |cx| in_app(cx, AppState::new_cowork_task));
    on_pick::<NewProject>(cx, |cx| {
        on_main_window(cx, MainWindow::new_project);
    });
    on_pick::<NewAutomation>(cx, |cx| {
        // The sidebar's New Automation is off while the daemon isn't there.
        in_app(cx, |app, cx| {
            if app.client().is_some() {
                app.start_new_automation(cx);
            }
        });
    });
    on_pick::<CloseWindow>(cx, close_window);
    on_pick::<Minimize>(cx, |cx| {
        in_main_window(cx, |_, window, _| window.minimize_window());
    });
    on_pick::<Zoom>(cx, |cx| {
        in_main_window(cx, |_, window, _| window.zoom_window());
    });
    on_pick::<OpenQuickPanel>(cx, |cx| {
        on_command(
            Received::now(UiCommand::OpenQuickPanel, Source::MenuBar),
            cx,
        );
    });
    on_pick::<ShowShortcuts>(cx, |cx| show_settings(Some(SettingsSection::Hotkeys), cx));
    on_pick::<ShowDiagnostics>(cx, |cx| {
        show_settings(Some(SettingsSection::Diagnostics), cx);
    });
    on_pick::<OpenSetupGuide>(cx, |cx| {
        cx.open_url(setup_guide(concierge_core::Harness::ClaudeCode));
    });
    on_pick::<OpenSource>(cx, |cx| cx.open_url(about::SOURCE));
}

/// Runs `act` when the user picks the item whose action is `A`, once
/// GPUI's dispatch is over.
fn on_pick<A: Action>(cx: &mut App, act: fn(&mut App)) {
    cx.on_action(move |_: &A, cx| cx.defer(act));
}

/// Brings the Main window forward, opening it if it isn't open, and runs
/// `act` on the app's state.
fn in_app(cx: &mut App, act: impl FnOnce(&mut AppState, &mut Context<'_, AppState>)) {
    show_main_window(cx);
    let app = cx.global::<Concierge>().app.clone();
    app.update(cx, act);
}

/// Brings the Main window forward, opening it if it isn't open, and runs
/// `act` on it.
fn on_main_window(
    cx: &mut App,
    act: impl FnOnce(&mut MainWindow, &mut Window, &mut Context<'_, MainWindow>),
) {
    show_main_window(cx);
    let concierge = cx.global::<Concierge>();
    let (Some(window), Some(view)) = (concierge.main_window, concierge.main_view.clone()) else {
        return;
    };
    // Either is gone only when the window couldn't open.
    let _gone = window.update(cx, |_, window, cx| {
        view.update(cx, |main, cx| act(main, window, cx))
    });
}

/// Closes the window the user is in, as its close button would: the Main
/// window asks first while the editor holds unsaved edits. Computer use's
/// prompts and overlay stay: they belong to a Task at work.
fn close_window(cx: &mut App) {
    let Some(active) = cx.active_window() else {
        return;
    };
    let concierge = cx.global::<Concierge>();
    if concierge.main_window == Some(active) {
        resident::close_main_window(cx);
    } else if concierge.quick_panel == Some(active) {
        close_quick_panel(cx);
    } else if concierge
        .share_picker
        .as_ref()
        .is_some_and(|(picker, _)| *picker == active)
    {
        resident::close_share_picker(cx);
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Action as _, AppContext as _, Entity, Keystroke, OwnedMenuItem, TestAppContext};
    use tokio::runtime::Runtime;

    use super::super::{Concierge, act_on_shortcuts, show_main_window};
    use crate::menus::{self, About, CheckForUpdates, CloseWindow};
    use crate::model::selection::{Selection, SettingsSection};
    use crate::model::shortcuts::{Command, Keys, Shortcuts};
    use crate::runtime::{self, Io};
    use crate::shortcuts::ShortcutsFile;
    use crate::state::app::AppState;
    use crate::state::shortcuts;
    use crate::ui::main_window::{self, NewChat};
    use crate::ui::theme;

    /// The app as it starts on macOS, with no window open and the shortcuts
    /// `file` holds: the menu bar's keys, the in-app shortcuts and the
    /// menus, each with what it does.
    fn started(
        file: Option<ShortcutsFile>,
        cx: &mut TestAppContext,
    ) -> (Entity<AppState>, Runtime) {
        cx.update(theme::init);
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        cx.update(|cx| {
            menus::bind_keys(cx);
            shortcuts::start(file, main_window::key_binding, cx);
            act_on_shortcuts(cx);
            cx.set_global(Concierge {
                app: app.clone(),
                main_window: None,
                main_view: None,
                quick_panel: None,
                share_picker: None,
            });
            super::start(cx);
        });
        (app, runtime)
    }

    /// The name of the action `keys` runs, if any.
    fn action_on(keys: &'static str, cx: &mut TestAppContext) -> Option<&'static str> {
        let os = cx.update(|cx| cx.platform_info().os);
        let keystroke = Keystroke::parse_with_os(keys, os).unwrap();
        cx.update(|cx| {
            let keymap = cx.key_bindings();
            let keymap = keymap.borrow();
            let (bindings, _) = keymap.bindings_for_input(&[keystroke], &[]);
            bindings.first().map(|binding| binding.action().name())
        })
    }

    #[gpui::test]
    fn every_item_in_the_menu_bar_does_something(cx: &mut TestAppContext) {
        let (_app, _runtime) = started(None, cx);
        cx.update(|cx| {
            let menus = cx.get_menus().unwrap();
            assert!(!menus.is_empty());
            for menu in menus {
                for item in menu.items {
                    // AppKit and the text fields act on the Edit menu's
                    // editing items.
                    if let OwnedMenuItem::Action {
                        name,
                        action,
                        os_action: None,
                        ..
                    } = item
                    {
                        assert!(
                            cx.is_action_available(action.as_ref()),
                            "{} › {name} does nothing, so AppKit greys it out",
                            menu.name
                        );
                    }
                }
            }
        });
    }

    #[gpui::test]
    fn a_shortcut_the_user_put_on_a_menu_key_keeps_it(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("shortcuts.json");
        let moved = Shortcuts::default().rebind(Command::NewChat, Keys::parse("cmd-m").unwrap());
        ShortcutsFile::at(path.clone()).save(1, &moved).unwrap();

        let (_app, _runtime) = started(Some(ShortcutsFile::at(path)), cx);

        assert_eq!(action_on("cmd-m", cx), Some(NewChat.name()));
        assert_eq!(action_on("cmd-w", cx), Some(CloseWindow.name()));
    }

    #[gpui::test]
    fn about_shows_settings_in_the_main_window_already_open(cx: &mut TestAppContext) {
        let (app, _runtime) = started(None, cx);
        cx.update(show_main_window);
        cx.run_until_parked();
        let main = cx
            .update(|cx| cx.global::<Concierge>().main_window)
            .unwrap();
        cx.update_window(main, |_, window, cx| {
            let _drawn = window.draw(cx);
        })
        .unwrap();

        // The menu dispatches through the window the user is in.
        cx.dispatch_action(main, About);
        cx.run_until_parked();

        assert_eq!(cx.windows(), [main]);
        app.read_with(cx, |app, _| {
            assert_eq!(
                app.selection(),
                Some(Selection::Settings(SettingsSection::About))
            );
        });
    }

    #[gpui::test]
    fn check_for_updates_with_no_daemon_shows_general_where_the_updates_row_says_why(
        cx: &mut TestAppContext,
    ) {
        let (app, _runtime) = started(None, cx);
        cx.update(show_main_window);
        cx.run_until_parked();
        let main = cx
            .update(|cx| cx.global::<Concierge>().main_window)
            .unwrap();
        cx.update_window(main, |_, window, cx| {
            let _drawn = window.draw(cx);
        })
        .unwrap();

        cx.dispatch_action(main, CheckForUpdates);
        cx.run_until_parked();

        assert_eq!(cx.windows(), [main]);
        app.read_with(cx, |app, _| {
            assert_eq!(
                app.selection(),
                Some(Selection::Settings(SettingsSection::General))
            );
        });
    }
}
