//! The Backlog command handlers and the Issues tab of New Workspace.

mod picker;
mod repository;

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::TrackerKey;
use gpui::{App, ClickEvent, Entity, KeyboardButton, Window};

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
        | C::FindIssues
        | C::ConnectLinear
        | C::AddInfisicalAccount
        | C::ShowRepoSecrets
        | C::OpenLinkedIssue) => {
            tracing::warn!(?other, "command reached the wrong integrations handler");
        }
    }
}

/// Returns whether a row click confirms the action: Enter or a double click.
pub(crate) fn confirms(event: &ClickEvent) -> bool {
    event.click_count() >= 2
        || matches!(event, ClickEvent::Keyboard(key) if key.button == KeyboardButton::Enter)
}

/// Finds the preferred repository in `app` for `selected`, or any Project
/// when opening the picker without a preselected issue.
fn default_repository(app: &AppState, selected: Option<&TrackerKey>) -> Option<ProjectId> {
    let backlog = &app.trackers.backlog;
    let issue = match selected {
        Some(key) => Some(backlog.issue(key)?),
        None => None,
    };
    let eligible: Vec<_> = app
        .store()
        .projects()
        .map(|project| project.id)
        .filter(|id| issue.is_none_or(|issue| issue.takers.contains(id)))
        .collect();
    let on_board = app.view() == crate::model::View::Board;
    let facet = on_board.then_some(backlog.board_project).flatten();
    let workspace = app
        .selected()
        .and_then(|id| app.store().workspace(id))
        .map(|workspace| workspace.project);
    crate::model::trackers::preferred_repository(&eligible, facet, workspace)
}

/// Opens New Workspace on Issues. `selected` preselects a card or drag;
/// one that several repositories take asks only which of them.
pub(crate) fn choose(
    app: &Entity<AppState>,
    selected: Option<TrackerKey>,
    window: &mut Window,
    cx: &mut App,
) {
    let several = selected
        .as_ref()
        .and_then(|key| app.read(cx).trackers.backlog.issue(key))
        .is_some_and(|issue| issue.takers.len() > 1);
    match selected {
        Some(issue) if several => {
            repository::show(app, issue, window, cx);
        }
        selected => {
            picker::show(app, selected, window, cx);
        }
    }
}
