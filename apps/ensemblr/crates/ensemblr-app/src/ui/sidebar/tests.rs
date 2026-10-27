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
