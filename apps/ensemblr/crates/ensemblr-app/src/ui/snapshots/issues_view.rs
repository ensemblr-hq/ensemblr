//! Linear's deterministic scenes: list/detail, editor, accounts confirmation
//! and a Workspace header with a linked issue (phase 14 §3.4 #4–6, #8).

#![cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]

mod forges;

use ensemblr_client::integrations::{
    AccountFailure, ContainerChoice, IntegrationsInfo, IssueComment, IssueDetail, IssueMetadata,
    KeyringProblem, KeyringState, LinearAccountInfo, NamedChoice, StateChoice, TrackerAccountState,
    TrackerProblem,
};
use ensemblr_core::integrations::{
    IssueState, LinearIssueId, LinearOrganizationId, Person, TeamRef, TrackerIssue, TrackerKey,
};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::crowded;
use super::{Scene, scene};
use crate::model::View;
use crate::model::issues::reads::ListRead;
use crate::model::issues::{IssuesModel, IssuesSaved, KnownTeam, LinkedIssue, OpenIssue};
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

/// Returns the Issues snapshot scenes; takes no inputs.
pub(super) fn scenes() -> Vec<Scene> {
    let mut scenes = vec![
        scene("issues-view", issues_view),
        scene("issues-view-kaneo", |c, w, x| {
            main_with(kaneo_fixture(false), View::Issues, c, w, x).0
        }),
        scene("issues-view-kaneo-detail", |c, w, x| {
            main_with(kaneo_fixture(true), View::Issues, c, w, x).0
        }),
        scene("issues-view-one-account", issues_view_one_account),
        scene("issues-view-two-accounts", issues_view_two_accounts),
        scene("issues-view-account-narrowed", issues_view_account_narrowed),
        scene("issues-editor", issues_editor),
        scene("issues-view-empty-issue", issues_view_empty_issue),
        scene("issues-view-search", issues_view_search),
        scene("issues-view-search-empty", issues_view_search_empty),
        scene("workspace-secrets-notice", workspace_secrets_notice),
        scene("integrations-linear-confirm", integrations_confirm),
        scene("workspace-linked-issue", linked_issue),
        scene("workspace-linked-issue-loading", linked_issue_loading),
    ];
    scenes.extend(forges::scenes());
    scenes
}

/// Two Linear accounts and a Kaneo instance, one Linear organization and the
/// instance both called "Northstar", with Kaneo's `notice` when given.
///
/// Returns the model, the list closed.
pub(super) fn mixed_fixture(notice: Option<String>) -> IssuesModel {
    let mut model = fixture(false);
    model.detail = None;
    model.open = None;
    model.narrowed.clear();
    model.kaneo_notice = notice;
    if let Some(info) = model.info.as_mut() {
        let mut kaneo =
            super::kaneo::account(ensemblr_client::integrations::KaneoAccountState::Connected);
        kaneo.instance_name = Some("Northstar".to_owned());
        info.kaneo = vec![kaneo];
    }
    model
}

/// Draws the Issues view over [`mixed_fixture`] in `chrome`, `window` and `cx`.
pub(super) fn issues_view_mixed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_with(mixed_fixture(None), View::Issues, chrome, window, cx).0
}

/// Draws the Issues view with the Kaneo account chosen, its instance's name
/// too long for the filter, in `chrome`, `window` and `cx`.
pub(super) fn issues_view_mixed_chosen(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut model = mixed_fixture(None);
    if let Some(account) = model.info.as_mut().and_then(|info| info.kaneo.first_mut()) {
        account.instance_name = Some("Northstar Product Engineering and Design".to_owned());
        model.filter.account = Some(account.id.into());
    }
    let saved = IssuesSaved {
        filter: model.filter.clone(),
        ..IssuesSaved::default()
    };
    main_saved(model, saved, View::Issues, chrome, window, cx).0
}

/// Returns a Linear account fixture for ordinal `n` and connection `state`.
fn account(n: u8, state: TrackerAccountState) -> LinearAccountInfo {
    let organization_name = if n == 1 { "Acme" } else { "Northstar" };
    LinearAccountInfo {
        capabilities: ensemblr_core::integrations::IssueCapabilities::LINEAR,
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
                id: ensemblr_core::integrations::LinearTeamId::new(team_id(account)),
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
        viewer: None,
        owner: Some(account.organization_name.clone().into()),
        account: Some(account.id.into()),
        takers: Vec::new(),
        updated_at: format!("2026-10-{n:02}T10:00:00Z"),
    }
}

