//! Linear's deterministic scenes: list/detail, editor, accounts confirmation
//! and a Workspace header with a linked issue (phase 14 §3.4 #4–6, #8).

#![cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]

use ensemblr_client::integrations::{
    AccountFailure, ContainerChoice, IntegrationsInfo, IssueComment, IssueDetail, IssueMetadata,
    KeyringProblem, KeyringState, LinearAccountInfo, LinearAccountState, LinearProblem,
    NamedChoice, StateChoice,
};
use ensemblr_core::integrations::{
    IssueState, LinearIssueId, LinearOrganizationId, Person, TeamRef, TrackerIssue, TrackerKey,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::model::View;
use crate::model::issues::{IssuesModel, KnownTeam, LinkedIssue, OpenIssue};
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("issues-view", issues_view),
        scene("issues-editor", issues_editor),
        scene("issues-view-empty-issue", issues_view_empty_issue),
        scene("issues-view-search", issues_view_search),
        scene("issues-view-search-empty", issues_view_search_empty),
        scene("workspace-secrets-notice", workspace_secrets_notice),
        scene("integrations-linear-confirm", integrations_confirm),
        scene("workspace-linked-issue", linked_issue),
    ]
}

fn account(n: u8, state: LinearAccountState) -> LinearAccountInfo {
    let organization_name = if n == 1 { "Acme" } else { "Northstar" };
    LinearAccountInfo {
        capabilities: ensemblr_core::integrations::IssueCapabilities {
            label_filter: true,
            assignee_filter: true,
            search: true,
            create: true,
            update_state: true,
            container_filter: true,
            update_assignee: true,
            update_priority: true,
            comments: true,
            assets: true,
        },
        id: format!("00000000-0000-0000-0000-{n:012}").parse().unwrap(),
        organization: LinearOrganizationId::new(format!("org-{n}")),
        organization_name: organization_name.to_owned(),
        url_key: organization_name.to_ascii_lowercase(),
        viewer_id: format!("user-{n}"),
        viewer_name: if n == 1 { "Priya Shah" } else { "Alex Chen" }.to_owned(),
        state,
    }
}

/// Returns issue `n` for `account`, rotating through the workflow states.
fn issue(n: u8, account: &LinearAccountInfo) -> TrackerIssue {
    let (state, state_name) = match n % 5 {
        0 => (IssueState::Backlog, "Backlog"),
        1 => (IssueState::Started, "In Progress"),
        2 => (IssueState::Started, "In Review"),
        3 => (IssueState::Unstarted, "Todo"),
        _ => (IssueState::Completed, "Done"),
    };
    TrackerIssue {
        key: TrackerKey::Linear {
            organization: account.organization.clone(),
            issue: LinearIssueId::new(format!("issue-{n}")),
        },
        identifier: format!("TSC-{}", 311_u16 + u16::from(n)),
        title: [
            "Install Ensemblr through the master flake",
            "Keep OAuth refreshes single-flight",
            "Render uploaded diagrams in issue details",
            "Move linked issues to Done after merge",
        ]
        .get(usize::from(n.saturating_sub(1)) % 4)
        .unwrap_or(&"Linear integration work")
        .to_string(),
        url: format!(
            "https://linear.app/{}/issue/TSC-{}",
            account.url_key,
            311_u16 + u16::from(n)
        ),
        container: Some(
            TeamRef {
                id: team_id(account),
                key: "TSC".to_owned(),
            }
            .into(),
        ),
        project_name: Some(
            if n.is_multiple_of(2) {
                "Desktop"
            } else {
                "Ensemblr Next"
            }
            .to_owned(),
        ),
        priority: n % 5,
        state,
        state_name: state_name.to_owned(),
        assignee: Some(Person {
            id: "person-1".to_owned(),
            name: "Priya Shah".to_owned(),
        }),
        owner: Some(account.organization_name.clone().into()),
        account: Some(account.id),
        takers: Vec::new(),
        updated_at: format!("2026-10-{n:02}T10:00:00Z"),
    }
}

/// Returns the distinct ID of the TSC team in `account`'s organization.
fn team_id(account: &LinearAccountInfo) -> ensemblr_core::integrations::ContainerId {
    ensemblr_core::integrations::ContainerId::new(format!("team-tsc-{}", account.url_key))
}

