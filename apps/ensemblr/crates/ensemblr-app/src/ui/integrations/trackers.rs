//! The Backlog command handlers and the Issues tab of New Workspace.

mod picker;
mod repository;

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{LinearAccountId, TrackerKey};
use gpui::{AnyWindowHandle, App, ClickEvent, Entity, KeyboardButton, Window};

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
            repository::show(app, repository::Target::Backlog(issue), window, cx);
        }
        selected => {
            picker::show(app, selected, window, cx);
        }
    }
}

/// Asks in `window`, with the repository chooser, which of `projects` the
/// Linear issue `(account, identifier)` is for, then opens its Workspace in
/// the one chosen. Returns `false` and shows nothing when none of `projects`
/// is in `app`'s Store.
pub(crate) fn choose_linear_repository(
    app: &Entity<AppState>,
    (account, identifier): (LinearAccountId, String),
    projects: &[ProjectId],
    window: AnyWindowHandle,
    cx: &mut App,
) -> bool {
    let known = app
        .read(cx)
        .store()
        .projects()
        .any(|project| projects.contains(&project.id));
    if !known {
        return false;
    }
    let target = repository::Target::Linear {
        account,
        identifier,
        projects: projects.to_vec(),
    };
    window
        .update(cx, |_, window, cx| {
            repository::show(app, target, window, cx);
        })
        .is_ok()
}

/// An app connected to `fake` once it holds Project 1, and a window whose
/// root view takes dialogs, for the dialogs' tests. Returns the app, the
/// client's runtime, which the test keeps alive, and the window.
#[cfg(test)]
fn connected<'a>(
    fake: &crate::state::fake_daemon::FakeDaemon,
    cx: &'a mut gpui::TestAppContext,
) -> (
    Entity<AppState>,
    tokio::runtime::Runtime,
    &'a mut gpui::VisualTestContext,
) {
    use gpui::AppContext as _;

    use crate::model::workspaces::testing::project_id;
    use crate::state::fake_daemon::{FakeDaemon, wait_until};

    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let places = ensemblr_core::paths::Places {
        root: fake.socket().with_file_name("root"),
        config_dir: fake.socket().with_file_name("config"),
        data_dir: fake.socket().with_file_name("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    (app, runtime, window)
}

/// Opens the existing Workspace or a repository chooser retaining the exact `issue` from `app` in `window`.
pub(crate) fn choose_issue(
    app: &Entity<AppState>,
    issue: &ensemblr_core::integrations::TrackerIssue,
    window: &mut Window,
    cx: &mut App,
) {
    if app.update(cx, |app, cx| app.show_live_kaneo_issue(issue, cx)) {
        return;
    }
    repository::show(
        app,
        repository::Target::Selected(Box::new(issue.clone())),
        window,
        cx,
    );
}
