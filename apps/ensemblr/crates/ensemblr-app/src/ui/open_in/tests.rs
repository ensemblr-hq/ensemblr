//! Tests of Open in: where its menu opens, its keys and what it says.

use std::sync::{Arc, Mutex};

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::settings::OpenTargets;
use ensemblr_core::RepoPath;
use ensemblr_core::paths::Places;
use ensemblr_ui::menu::Menu;
use gpui::base::Root;
use gpui::{
    AppContext as _, Context, Entity, Modifiers, TestAppContext, VisualTestContext, Window, point,
    px,
};
use serde_json::json;

use super::path_submenu;
use crate::model::View;
use crate::model::open_in::testing::targets;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::Io;
use crate::state::app::{AppState, Ask, Feed};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until, wait_until_window};
use crate::state::layout::Layout;
use crate::state::open_in::OpenIn;
use crate::state::open_in::remote_tests::{app_with_remote_workspace, target};
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

#[gpui::test]
fn a_file_row_of_a_remote_workspace_no_editor_can_open_has_no_open_in(cx: &mut TestAppContext) {
    let app = app_with_remote_workspace(cx, None);
    cx.update(ensemblr_ui::theme::init);
    cx.update(|cx| Prefs::offline(&app, cx));
    cx.update(|cx| {
        let open_in = Prefs::get(cx).map(|prefs| prefs.open_in.clone());
        let open_in = open_in.expect("Prefs::offline set the global");
        open_in.update(cx, |open_in, cx| {
            let targets = vec![target("kate.desktop", false)];
            open_in.receive(
                OpenTargets {
                    targets,
                    primary: None,
                },
                cx,
            );
        });
    });
    let window = cx.add_empty_window();
    let path = RepoPath::parse("src/main.rs").expect("a repo path");

    window.update(|window, cx| {
        let remote = path_submenu(Menu::new(), workspace_id(9), &path, window, cx);
        let here = path_submenu(Menu::new(), workspace_id(1), &path, window, cx);
        assert!(remote.is_empty(), "Kate can't open a folder over SSH");
        assert!(!here.is_empty(), "a Workspace here keeps Open in");
    });
}

/// A Main window in `cx` over two Workspaces, the first selected, with
/// Open in's targets found. Returns the app, the window's layout, its
/// Open in and the window's context.
fn window_with_targets(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<Layout>,
    Entity<OpenIn>,
    &mut VisualTestContext,
) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![project(1, "p")],
            workspaces: [1, 2].map(|n| workspace(n, 1, "w")).to_vec(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
        app.select(workspace_id(1), cx);
    });
    cx.update(|cx| Prefs::offline(&app, cx));
    let open_in = cx
        .update(|cx| Prefs::get(cx).map(|prefs| prefs.open_in.clone()))
        .expect("Prefs::offline set the global");
    open_in.update(cx, |open_in, cx| {
        let targets = targets(std::path::Path::new("/icons"));
        open_in.receive(
            OpenTargets {
                targets,
                primary: None,
            },
            cx,
        );
    });
    let layout = cx.new(|_| Layout::in_memory());
    let (_, cx) = cx.add_window_view(|window, cx| main_window(&app, &layout, window, cx));
    cx.run_until_parked();
    (app, layout, open_in, cx)
}

/// The test's window: a Main window over `app` with `layout`, in the root
/// view gpui-component's menus and dialogs need.
fn main_window(
    app: &Entity<AppState>,
    layout: &Entity<Layout>,
    window: &mut Window,
    cx: &mut Context<'_, Root>,
) -> Root {
    let chrome = ensemblr_ui::title_bar::Chrome::of(window);
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout.clone(), chrome, window, cx));
    Root::new(main, window, cx)
}

