use ensemblr_client::WorkspacesEvent;
use gpui::{AppContext as _, Entity, TestAppContext};

use super::Sidebar;
use crate::model::sidebar::Row;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;

fn sidebar(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<Sidebar>) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "One"), workspace(2, 1, "Two")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let layout = cx.new(|_| Layout::in_memory());
    let sidebar = cx.new(|cx| Sidebar::new(app.clone(), layout, cx));
    (app, sidebar)
}

#[gpui::test]
fn the_list_follows_the_store(cx: &mut TestAppContext) {
    let (app, sidebar) = sidebar(cx);
    sidebar.read_with(cx, |sidebar, _| {
        assert_eq!(sidebar.rows.len(), 3);
        assert_eq!(sidebar.list.item_count(), 3);
    });

    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(3, 1, "Three"))),
            cx,
        );
    });

    sidebar.read_with(cx, |sidebar, _| {
        assert_eq!(sidebar.list.item_count(), 4);
        assert_eq!(
            sidebar.rows.last(),
            Some(&Row::Workspace {
                id: workspace_id(3),
                pinned: false
            })
        );
    });
}

#[gpui::test]
fn a_new_last_line_keeps_the_rows(cx: &mut TestAppContext) {
    let (app, sidebar) = sidebar(cx);
    let before = sidebar.read_with(cx, |sidebar, _| sidebar.rows.clone());
    let mut changed = workspace(2, 1, "Two");
    changed.activity.last_line = Some("Reading the plan".to_owned());

    app.update(cx, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(changed)), cx);
    });

    sidebar.read_with(cx, |sidebar, _| {
        assert_eq!(sidebar.rows, before);
        assert_eq!(sidebar.list.item_count(), before.len());
    });
}

/// A window with gpui-component's root, so dialogs open in it.
fn dialog_window(cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    window
}

#[gpui::test]
fn rename_opens_with_the_name_ready_to_type_over(cx: &mut TestAppContext) {
    let window = dialog_window(cx);
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    let input = window
        .update(|window, cx| super::dialogs::rename(app, &workspace(1, 1, "One"), window, cx));
    window.run_until_parked();
    window.simulate_input("Two");
    window.run_until_parked();
    assert_eq!(
        window.update(|_, cx| input.read(cx).value().to_string()),
        "Two"
    );

    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(
        !window.update(gpui_component::WindowExt::has_active_dialog),
        "Escape in the field cancels"
    );
}

/// Board, History and the Workspace rows take the shared nav row's frame,
/// gap and fills, as Settings' nav does.
#[test]
fn sidebar_rows_draw_the_shared_nav_row() {
    let nav = include_str!("nav.rs");
    assert!(nav.contains("nav_row::frame("));
    assert!(nav.contains("nav_row::list()"));
    let rows = include_str!("rows.rs");
    for part in [
        "nav_row::GAP",
        "nav_row::INSET",
        "nav_row::hover_fill(",
        "nav_row::selected_fill(",
    ] {
        assert!(rows.contains(part), "rows.rs misses {part}");
    }
    let settings = include_str!("../settings/nav.rs");
    assert!(settings.contains("ensemblr_ui::settings_parts::nav"));
}
