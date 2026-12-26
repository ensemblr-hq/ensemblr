//! The Issues view’s focus, navigation and issue details.

use super::{description_of, list_shown};

#[gpui::test]
fn shown_the_view_takes_the_keyboard_so_find_reaches_it(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;

    use super::IssuesView;
    use crate::model::View;
    use crate::state::app::AppState;
    use crate::state::layout::Layout;

    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    let layout = cx.new(|_| Layout::in_memory());
    let (view, cx) = cx.add_window_view(|_, cx| IssuesView::new(app.clone(), layout.clone(), cx));
    cx.run_until_parked();
    let focused = |cx: &mut gpui::VisualTestContext| {
        view.update_in(cx, |view, window, cx| {
            view.focus.contains_focused(window, cx)
        })
    };
    assert!(!focused(cx), "hidden, it leaves the keyboard alone");

    app.update(cx, |app, cx| app.show(View::Issues, cx));
    cx.run_until_parked();
    assert!(focused(cx), "shown, Cmd/Ctrl+F's context is on the path");
}

/// Checks issue navigation using test context `cx`; returns nothing.
#[gpui::test]
fn a_jump_scrolls_the_list_to_the_open_issue(cx: &mut gpui::TestAppContext) {
    use ensemblr_core::integrations::{
        IssueState, LinearIssueId, LinearOrganizationId, TrackerIssue, TrackerKey,
    };
    use gpui::AppContext as _;

    use super::IssuesView;
    use crate::model::issues::reads::{ListRead, ListReads};
    use crate::model::issues::{IssuesModel, OpenIssue};
    use crate::state::app::AppState;
    use crate::state::layout::Layout;

    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let row = |n: usize| TrackerIssue {
        key: TrackerKey::Linear {
            organization: LinearOrganizationId::new("o"),
            issue: LinearIssueId::new(format!("i-{n}")),
        },
        identifier: format!("ENG-{n}"),
        title: format!("Issue {n}"),
        url: String::new(),
        container: None,
        project_name: None,
        priority: 0,
        state: IssueState::Started,
        state_name: "In Progress".to_owned(),
        assignee: None,
        viewer: None,
        owner: None,
        account: None,
        takers: Vec::new(),
        updated_at: format!("2026-01-01T00:00:{:02}Z", 59 - n),
    };
    let jumped = |issues: Vec<TrackerIssue>, reads: ListReads| IssuesModel {
        issues,
        open: Some(OpenIssue {
            account: None,
            identifier: "ENG-50".to_owned(),
        }),
        detail: Some(ensemblr_client::integrations::IssueDetail {
            due_date: None,
            issue: row(50),
            state_id: "started".to_owned(),
            state_name: "In Progress".to_owned(),
            description: None,
            comments: Vec::new(),
            labels: Vec::new(),
            comments_incomplete: false,
            cycle: None,
            branch_name: None,
        }),
        reveal: 1,
        reads,
        ..IssuesModel::default()
    };
    let mut waiting = ListReads::default();
    let list = waiting
        .begin(ListRead::Shown { force: false })
        .expect("a shown read starts");
    waiting.reveal();
    let mut answered = waiting.clone();
    assert!(answered.end(list));
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.set_issues_fixture(jumped(Vec::new(), waiting), cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let (view, cx) = cx.add_window_view(|_, cx| IssuesView::new(app.clone(), layout.clone(), cx));
    cx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(900.)));
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(view.revealed, 0, "the jump waits for its list");
    });

    app.update(cx, |app, cx| {
        app.set_issues_fixture(jumped((0..60).map(row).collect(), answered), cx);
    });
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(view.revealed, 1, "the jump is settled");
        let scroll = view.list_scroll.0.borrow();
        let top = -scroll.base_handle.offset().y;
        let row = gpui::px(super::ROW_HEIGHT);
        assert!(top > row * 30., "the list scrolled toward ENG-50: {top:?}");
    });
}

#[gpui::test]
fn an_issue_without_comments_keeps_their_section_at_reading_width(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;

    use super::{IssuesView, READING};
    use crate::state::app::AppState;
    use crate::state::layout::Layout;

    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let mut model = crate::ui::snapshots::issues_view::fixture(false);
    model
        .detail
        .as_mut()
        .expect("the fixture opens an issue")
        .comments
        .clear();
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| app.set_issues_fixture(model, cx));
    let layout = cx.new(|_| Layout::in_memory());
    let (_view, cx) = cx.add_window_view(|_, cx| IssuesView::new(app.clone(), layout.clone(), cx));
    cx.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(900.)));
    cx.run_until_parked();
    let section = cx
        .debug_bounds("issues-comments")
        .expect("the comments section draws");
    assert_eq!(section.size.width, gpui::px(READING));
}