#[gpui::test]
fn the_title_bands_menu_hangs_from_its_button(cx: &mut TestAppContext) {
    let (_, _, _, cx) = window_with_targets(cx);
    let chevron = ensemblr_ui::probe::bounds("open-in-more").expect("the chevron draws");
    let button = cx.debug_bounds("open-in-split").expect("the button draws");

    cx.simulate_click(chevron.center(), Modifiers::default());
    cx.run_until_parked();

    let menu = cx.debug_bounds("open-in-menu").expect("the menu draws");
    assert!(
        (menu.right() - button.right()).abs() <= px(2.),
        "the menu {menu:?} doesn't end where the button {button:?} does"
    );
    assert!(menu.top() >= button.bottom(), "{menu:?} covers {button:?}");
}

#[gpui::test]
fn a_menu_the_title_band_did_not_open_is_at_the_pointer(cx: &mut TestAppContext) {
    let (app, _, open_in, cx) = window_with_targets(cx);
    let pointer = point(px(300.), px(400.));
    cx.simulate_mouse_move(pointer, None, Modifiers::default());

    cx.update(|window, cx| super::show_menu(&app, &open_in, workspace_id(1), window, cx));
    cx.run_until_parked();

    let menu = cx.debug_bounds("open-in-menu").expect("the menu draws");
    assert_eq!(menu.left(), pointer.x);
    assert!((menu.top() - pointer.y).abs() <= px(4.), "{menu:?}");
}

#[gpui::test]
fn the_menu_of_a_workspace_not_selected_draws_and_escape_closes_it(cx: &mut TestAppContext) {
    let (app, _, open_in, cx) = window_with_targets(cx);

    cx.update(|window, cx| super::show_menu(&app, &open_in, workspace_id(2), window, cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("open-in-menu").is_some(),
        "the menu isn't drawn"
    );

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("open-in-menu").is_none(),
        "Escape left the menu"
    );
    cx.update(|_, cx| {
        assert!(open_in.read(cx).menu().is_none());
        assert_eq!(app.read(cx).selected(), Some(workspace_id(1)));
    });

    cx.update(|window, cx| super::show_menu(&app, &open_in, workspace_id(2), window, cx));
    cx.run_until_parked();
    cx.simulate_click(point(px(5.), px(500.)), Modifiers::default());
    cx.run_until_parked();
    cx.update(|_, cx| assert!(open_in.read(cx).menu().is_none()));
}

#[gpui::test]
fn escape_gives_the_keyboard_back_after_a_menu_the_title_band_did_not_open(
    cx: &mut TestAppContext,
) {
    let (app, _, open_in, cx) = window_with_targets(cx);
    let resting = cx.update(|window, cx| window.focused(cx));
    cx.update(Window::focus_next);
    cx.run_until_parked();
    let held = cx.update(|window, cx| window.focused(cx));
    assert!(
        held.is_some() && held != resting,
        "no control took the keyboard"
    );
    cx.update(|window, cx| super::show_menu(&app, &open_in, workspace_id(2), window, cx));
    cx.run_until_parked();
    cx.update(|window, cx| assert_ne!(window.focused(cx), held));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|window, cx| assert_eq!(window.focused(cx), held));
}

#[gpui::test]
fn a_board_cards_menu_opens_open_in_for_that_card(cx: &mut TestAppContext) {
    let (app, _, open_in, cx) = window_with_targets(cx);
    app.update(cx, |app, cx| {
        app.show(View::Board, cx);
        app.set_cursor(Some(workspace_id(2)), cx);
    });
    cx.run_until_parked();

    app.update(cx, |_, cx| cx.emit(Ask::CardMenu));
    cx.run_until_parked();
    cx.simulate_keystrokes("down down down enter");
    cx.run_until_parked();

    assert!(cx.debug_bounds("open-in-menu").is_some());
    cx.update(|_, cx| {
        let menu = open_in.read(cx).menu().expect("Open in's menu is open");
        assert_eq!(menu.workspace, workspace_id(2));
        assert_eq!(app.read(cx).view(), View::Board);
        assert_eq!(app.read(cx).selected(), Some(workspace_id(1)));
    });
}

