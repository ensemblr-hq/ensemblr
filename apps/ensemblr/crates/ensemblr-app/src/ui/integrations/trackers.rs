//! The Backlog command handlers and the Issues tab of New Workspace.

mod picker;
mod repository;

use ensemblr_client::integrations::ForgeIssueRow;
use ensemblr_client::{ClientError, across};
use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use gpui::{AnyWindowHandle, App, ClickEvent, Entity, KeyboardButton, SharedString, Window};

use crate::command::integrations::IntegrationsCommand;
use crate::model::project;
use crate::state::app::AppState;
use crate::strings::failures;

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
                cx.open_url(&issue.url);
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
        other @ (C::ShowLinear | C::FindIssues | C::ShowRepoSecrets | C::OpenLinkedIssue) => {
            tracing::warn!(?other, "command reached the wrong integrations handler");
        }
    }
}

/// Returns whether a row click confirms the action: Enter or a double click.
pub(crate) fn confirms(event: &ClickEvent) -> bool {
    event.click_count() >= 2
        || matches!(event, ClickEvent::Keyboard(key) if key.button == KeyboardButton::Enter)
}

/// Each repository of `app` once, with its name: as its first clone among
/// `takes`, or its first clone when any will do. A repository with no clone
/// in `takes` is left out.
fn repositories(app: &AppState, takes: Option<&[ProjectId]>) -> Vec<(ProjectId, SharedString)> {
    project::merge(app.project_stores())
        .into_iter()
        .filter_map(|held| {
            let id = held
                .clones
                .iter()
                .map(|clone| clone.id)
                .find(|id| takes.is_none_or(|takes| takes.contains(id)))?;
            Some((id, held.name.to_string().into()))
        })
        .collect()
}

/// Finds the preferred repository in `app` for `selected`, or any Project
/// when opening the picker without a preselected issue. The Board's facet
/// and the selected Workspace count for their repository, whichever clone
/// they name.
///
/// Returns `None` when the selected issue is gone or nothing takes it.
fn default_repository(app: &AppState, selected: Option<&TrackerKey>) -> Option<ProjectId> {
    let backlog = &app.trackers.backlog;
    let issue = match selected {
        Some(key) => Some(backlog.issue(key)?),
        None => None,
    };
    let takers = issue.map(|issue| issue.takers.as_slice());
    let eligible: Vec<_> = repositories(app, takers)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let merged = project::merge(app.project_stores());
    let here = |project| {
        let held = merged.iter().find(|held| held.holds(project))?;
        eligible.iter().copied().find(|id| held.holds(*id))
    };
    let on_board = app.view() == crate::model::View::Board;
    let facet = on_board.then_some(backlog.board_project).flatten();
    let workspace = app
        .selected()
        .and_then(|id| app.store().workspace(id))
        .map(|workspace| workspace.project);
    crate::model::trackers::preferred_repository(
        &eligible,
        facet.and_then(here),
        workspace.and_then(here),
    )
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
        .is_some_and(|issue| repositories(app.read(cx), Some(&issue.takers)).len() > 1);
    match selected {
        Some(issue) if several => {
            repository::show(app, repository::Target::Backlog(issue), window, cx);
        }
        selected => {
            picker::show(app, selected, window, cx);
        }
    }
}

/// The Issues view's New Workspace picker in `window`, the clone to
/// `machine` failed with `why`, for the scenes.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn choose_failed(
    app: &Entity<AppState>,
    machine: ensemblr_core::EnvironmentId,
    why: String,
    window: &mut Window,
    cx: &mut App,
) {
    picker::show(app, None, window, cx).update(cx, |picker, cx| {
        picker.show_failed(machine, why, cx);
    });
}

/// The Issues view's New Workspace picker in `window`, waiting for the clone
/// to `machine`, for the scenes.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn choose_cloning(
    app: &Entity<AppState>,
    machine: ensemblr_core::EnvironmentId,
    window: &mut Window,
    cx: &mut App,
) {
    picker::show(app, None, window, cx).update(cx, |picker, cx| {
        picker.show_cloning(machine, window, cx);
    });
}

