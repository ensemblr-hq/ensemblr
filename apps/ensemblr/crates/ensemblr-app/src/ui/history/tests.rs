use ensemblr_client::{WorkState, WorkspaceSummary, WorkspacesEvent};
use ensemblr_core::{Lifecycle, WorkspaceId};
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};

use super::{HistoryView, rows};
use crate::model::workspaces::Store;
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::state::app::{AppState, Feed};

#[test]
fn archived_workspaces_are_listed_newest_first_and_live_ones_not() {
    let mut store = Store::default();
    for (n, lifecycle) in [
        (1, Lifecycle::Archived),
        (2, Lifecycle::Live),
        (3, Lifecycle::Archived),
    ] {
        store.workspaces.insert(
            workspace_id(n),
            WorkspaceSummary {
                lifecycle,
                ..workspace(n, 1, "fix-the-login-redirect")
            },
        );
    }
    let listed: Vec<WorkspaceId> = rows(&store, None).iter().map(|row| row.id).collect();
    assert_eq!(listed, [workspace_id(3), workspace_id(1)]);
    assert_eq!(rows(&Store::default(), None), Vec::new());
}

#[test]
fn a_project_s_archive_lists_its_workspaces_alone() {
    let mut store = Store::default();
    for (n, project) in [(1, 1), (2, 2), (3, 1)] {
        store.workspaces.insert(
            workspace_id(n),
            WorkspaceSummary {
                lifecycle: Lifecycle::Archived,
                ..workspace(n, project, "fix-the-login-redirect")
            },
        );
    }
    let of = |project| -> Vec<WorkspaceId> {
        rows(&store, Some(project_id(project)))
            .iter()
            .map(|row| row.id)
            .collect()
    };
    assert_eq!(of(1), [workspace_id(3), workspace_id(1)]);
    assert_eq!(of(2), [workspace_id(2)]);
    assert_eq!(of(3), Vec::<WorkspaceId>::new());
}

/// No row ticked.
const NONE: [WorkspaceId; 0] = [];

/// Workspace `n`, archived in the first Project.
fn archived(n: u128) -> WorkspaceSummary {
    WorkspaceSummary {
        lifecycle: Lifecycle::Archived,
        ..workspace(n, 1, "Old work")
    }
}

/// History over three archived Workspaces, drawn in a window.
fn history(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<HistoryView>,
    &mut VisualTestContext,
) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![archived(1), archived(2), archived(3)],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let view = cx.new(|cx| HistoryView::new(app.clone(), cx));
    let shown = view.clone();
    let (_, window) = cx.add_window_view(move |_, _| Host(shown));
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    (app, view, window)
}

/// Clicks the middle of what `selector` names, then draws again.
fn click(window: &mut VisualTestContext, selector: String) {
    let selector: &'static str = selector.leak();
    let at = window
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} draws"))
        .center();
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// The ticked rows' Workspaces, by number.
fn ticked(view: &Entity<HistoryView>, window: &mut VisualTestContext) -> Vec<WorkspaceId> {
    view.read_with(window, |view, _| view.selection.ids().collect())
}

/// `summary` as the daemon says it changed.
fn changed(app: &Entity<AppState>, summary: WorkspaceSummary, window: &mut VisualTestContext) {
    app.update(window, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)), cx);
    });
    window.run_until_parked();
}

#[gpui::test]
fn a_click_on_a_row_ticks_it_and_a_second_unticks_it(cx: &mut TestAppContext) {
    let (_, view, window) = history(cx);
    let id = workspace_id(2);
    click(window, format!("history-row-{id}"));
    assert_eq!(ticked(&view, window), [id]);
    click(window, format!("history-row-{id}"));
    assert_eq!(ticked(&view, window), NONE);
}

#[gpui::test]
fn a_click_on_a_rows_box_ticks_it_once(cx: &mut TestAppContext) {
    let (_, view, window) = history(cx);
    let id = workspace_id(1);
    click(window, format!("history-tick-{id}"));
    assert_eq!(ticked(&view, window), [id]);
}

#[gpui::test]
fn a_click_on_a_rows_actions_leaves_it_unticked(cx: &mut TestAppContext) {
    let (_, view, window) = history(cx);
    click(window, format!("history-actions-{}", workspace_id(3)));
    assert_eq!(ticked(&view, window), NONE);
}

#[gpui::test]
fn select_all_ticks_every_row_that_can_be_then_none(cx: &mut TestAppContext) {
    let (app, view, window) = history(cx);
    let deleting = WorkspaceSummary {
        state: WorkState::Deleting,
        ..archived(3)
    };
    changed(&app, deleting, window);
    click(window, "history-select-all".to_owned());
    assert_eq!(ticked(&view, window), [workspace_id(1), workspace_id(2)]);
    click(window, "history-select-all".to_owned());
    assert_eq!(ticked(&view, window), NONE);
}

#[gpui::test]
fn a_row_that_turns_busy_or_is_restored_drops_its_tick(cx: &mut TestAppContext) {
    let (app, view, window) = history(cx);
    click(window, "history-select-all".to_owned());
    let restoring = WorkspaceSummary {
        state: WorkState::Restoring,
        ..archived(1)
    };
    changed(&app, restoring, window);
    assert_eq!(ticked(&view, window), [workspace_id(2), workspace_id(3)]);
    let restored = WorkspaceSummary {
        lifecycle: Lifecycle::Live,
        ..archived(2)
    };
    changed(&app, restored, window);
    assert_eq!(ticked(&view, window), [workspace_id(3)]);
}

#[gpui::test]
fn narrowing_history_to_a_project_unticks_every_row(cx: &mut TestAppContext) {
    let (app, view, window) = history(cx);
    click(window, "history-select-all".to_owned());
    app.update(window, |app, cx| app.show_history(Some(project_id(1)), cx));
    window.run_until_parked();
    assert_eq!(ticked(&view, window), NONE);
}

/// History filling a window, as the Main window's centre holds it.
struct Host(Entity<HistoryView>);

impl gpui::Render for Host {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        use gpui::Styled as _;
        gpui::ParentElement::child(gpui::div().size_full(), self.0.clone())
    }
}