/// On the Board the palette's commands act on the Board's cursor, in
/// History on the selected Workspace.
#[gpui::test]
fn the_palette_opens_the_menu_on_the_board_and_in_history(cx: &mut TestAppContext) {
    let (app, layout, open_in, cx) = window_with_targets(cx);
    for (view, target) in [(View::Board, 2), (View::History, 1)] {
        app.update(cx, |app, cx| {
            app.show(view, cx);
            app.set_cursor(Some(workspace_id(target)), cx);
        });
        cx.run_until_parked();

        cx.update(|window, cx| crate::ui::palette::open(&app, &layout, window, cx));
        cx.run_until_parked();
        cx.simulate_input("open in");
        cx.run_until_parked();
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();

        assert!(cx.debug_bounds("open-in-menu").is_some(), "{view:?}");
        cx.update(|_, cx| {
            let menu = open_in.read(cx).menu().expect("Open in's menu is open");
            assert_eq!(menu.workspace, workspace_id(target));
            assert_eq!(app.read(cx).view(), view);
        });
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
}

#[gpui::test]
fn arrows_enter_and_a_number_pick_in_a_menu_the_title_band_did_not_open(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let launched = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&launched);
    let workspaces = json!([workspace(1, 1, "One"), workspace(2, 1, "Two")]);
    let projects = json!([project(1, "p")]);
    let fake = FakeDaemon::start(move |request| {
        if let Some(target) = request["target"].as_str() {
            let asked = (request["workspace"].clone(), target.to_owned());
            seen.lock().expect("no test thread panicked").push(asked);
        }
        match request["type"].as_str() {
            Some("subscribe_workspaces") => json!({"ok": {
                "type": "workspaces_subscribed",
                "projects": projects,
                "workspaces": workspaces,
                "sessions": [],
                "harnesses": [],
            }}),
            _ => done(),
        }
    });
    let runtime = crate::runtime::start().expect("a runtime starts");
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-open-in-keys");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    cx.update(super::bind_keys);
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    cx.update(|cx| Prefs::start(&app, &io, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().live().count() == 2)
    });
    let open_in = cx
        .update(|cx| Prefs::get(cx).map(|prefs| prefs.open_in.clone()))
        .expect("Prefs::start set the global");
    open_in.update(cx, |open_in, cx| {
        let targets = targets(std::path::Path::new("/icons"));
        open_in.receive(
            OpenTargets {
                targets,
                primary: None,
            },
            cx,
        );
    });
    let layout = cx.new(|_| Layout::in_memory());
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    let (_, cx) = cx.add_window_view(|window, cx| main_window(&app, &layout, window, cx));
    cx.run_until_parked();

    for (keys, count) in [("down down down up enter", 1), ("3", 2)] {
        cx.update(|window, cx| {
            super::show_menu(&app, &open_in, workspace_id(2), window, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes(keys);
        wait_until_window(cx, |_| {
            launched.lock().expect("no test thread panicked").len() == count
        });
        cx.update(|_, cx| assert!(open_in.read(cx).menu().is_none(), "{keys}"));
    }

    let second = serde_json::to_value(workspace_id(2)).expect("an id is JSON");
    assert_eq!(
        *launched.lock().expect("no test thread panicked"),
        [
            (second.clone(), "dev.zed.Zed.desktop".to_owned()),
            (second, "org.kde.kate.desktop".to_owned()),
        ]
    );
    cx.update(|_, cx| assert_eq!(app.read(cx).selected(), Some(workspace_id(1))));
}

#[test]
fn a_workspace_without_ssh_details_is_not_told_no_apps_were_found() {
    use super::{empty_line, words};
    use crate::model::open_remote::{Mode, Remote};

    let line = |remote, mode| empty_line(&remote, &mode).get();
    assert_eq!(line(Remote::NoSsh, Mode::Hidden), words::NO_SSH.get());
    assert_eq!(line(Remote::Own, Mode::Local), words::NONE_FOUND.get());
}
