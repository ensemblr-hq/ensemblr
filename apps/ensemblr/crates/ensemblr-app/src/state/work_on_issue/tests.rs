//! Finding the live Workspace an issue already has, on any connected
//! Environment.

use ensemblr_client::integrations::ForgeIssueRow;
use ensemblr_client::{IssuePage, WorkspaceSummary, WorkspacesEvent};
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_core::{EnvironmentId, ProjectId, WorkspaceId};
use gpui::Context;

use crate::model::workspaces::Everything;
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::ui::create_from::testing::long_backlog;

impl AppState {
    /// Takes `event` from the feed of the Environment `env`.
    pub(crate) fn hear_from(
        &mut self,
        env: EnvironmentId,
        event: WorkspacesEvent,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(slot) = self.environments.slot_of(env) {
            self.receive_from(slot, Feed::Event(event), cx);
        }
    }
}

/// Workspace `n` of Project `n`, made from the issue page at `url` with the
/// forge's `id`.
fn from_page(n: u128, url: &str, id: Option<&str>) -> WorkspaceSummary {
    let mut summary = workspace(n, n, "issue");
    summary.issue_page = Some(Box::new(IssuePage {
        url: url.to_owned(),
        id: id.map(str::to_owned),
    }));
    summary
}

/// The app with `workspaces` on a second Environment, where no detail has
/// loaded.
fn app_with(workspaces: Vec<WorkspaceSummary>) -> AppState {
    AppState::two_environments().with_ready_environment(
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(3)),
        "Tower",
        Everything {
            projects: vec![project(201, "a"), project(202, "b")],
            workspaces,
            ..Everything::default()
        },
    )
}

/// An issue of the Issues view at `url` with the forge's `id`.
fn row(url: &str, id: Option<&str>) -> ForgeIssueRow {
    ForgeIssueRow {
        issue: TrackerIssue {
            url: url.to_owned(),
            ..long_backlog()[0].clone()
        },
        id: id.map(str::to_owned),
    }
}

/// Where Workspace `n` of Project `n` is.
fn at(n: u128) -> (WorkspaceId, ProjectId) {
    (workspace_id(n), project_id(n))
}

#[test]
fn two_issues_of_one_number_keep_their_own_workspaces() {
    let app = app_with(vec![
        from_page(201, "https://github.com/octocat/one/issues/42", Some("I_1")),
        from_page(202, "https://github.com/octocat/two/issues/42", Some("I_2")),
    ]);

    let found = |url, id| app.live_forge_workspace(&row(url, Some(id)));

    assert_eq!(
        found("https://github.com/octocat/one/issues/42", "I_1"),
        Some(at(201))
    );
    assert_eq!(
        found("https://github.com/octocat/two/issues/42", "I_2"),
        Some(at(202))
    );
    assert_eq!(
        found("https://github.com/octocat/three/issues/42", "I_3"),
        None
    );
}

#[test]
fn a_renamed_repository_matches_by_id_and_a_reused_name_does_not() {
    let app = app_with(vec![from_page(
        201,
        "https://github.com/octocat/old/issues/7",
        Some("I_7"),
    )]);

    let renamed = row("https://github.com/octocat/new/issues/7", Some("I_7"));
    let reused = row("https://github.com/octocat/old/issues/7", Some("I_900"));
    let unnamed = row("https://github.com/octocat/old/issues/7", None);

    assert_eq!(app.live_forge_workspace(&renamed), Some(at(201)));
    assert_eq!(app.live_forge_workspace(&reused), None);
    assert_eq!(app.live_forge_workspace(&unnamed), Some(at(201)));
}

#[gpui::test]
fn a_released_workspace_is_not_the_one_of_its_issue(cx: &mut gpui::TestAppContext) {
    let kaneo = crate::ui::snapshots::issues_view::kaneo_fixture(false).issues[0].clone();
    let url = "https://github.com/octocat/one/issues/42";
    let released = |mut summary: WorkspaceSummary| {
        summary.pickup = Some(ensemblr_client::WorkspacePickup {
            automation: "implement".parse().expect("a name"),
            issues: Vec::new(),
            pages: Vec::new(),
            released: true,
        });
        summary
    };
    let app = app_with(vec![
        released(from_page(201, url, Some("I_1"))),
        released(from_page(202, &kaneo.url, None)),
    ]);

    assert_eq!(app.live_forge_workspace(&row(url, Some("I_1"))), None);
    assert_eq!(cx.update(|cx| app.live_kaneo_workspace(&kaneo, cx)), None);
}

#[gpui::test]
fn a_kaneo_issue_finds_a_workspace_whose_detail_never_loaded(cx: &mut gpui::TestAppContext) {
    let issue = crate::ui::snapshots::issues_view::kaneo_fixture(false).issues[0].clone();
    let app = app_with(vec![from_page(201, &issue.url, None)]);

    assert_eq!(
        cx.update(|cx| app.live_kaneo_workspace(&issue, cx)),
        Some(at(201))
    );
}