/// Linear's view model for the scenes: two accounts, their issues, and the
/// script row with nothing read yet.
///
/// `editing` is whether the account editor is open. Returns the model.
#[expect(
    clippy::too_many_lines,
    reason = "the scene's data, one literal after another"
)]
pub(crate) fn fixture(editing: bool) -> IssuesModel {
    let acme = account(1, LinearAccountState::Connected);
    let acme_id = acme.id;
    let northstar = account(2, LinearAccountState::ReconnectRequired);
    let northstar_id = northstar.id;
    let issues: Vec<_> = (1..=16)
        .map(|n| issue(n, if n % 2 == 0 { &northstar } else { &acme }))
        .collect();
    let open = OpenIssue {
        account: issues[0].account,
        identifier: issues[0].identifier.clone(),
    };
    let detail = IssueDetail {
        issue: issues[0].clone(),
        state_id: "started".to_owned(),
        state_name: "In Progress".to_owned(),
        description: Some(
            "## Goal\n\nShip the NixOS package without a separate installer.\n\n![Package graph](https://uploads.linear.app/example/graph.png)"
                .to_owned(),
        ),
        comments: vec![IssueComment {
            id: "comment-1".to_owned(),
            author: Some("Alex Chen".to_owned()),
            body: "The module should expose both the package and service options.".to_owned(),
            created_at: "2026-10-21T09:30:00Z".to_owned(),
        }],
        comments_incomplete: false,
        cycle: Some("October".to_owned()),
        branch_name: Some("ps/tsc-312-master-flake".to_owned()),
    };
    let metadata = IssueMetadata {
        account: acme_id,
        viewer: Person {
            id: "person-1".to_owned(),
            name: "Priya Shah".to_owned(),
        },
        containers: vec![ContainerChoice {
            id: team_id(&acme),
            key: "TSC".to_owned(),
            name: "Desktop".to_owned(),
            states: vec![
                StateChoice {
                    id: "started".to_owned(),
                    name: "In Progress".to_owned(),
                    state: Some(IssueState::Started),
                },
                StateChoice {
                    id: "completed".to_owned(),
                    name: "Done".to_owned(),
                    state: Some(IssueState::Completed),
                },
            ],
        }],
        users: vec![
            Person {
                id: "person-1".to_owned(),
                name: "Priya Shah".to_owned(),
            },
            Person {
                id: "person-2".to_owned(),
                name: "Alex Chen".to_owned(),
            },
        ],
        projects: vec![NamedChoice {
            id: "project".to_owned(),
            name: "Ensemblr Next".to_owned(),
        }],
        labels: Vec::new(),
    };
    IssuesModel {
        known_teams: [&acme, &northstar]
            .into_iter()
            .map(|account| {
                (
                    team_id(account),
                    KnownTeam {
                        account: Some(account.id),
                        key: "TSC".to_owned(),
                    },
                )
            })
            .collect(),
        info: Some(IntegrationsInfo {
            keyring: KeyringState::Unavailable {
                problem: KeyringProblem::NoKeyring,
            },
            linear_client_id: true,
            linear: vec![acme, northstar],
            infisical: Vec::new(),
        }),
        issues,
        narrowed: vec![AccountFailure {
            account: northstar_id,
            organization_name: "Northstar".to_owned(),
            problem: LinearProblem::ReconnectRequired,
        }],
        detail: Some(detail),
        open: Some(open),
        metadata: [(acme_id, metadata)].into(),
        editing,
        ..IssuesModel::default()
    }
}

fn main_with(
    model: IssuesModel,
    view: View,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (AnyView, gpui::Entity<AppState>) {
    let app = cx.new(|_| crowded());
    app.update(cx, |app, cx| {
        app.set_issues_fixture(model, cx);
        app.show(view, cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (main.into(), app)
}

/// The Issues view with an issue open, in `chrome`, in `window` through
/// `cx`.
pub(super) fn issues_view(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_with(fixture(false), View::Issues, chrome, window, cx).0
}

/// A search narrowing the list, with Linear's answer still on its way:
/// Refresh's icon turns.
fn issues_view_search(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = fixture(false);
    "flake".clone_into(&mut model.search);
    model.refreshing = true;
    // Closed, so the list shows at every window size.
    model.detail = None;
    model.open = None;
    main_with(model, View::Issues, chrome, window, cx).0
}

/// A search nothing matches: the list says so, with the way to clear it.
fn issues_view_search_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = fixture(false);
    "billing export".clone_into(&mut model.search);
    model.detail = None;
    model.open = None;
    main_with(model, View::Issues, chrome, window, cx).0
}

/// An issue with no description and no comments, after a Workspace's
/// launch reported a Secrets link no Machine Identity reads: the Issues
/// view shows no Secrets banner.
fn issues_view_empty_issue(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = fixture(false);
    if let Some(detail) = model.detail.as_mut() {
        detail.description = None;
        detail.comments.clear();
    }
    let (view, app) = main_with(model, View::Issues, chrome, window, cx);
    secrets_notice(&app, cx);
    view
}

/// The selected Workspace after its launch reported a Secrets link no
/// Machine Identity reads: the notice above its composer.
fn workspace_secrets_notice(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (view, app) = main_with(fixture(false), View::Workspace, chrome, window, cx);
    secrets_notice(&app, cx);
    view
}

fn secrets_notice(app: &gpui::Entity<AppState>, cx: &mut App) {
    app.update(cx, |app, cx| {
        let workspace = app.selected();
        app.take_integrations_notice(
            workspace,
            &ensemblr_client::integrations::IntegrationsNotice::InfisicalNoAccountForLink,
        );
        cx.notify();
    });
}

/// Returns the editor and its immediate-change label inside the Issues view.
/// `chrome`, `window` and `cx` are the scene's rendering context.
fn issues_editor(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = fixture(true);
    let team = model
        .detail
        .as_ref()
        .and_then(|detail| detail.issue.container.as_ref())
        .map(|team| ensemblr_core::integrations::ContainerId::new(team.id.clone()));
    model.set_team(team);
    main_with(model, View::Issues, chrome, window, cx).0
}

fn integrations_confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = fixture(false);
    let account = model.info.as_ref().unwrap().linear[0].id;
    let app = cx.new(|_| crowded());
    Prefs::offline(&app, cx);
    app.update(cx, |app, cx| {
        app.set_issues_fixture(model, cx);
        app.show(View::Settings(Route::to(Pane::Integrations)), cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        crate::ui::integrations::linear::settings::disconnect_confirm(app, account, window, cx);
    });
    main.into()
}

fn linked_issue(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = fixture(false);
    model.linked_fixture = Some(LinkedIssue::Linear {
        account: model
            .info
            .as_ref()
            .unwrap()
            .linear
            .first()
            .map(|account| account.id),
        identifier: "TSC-312".to_owned(),
        title: "Install Ensemblr through the master flake".to_owned(),
    });
    main_with(model, View::Workspace, chrome, window, cx).0
}