/// Returns the distinct ID of the TSC team in `account`'s organization.
fn team_id(account: &LinearAccountInfo) -> ensemblr_core::integrations::ContainerId {
    ensemblr_core::integrations::ContainerId::from(format!("team-tsc-{}", account.url_key))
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
    let acme = account(1, TrackerAccountState::Connected);
    let acme_id = acme.id;
    let northstar = account(2, TrackerAccountState::ReconnectRequired);
    let northstar_id = northstar.id;
    let issues: Vec<_> = (1..=16)
        .map(|n| issue(n, if n % 2 == 0 { &northstar } else { &acme }))
        .collect();
    let open = OpenIssue {
        account: issues[0].account,
        identifier: issues[0].identifier.clone(),
    };
    let detail = IssueDetail {
        due_date: None,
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
        labels:Vec::new(),
        comments_incomplete: false,
        cycle: Some("October".to_owned()),
        branch_name: Some("ps/tsc-312-master-flake".to_owned()),
    };
    let metadata = IssueMetadata {
        account: acme_id.into(),
        viewer: Person {
            id: "person-1".to_owned(),
            name: "Priya Shah".to_owned(),
        },
        containers: vec![ContainerChoice {
            id: team_id(&acme),
            key: "TSC".to_owned(),
            name: "Desktop".to_owned(),
            organization: None,
            states: vec![
                StateChoice {
                    id: "started".to_owned(),
                    name: "In Progress".to_owned(),
                    state: Some(IssueState::Started),
                    closed: false,
                },
                StateChoice {
                    id: "completed".to_owned(),
                    name: "Done".to_owned(),
                    state: Some(IssueState::Completed),
                    closed: true,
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
                        account: Some(account.id.into()),
                        key: "TSC".to_owned(),
                    },
                )
            })
            .collect(),
        info: Some(IntegrationsInfo {
            kaneo: Vec::new(),
            keyring: KeyringState::Unavailable {
                problem: KeyringProblem::NoKeyring,
            },
            linear_client_id: true,
            linear: vec![acme, northstar],
            infisical: Vec::new(),
            fleet: None,
        }),
        issues,
        narrowed: vec![AccountFailure {
            account: northstar_id.into(),
            organization_name: "Northstar".to_owned(),
            problem: TrackerProblem::ReconnectRequired,
        }],
        detail: Some(detail),
        open: Some(open),
        metadata: [(acme_id.into(), metadata)].into(),
        assets: [(
            "https://uploads.linear.app/example/graph.png".to_owned(),
            Ok(super::chat::rich::picture_file()),
        )]
        .into(),
        editing,
        ..IssuesModel::default()
    }
}

/// Draws the Issues view over an account with no issues, in `chrome`,
/// `window` and `cx`. Returns the view.
pub(super) fn issues_view_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = fixture(false);
    model.issues = Vec::new();
    model.detail = None;
    model.open = None;
    model.narrowed.clear();
    main_with(model, View::Issues, chrome, window, cx).0
}

