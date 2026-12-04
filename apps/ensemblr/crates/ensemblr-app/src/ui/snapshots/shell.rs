//! The shell scenes (phase 7, Builder A; plan §4.1 #1-5, 12 and 14): a
//! crowded window with the sidebar hidden, its Workspace's chat in the
//! centre (phase 8's `timeline-kinds` is the same window with it shown);
//! no Projects; connecting; no daemon; History, with rows ticked too; and
//! the Linux title band's menu, open.

use ensemblr_client::{SessionState, WorkspaceSummary, WorkspacesEvent};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::{Chromes, Scene, chat, fixtures};
use crate::model::View;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Every shell scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, chromes, build| Scene {
        name,
        sizes: &SIZES,
        chromes,
        build,
    };
    vec![
        scene(
            "workspace-sidebar-hidden",
            Chromes::Both,
            workspace_sidebar_hidden,
        ),
        scene("empty", Chromes::Both, empty),
        scene("welcome", Chromes::Both, welcome),
        scene("connecting", Chromes::Both, connecting),
        scene("no-daemon", Chromes::Both, no_daemon),
        scene("no-daemon-incompatible", Chromes::Both, incompatible),
        scene("no-daemon-refused", Chromes::Both, refused),
        scene("no-daemon-stopped", Chromes::Both, stopped),
        scene("history", Chromes::Both, history),
        scene("history-selected", Chromes::Both, history_selected),
        scene("history-locked", Chromes::Both, history_locked),
        scene("history-narrowed", Chromes::Both, history_narrowed),
        scene("history-empty", Chromes::Both, history_empty),
        scene("linux-main-menu", Chromes::Linux, linux_main_menu),
    ]
}

/// The Main window on `app` in `chrome`, laid out by default, after
/// `setup` has had its way with both.
fn main_window(
    app: AppState,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    setup: impl FnOnce(&Entity<AppState>, &Entity<Layout>, &mut App),
) -> Entity<MainWindow> {
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    setup(&app, &layout, cx);
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
}

/// No setup.
fn as_it_is(_: &Entity<AppState>, _: &Entity<Layout>, _: &mut App) {}

fn workspace_sidebar_hidden(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = chat::timeline::app(SessionState::Idle);
    let main = main_window(app, chrome, window, cx, |_, layout, cx| {
        layout.update(cx, |layout, cx| {
            layout.update(|saved| saved.open.sidebar = false, cx);
        });
    });
    chat::timeline::open_kinds(&main, window, cx);
    main.into()
}

fn empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::empty(), chrome, window, cx, as_it_is).into()
}

fn welcome(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::welcome(), chrome, window, cx, as_it_is).into()
}

fn connecting(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::connecting(), chrome, window, cx, as_it_is).into()
}

fn no_daemon(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::unreachable(), chrome, window, cx, as_it_is).into()
}

fn refused(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::refused(), chrome, window, cx, as_it_is).into()
}

fn stopped(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::stopped(), chrome, window, cx, as_it_is).into()
}

fn incompatible(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::incompatible(), chrome, window, cx, as_it_is).into()
}

fn history(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::crowded(), chrome, window, cx, |app, _, cx| {
        app.update(cx, |app, cx| app.show(View::History, cx));
    })
    .into()
}

/// History with three rows ticked, apart: the bar says how many, with
/// Delete N for them.
pub(super) fn history_selected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let main = main_window(fixtures::crowded(), chrome, window, cx, |app, _, cx| {
        app.update(cx, |app, cx| app.show(View::History, cx));
    });
    let history = main.read(cx).history().clone();
    history.update(cx, |history, cx| history.tick_rows(&[0, 2, 3], cx));
    main.into()
}

/// History with the second and fourth rows locked against bulk deletion and
/// the first and third ticked: the locks stay on their rows.
pub(super) fn history_locked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let main = main_window(fixtures::crowded(), chrome, window, cx, |app, _, cx| {
        app.update(cx, |app, cx| {
            for n in [55, 53] {
                if let Some(summary) = app.store().workspace(workspace_id(n)) {
                    let locked = WorkspaceSummary {
                        locked: true,
                        ..summary.clone()
                    };
                    app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(locked)), cx);
                }
            }
            app.show(View::History, cx);
        });
    });
    let history = main.read(cx).history().clone();
    history.update(cx, |history, cx| history.tick_rows(&[0, 2], cx));
    main.into()
}

/// History narrowed to the second Project, from its menu's Workspace
/// archive, with Every project to widen it.
fn history_narrowed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(fixtures::crowded(), chrome, window, cx, |app, _, cx| {
        app.update(cx, |app, cx| {
            app.show_history(Some(crate::model::workspaces::testing::project_id(2)), cx);
        });
    })
    .into()
}

/// History with nothing archived.
fn history_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(
        fixtures::nothing_archived(),
        chrome,
        window,
        cx,
        |app, _, cx| {
            app.update(cx, |app, cx| app.show(View::History, cx));
        },
    )
    .into()
}

fn linux_main_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let main = main_window(fixtures::crowded(), chrome, window, cx, as_it_is);
    main.update(cx, |main, cx| main.open_main_menu(window, cx));
    main.into()
}
