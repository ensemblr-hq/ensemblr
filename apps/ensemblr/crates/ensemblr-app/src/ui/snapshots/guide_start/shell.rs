//! The daemon of another version, the sidebar's search and the Base branch
//! picker.

use ensemblr_client::{BranchInfo, ClientError, WorkspaceSummary, WorkspacesEvent};
use ensemblr_core::BaseBranch;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::super::fixtures::{SELECTED, crowded};
use super::super::surface::{Driver, Surface};
use super::super::worktrees::failed_window;
use super::guide;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Returns the shell's guide scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide("guide-start-daemon-mismatch", mismatch, None),
        guide(
            "guide-start-sidebar-search",
            |chrome, window, cx| main_window(crowded(), chrome, window, cx).1.into(),
            Some(|driver| {
                driver.click("search-workspaces");
                driver.keys("w e b");
            }),
        ),
        guide("guide-start-base-picker", base_picker, Some(expect_dialog)),
    ]
}

/// Checks that `driver`'s window has a dialog open.
pub(super) fn expect_dialog(driver: &mut Driver<'_>) {
    driver.expect_dialog();
}

/// Returns the app's state and its Main window over `state`, in `chrome`.
pub(super) fn main_window(
    state: AppState,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<AppState>, Entity<MainWindow>) {
    let app = cx.new(|_| state);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (app, main)
}

/// Returns the Main window facing a running daemon older than the app that
/// isn't this computer's own to restart: the message and its command box.
fn mismatch(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let error = ClientError::Incompatible {
        daemon: 1,
        reason: "protocol_mismatch".to_owned(),
    };
    failed_window(error, chrome, window, cx)
}

/// Returns the selected Workspace of `state`, set to merge into `main`.
fn on_main(state: &AppState) -> Option<WorkspaceSummary> {
    let mut summary = state.store().workspace(workspace_id(SELECTED))?.clone();
    summary.base = BaseBranch::try_from("main".to_owned()).ok();
    Some(summary)
}

/// Returns a made-up branch `name`, kept locally when `local`.
fn branch(name: &str, local: bool) -> BranchInfo {
    BranchInfo {
        name: name.to_owned(),
        local,
        remote: true,
        default: name == "main",
        checked_out: false,
        updated: 0,
    }
}

/// Returns the Main window with the Base branch picker of its selected
/// Workspace open over demo branches, one of them only on the remote.
fn base_picker(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut state = crowded();
    if let Some(summary) = on_main(&state) {
        state.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)));
    }
    let (app, main) = main_window(state, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let picker = crate::ui::base_picker::open(&app, workspace_id(SELECTED), window, cx);
        picker.update(cx, |picker, cx| {
            let branches = vec![
                branch("main", true),
                branch("develop", true),
                branch("feature/search-filters", true),
                branch("fix/sidebar-scroll", true),
                branch("release/2.4", false),
            ];
            picker.receive_branches(branches, cx);
        });
    });
    main.into()
}