fn main_with(
    model: IssuesModel,
    view: View,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> (AnyView, gpui::Entity<AppState>) {
    main_saved(model, IssuesSaved::default(), view, chrome, window, cx)
}

/// `main_with`, the Issues view's filters restored from `saved`, as the
/// layout file would hold them.
fn main_saved(
    model: IssuesModel,
    saved: IssuesSaved,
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
    layout.update(cx, |layout, cx| {
        layout.update(|layout| layout.issues = saved, cx);
    });
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    (main.into(), app)
}

/// What the stand-in second account can do: it has no label or assignee
/// filter, no priority, comments or creating, as a tracker with less to
/// offer would.
const fn stand_in_capabilities() -> ensemblr_core::integrations::IssueCapabilities {
    ensemblr_core::integrations::IssueCapabilities {
        label_filter: false,
        assignee_filter: false,
        search: true,
        create: false,
        update_state: true,
        container_filter: true,
        update_assignee: true,
        update_priority: false,
        comments: false,
        assets: true,
    }
}

/// `fixture` with both accounts connected, nothing left out, and the
/// second account the stand-in implementation. `open` is the index of the
/// issue open in the pane.
fn two_accounts(open: usize) -> IssuesModel {
    let mut model = fixture(false);
    if let Some(info) = model.info.as_mut() {
        for account in &mut info.linear {
            account.state = TrackerAccountState::Connected;
        }
        if let Some(second) = info.linear.get_mut(1) {
            second.capabilities = stand_in_capabilities();
        }
    }
    model.narrowed.clear();
    if let (Some(issue), Some(detail)) = (model.issues.get(open), model.detail.as_mut()) {
        model.open = Some(OpenIssue {
            account: issue.account,
            identifier: issue.identifier.clone(),
        });
        detail.issue = issue.clone();
    }
    model
}

/// One account: the account filter has nothing to choose, so it is not drawn.
fn issues_view_one_account(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = two_accounts(0);
    if let Some(info) = model.info.as_mut() {
        info.linear.truncate(1);
    }
    let kept = model
        .info
        .as_ref()
        .and_then(|info| info.linear.first().map(|a| a.id.into()));
    model.issues.retain(|issue| issue.account == kept);
    main_with(model, View::Issues, chrome, window, cx).0
}

/// Two accounts, every account's issues: the account filter at All, and
/// each row with its account's mark.
fn issues_view_two_accounts(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_with(two_accounts(0), View::Issues, chrome, window, cx).0
}

/// Two accounts, the stand-in's alone: its rows, and the controls it can't
/// serve gone from the toolbar and from its open issue.
fn issues_view_account_narrowed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = two_accounts(1);
    let second = model
        .info
        .as_ref()
        .and_then(|info| info.linear.get(1).map(|account| account.id.into()));
    let saved = IssuesSaved {
        filter: ensemblr_client::integrations::TrackerFilter {
            account: second,
            ..ensemblr_client::integrations::TrackerFilter::default()
        },
        ..IssuesSaved::default()
    };
    main_saved(model, saved, View::Issues, chrome, window, cx).0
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
    model.reads.begin(ListRead::Shown { force: false });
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
        .map(|team| ensemblr_core::integrations::ContainerId::from(team.id.clone()));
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

/// The title band's linked forge issue, clicked and still being read.
fn linked_issue_loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    const PAGE: &str = "https://github.com/acme/app/issues/12";
    let mut model = IssuesModel::clicked(PAGE);
    model.linked_fixture = Some(LinkedIssue::Forge {
        label: "#12".to_owned(),
        title: "Install Ensemblr through the master flake".to_owned(),
        url: PAGE.to_owned(),
        id: None,
    });
    main_with(model, View::Workspace, chrome, window, cx).0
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
            .map(|account| account.id.into()),
        identifier: "TSC-312".to_owned(),
        title: "Install Ensemblr through the master flake".to_owned(),
    });
    main_with(model, View::Workspace, chrome, window, cx).0
}

/// Returns a mixed-account model, opening the Kaneo detail when `detail` is
/// true.
pub(crate) fn kaneo_fixture(detail: bool) -> IssuesModel {
    let mut model = fixture(false);
    let mut account =
        super::kaneo::account(ensemblr_client::integrations::KaneoAccountState::Connected);
    account.capabilities = ensemblr_core::integrations::IssueCapabilities {
        assignee_filter: true,
        search: true,
        container_filter: true,
        ..Default::default()
    };
    if let Some(info) = model.info.as_mut() {
        info.linear.truncate(1);
        info.kaneo = vec![account.clone()];
    }
    let row = TrackerIssue {
        key: TrackerKey::Kaneo {
            organization: ensemblr_core::integrations::KaneoOrganizationId::new("org-acme"),
            key: "APP-30".to_owned(),
        },
        identifier: "APP-30".into(),
        title: "Keep the Board responsive while issues update".into(),
        url: "https://cloud.kaneo.app/dashboard/organization/org-acme/project/app/task/issue-30"
            .into(),
        account: Some(account.id.into()),
        project_name: Some("Desktop".into()),
        state_name: "In progress".into(),
        ..model.issues[0].clone()
    };
    let kept = model
        .info
        .as_ref()
        .and_then(|info| info.linear.first().map(|a| a.id.into()));
    model.issues.retain(|held| held.account == kept);
    model.issues.insert(0, row.clone());
    model.narrowed.clear();
    model.open = detail.then(|| OpenIssue {
        account: row.account,
        identifier: row.identifier.clone(),
    });
    model.detail = if detail {
        model.detail.map(|held| IssueDetail {
        due_date: Some("2026-12-31".into()),
        issue: row, state_name: "In progress".into(),
        description: Some("## Keep work in view\n\nRefresh issue cards without losing the selected Workspace.\n\n- Preserve keyboard focus\n- Keep the selected card visible".into()),
        comments: vec![], labels: vec![NamedChoice { id: "label-ui".into(), name: "Interface".into() }],
        ..held
    })
    } else {
        None
    };
    model
}
