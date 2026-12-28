//! History's confirmations: Delete for one archived Workspace, Delete N
//! Workspaces for several, and Restore for a copy that lives elsewhere.

use ensemblr_client::{WorkspaceSummary, WorkspacesEvent};
use ensemblr_core::{EnvironmentId, MoveId, MovedTo};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Entity, Window};

use super::super::fixtures::crowded;
use super::super::surface::Surface;
use super::guide;
use super::shell::{expect_dialog, main_window};
use crate::model::View;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::ui::main_window::MainWindow;

/// The archived Workspace of the fixtures the confirmations name.
const ARCHIVED: u128 = 52;

/// Returns History's guide scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide("guide-start-delete-one", delete_one, Some(expect_dialog)),
        guide(
            "guide-start-delete-many",
            delete_many,
            Some(|driver| {
                driver.click("history-delete-selected");
                driver.expect_dialog();
            }),
        ),
        guide(
            "guide-start-restore-copy",
            restore_copy,
            Some(expect_dialog),
        ),
    ]
}

/// Returns History over `state`, with its app and its Main window.
fn history(
    state: AppState,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<AppState>, Entity<MainWindow>) {
    let (app, main) = main_window(state, chrome, window, cx);
    app.update(cx, |app, cx| app.show(View::History, cx));
    (app, main)
}

/// Returns History with the confirmation for Delete on one archived row.
fn delete_one(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = history(crowded(), chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let summary = app
            .read(cx)
            .store()
            .workspace(workspace_id(ARCHIVED))
            .cloned();
        if let Some(summary) = summary {
            crate::ui::sidebar::dialogs::delete(app, &summary, window, cx);
        }
    });
    main.into()
}

/// Returns History with three rows ticked, its bar's Delete still to click.
fn delete_many(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (_, main) = history(crowded(), chrome, window, cx);
    let view = main.read(cx).history().clone();
    view.update(cx, |view, cx| view.tick_rows(&[0, 2, 3], cx));
    main.into()
}

/// Returns `state`'s archived Workspace as one that moved to another
/// computer.
fn moved(state: &AppState) -> Option<WorkspaceSummary> {
    let mut summary = state.store().workspace(workspace_id(ARCHIVED))?.clone();
    summary.moved_to = Some(MovedTo {
        environment: EnvironmentId::from_uuid(uuid::Uuid::from_u128(2)),
        machine: "Studio server".to_owned(),
        mv: MoveId::from_uuid(uuid::Uuid::from_u128(77)),
    });
    Some(summary)
}

/// Returns History asking whether to restore a copy whose Workspace lives on
/// another computer now.
fn restore_copy(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut state = crowded();
    let summary = moved(&state);
    if let Some(summary) = summary.clone() {
        state.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)));
    }
    let (app, main) = history(state, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        if let Some(summary) = summary {
            crate::ui::move_to::banner::restore_ask(&app, &summary, window, cx);
        }
    });
    main.into()
}
