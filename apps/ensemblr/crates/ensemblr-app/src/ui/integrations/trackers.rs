//! The Backlog command handlers and the Issues tab of New Workspace.

mod picker;

use ensemblr_core::integrations::TrackerKey;
use gpui::{App, Entity, Window};

use crate::command::integrations::IntegrationsCommand;
use crate::state::app::AppState;

/// Refreshes the Backlog, opens the Issues tab, or acts on the selected Tracker issue.
pub(crate) fn run(
    id: IntegrationsCommand,
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    use IntegrationsCommand as C;
    match id {
        C::RefreshIssues => {
            crate::state::trackers::refresh(app, Some(window.window_handle()), cx);
        }
        C::NewWorkspaceFromIssue => choose(app, None, window, cx),
        C::OpenIssue => {
            if let Some(issue) = app.read(cx).trackers.backlog.selected_issue() {
                crate::state::trackers::open(issue, cx);
            }
        }
        C::CreateWorkspaceFromIssue => {
            let key = app.read(cx).trackers.backlog.selected.clone();
            choose(app, key, window, cx);
        }
        C::DismissIssue => {
            if let Some(key) = app.read(cx).trackers.backlog.selected.clone() {
                crate::state::trackers::dismiss(app, key, Some(window.window_handle()), cx);
            }
        }
        other @ (C::ShowLinear
        | C::ConnectLinear
        | C::AddInfisicalAccount
        | C::ShowRepoSecrets
        | C::OpenLinkedIssue) => {
            tracing::warn!(?other, "command reached the wrong integrations handler");
        }
    }
}

/// Opens New Workspace on Issues. `selected` preselects a card or drag.
pub(crate) fn choose(
    app: &Entity<AppState>,
    selected: Option<TrackerKey>,
    window: &mut Window,
    cx: &mut App,
) {
    picker::show(app, selected, window, cx);
}