/// The account list of a Machine holding one connected Linear account.
///
/// `account` is the account's id. Returns the integrations info the feed
/// would carry, with every capability on.
fn one_connected_account(
    account: ensemblr_core::integrations::IssueAccountId,
) -> ensemblr_client::integrations::IntegrationsInfo {
    use ensemblr_client::integrations::{
        IntegrationsInfo, KeyringState, LinearAccountInfo, TrackerAccountState,
    };
    use ensemblr_core::integrations::LinearOrganizationId;

    IntegrationsInfo {
        kaneo: Vec::new(),
        keyring: KeyringState::Memory,
        linear_client_id: true,
        linear: vec![LinearAccountInfo {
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
            id: account.linear().unwrap(),
            organization: LinearOrganizationId::new("org-a"),
            organization_name: "Acme".to_owned(),
            url_key: "acme".to_owned(),
            viewer_id: "user-ada".to_owned(),
            viewer_name: "Ada".to_owned(),
            state: TrackerAccountState::Connected,
        }],
        infisical: Vec::new(),
        fleet: None,
    }
}

#[gpui::test]
fn the_workspace_button_says_creating_open_or_new(cx: &mut gpui::TestAppContext) {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::Lifecycle;
    use ensemblr_core::integrations::{
        IssueAccountId, LinearAccountId, LinearIssueId, LinearIssueRef, LinearOrganizationId,
    };
    use gpui::AppContext as _;

    use super::IssuesView;
    use crate::model::issues::IssuesModel;
    use crate::model::workspaces::testing::{project, workspace};
    use crate::state::app::{AppState, Feed};
    use crate::state::layout::Layout;
    use crate::strings::integrations::{linear as words, trackers};

    cx.update(ensemblr_ui::theme::init);
    let account: IssueAccountId =
        LinearAccountId::from_uuid(uuid::Uuid::from_u128(42)).into();
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "one")],
                workspaces: vec![workspace(1, 1, "w")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let layout = cx.new(|_| Layout::in_memory());
    let (view, cx) = cx.add_window_view(|_, cx| IssuesView::new(app.clone(), layout.clone(), cx));
    let button = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |view, cx| view.workspace_button(account, "ENG-1", cx))
    };
    let model = |opening: bool| IssuesModel {
        info: Some(one_connected_account(account)),
        opening: opening
            .then(|| (account, "ENG-1".to_owned()))
            .into_iter()
            .collect(),
        ..IssuesModel::default()
    };
    let made_from_eng_1 = |lifecycle| {
        let mut summary = workspace(1, 1, "w");
        summary.lifecycle = lifecycle;
        summary.linear_issue = Some(Box::new(LinearIssueRef {
            organization: LinearOrganizationId::new("org-a"),
            issue: LinearIssueId::new("i-1"),
            identifier: "ENG-1".to_owned(),
            team: ensemblr_core::integrations::LinearTeamId::new("team-a"),
        }));
        Feed::Event(WorkspacesEvent::WorkspaceChanged(summary))
    };

    app.update(cx, |app, cx| app.set_issues_fixture(model(false), cx));
    assert_eq!(button(cx), (words::NEW_WORKSPACE.get(), false));

    app.update(cx, |app, cx| {
        app.receive(made_from_eng_1(Lifecycle::Live), cx);
    });
    assert_eq!(
        button(cx),
        (words::OPEN_WORKSPACE.get(), false),
        "a live Workspace the app lists was made from the issue"
    );

    app.update(cx, |app, cx| {
        app.receive(made_from_eng_1(Lifecycle::Archived), cx);
    });
    assert_eq!(
        button(cx),
        (words::NEW_WORKSPACE.get(), false),
        "an archived Workspace doesn't hold the issue"
    );

    app.update(cx, |app, cx| {
        app.receive(made_from_eng_1(Lifecycle::Live), cx);
        app.set_issues_fixture(model(true), cx);
    });
    assert_eq!(
        button(cx),
        (trackers::CREATING.get(), true),
        "from the click to the answer"
    );
}

#[test]
fn a_narrow_window_reads_the_open_issue_in_place_of_the_list() {
    assert!(!list_shown(960., true));
    assert!(list_shown(960., false));
    assert!(list_shown(1200., true));
    assert!(list_shown(1440., true));
}

/// Checks blank descriptions; takes no inputs and returns nothing.
#[test]
fn a_blank_description_is_no_description() {
    use ensemblr_core::integrations::{
        IssueState, LinearIssueId, LinearOrganizationId, TrackerIssue, TrackerKey,
    };
    let mut detail = ensemblr_client::integrations::IssueDetail {
        due_date: None,
        issue: TrackerIssue {
            key: TrackerKey::Linear {
                organization: LinearOrganizationId::new("o"),
                issue: LinearIssueId::new("i"),
            },
            identifier: "AA-100".to_owned(),
            title: "Scan weho.org for business pages".to_owned(),
            url: "https://linear.app/aa/issue/AA-100".to_owned(),
            container: None,
            project_name: None,
            priority: 0,
            state: IssueState::Canceled,
            state_name: String::new(),
            assignee: None,
            viewer: None,
            owner: None,
            account: None,
            takers: Vec::new(),
            updated_at: String::new(),
        },
        state_id: "canceled".to_owned(),
        state_name: "Canceled".to_owned(),
        description: None,
        comments: Vec::new(),
        labels: Vec::new(),
        comments_incomplete: false,
        cycle: None,
        branch_name: None,
    };
    assert_eq!(description_of(&detail), None);
    detail.description = Some(" \n".to_owned());
    assert_eq!(description_of(&detail), None);
    detail.description = Some("## Goal".to_owned());
    assert_eq!(description_of(&detail), Some("## Goal"));
}