/// Asks in `window`, with the repository chooser, which of `projects` the
/// Linear `issue` is for, then opens its Workspace in
/// the one chosen. Returns `false` and shows nothing when none of `projects`
/// is in `app`'s Store.
pub(crate) fn choose_linear_repository(
    app: &Entity<AppState>,
    issue: &TrackerIssue,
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
        issue: Box::new(issue.clone()),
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
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let app = cx.new(|cx| {
        AppState::connect(
            &io,
            crate::state::app::tests::places_in(
                fake.socket().parent().expect("the socket has a folder"),
                fake.socket(),
            ),
            cx,
        )
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    (app, runtime, window)
}

/// Opens the existing Workspace for `issue` or the one whose batch holds it.
/// Without one, it waits until every connected Environment of `app` has said
/// which of its Projects take it, and opens a chooser of their repositories in
/// `window`. When none takes it, or none could say, it says so instead.
pub(crate) fn choose_issue(
    app: &Entity<AppState>,
    issue: &TrackerIssue,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = window.window_handle();
    if app.update(cx, |app, cx| {
        app.show_live_kaneo_issue(issue, cx) || app.show_issue_holder(issue, None, handle, cx)
    }) {
        return;
    }
    offer_takers(app, (issue, None), window, cx);
}

/// [`choose_issue`] for a GitHub or GitLab row of the Issues view, whose own
/// id finds its Workspace after a rename.
pub(crate) fn choose_forge_issue(
    app: &Entity<AppState>,
    row: &ForgeIssueRow,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = window.window_handle();
    if app.update(cx, |app, cx| {
        app.show_live_forge_issue(row, cx)
            || app.show_issue_holder(&row.issue, row.id.as_deref(), handle, cx)
    }) {
        return;
    }
    offer_takers(app, (&row.issue, row.id.clone()), window, cx);
}

/// Asks who takes `issue`, a forge's with its `id` when known, and then, in
/// `window`, offers their repositories or says why not.
fn offer_takers(
    app: &Entity<AppState>,
    (issue, id): (&TrackerIssue, Option<String>),
    window: &mut Window,
    cx: &mut App,
) {
    let asked = takers(app.read(cx), issue);
    let (app, issue, window) = (app.clone(), issue.clone(), window.window_handle());
    cx.spawn(async move |cx| {
        let takers = asked.await;
        let _closed = window.update(cx, |_, window, cx| match takers {
            Ok(takers) => offer(&app, (issue, id), takers, window, cx),
            Err(error) => {
                crate::state::toast::error(window.window_handle(), failures::of(&error), cx);
            }
        });
    })
    .detach();
}

/// Asks every connected Environment of `app` at once in which of its Projects a
/// Workspace can be made from `issue`. Answers those of the ones that said, each
/// within `Limits::issue_takers`; none when the issue names no container a
/// repository could be linked to. One that took longer counts as disconnected.
/// A GitHub or GitLab issue keeps the takers its own row names, which the
/// others add to.
///
/// # Errors
///
/// The first Environment's failure, when none could say.
fn takers(
    app: &AppState,
    issue: &TrackerIssue,
) -> impl Future<Output = Result<Vec<ProjectId>, ClientError>> + use<> {
    let limit = app.limits.issue_takers;
    let asked: Vec<_> = app
        .io()
        .filter(|_| issue.container.is_some())
        .into_iter()
        .flat_map(|io| {
            app.ready_clients().into_iter().map(move |(_, client)| {
                let issue = issue.clone();
                io.run(async move {
                    tokio::time::timeout(limit, across::issue_takers(&client, &issue))
                        .await
                        .unwrap_or(Err(ClientError::Disconnected))
                })
            })
        })
        .collect();
    let listed = match issue.key {
        TrackerKey::Github { .. } | TrackerKey::Gitlab { .. } => issue.takers.clone(),
        TrackerKey::Linear { .. } | TrackerKey::Kaneo { .. } => Vec::new(),
    };
    let mut said = issue.container.is_none() || !listed.is_empty();
    async move {
        let mut takers = listed;
        let mut failed = None;
        for asked in asked {
            match asked.await.unwrap_or(Err(ClientError::Disconnected)) {
                Ok(projects) => {
                    said = true;
                    takers.extend(projects);
                }
                Err(error) => failed = failed.or(Some(error)),
            }
        }
        if said {
            Ok(takers)
        } else {
            Err(failed.unwrap_or(ClientError::Disconnected))
        }
    }
}

/// Shows in `window` the repositories of `app` with a clone among `takers`, for
/// `issue`, unless a dialog was opened meanwhile. With none, says that no
/// repository takes it.
fn offer(
    app: &Entity<AppState>,
    (issue, id): (TrackerIssue, Option<String>),
    takers: Vec<ProjectId>,
    window: &mut Window,
    cx: &mut App,
) {
    use gpui_component::WindowExt as _;

    if window.has_active_dialog(cx) {
        return;
    }
    if repositories(app.read(cx), Some(&takers)).is_empty() {
        let refusal = crate::strings::integrations::linear::workspace_project_refusal(
            &issue.identifier,
            None,
        );
        crate::state::toast::error(window.window_handle(), refusal, cx);
        return;
    }
    let target = repository::Target::Selected {
        issue: Box::new(issue),
        id,
        takers,
    };
    repository::show(app, target, window, cx);
}

#[cfg(test)]
mod takers_tests;

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;

    use super::*;
    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::state::app::Feed;

    /// [`AppState::two_environments`] with another repository listed first on
    /// this computer, so the plain fallback isn't the shared one.
    fn with_another_first() -> AppState {
        let mut app = AppState::two_environments();
        let mut mine = project(1, "r");
        mine.origin = Some("github.com/o/r".to_owned());
        app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![project(2, "another"), mine],
            workspaces: vec![workspace(1, 1, "mine")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
        app
    }

    #[test]
    fn repositories_lists_each_once_as_a_clone_that_takes_the_issue() {
        let app = AppState::two_environments();
        let ids = |takes| -> Vec<ProjectId> {
            repositories(&app, takes)
                .into_iter()
                .map(|(id, _)| id)
                .collect()
        };
        assert_eq!(ids(None), [project_id(1), project_id(102)]);
        assert_eq!(ids(Some(&[project_id(101)])), [project_id(101)]);
    }

    #[gpui::test]
    fn a_workspace_elsewhere_prefers_its_repository_here(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;
        let app = cx.new(|_| with_another_first());
        app.update(cx, |app, cx| {
            app.select(workspace_id(101), cx);
            assert_eq!(default_repository(app, None), Some(project_id(1)));
        });
    }
}
