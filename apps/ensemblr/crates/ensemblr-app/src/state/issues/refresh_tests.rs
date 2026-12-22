use std::time::Duration;

use ensemblr_client::integrations::{
    AccountFailure, IntegrationsInfo, IssueComment, IssueDetail, KeyringState, LinearAccountInfo,
    TrackerAccountState, TrackerProblem,
};
use ensemblr_core::integrations::{
    IssueAccountId, IssueState, LinearIssueId, LinearOrganizationId, TrackerIssue, TrackerKey,
};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use crate::model::View;
use crate::model::issues::{OpenIssue, Saving};
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::app::tests::places;
use crate::state::fake_daemon::{FakeDaemon, subscribed, wait_until};
use crate::state::refresh::REFRESH_EVERY;

/// The one account these tests read.
fn account() -> IssueAccountId {
    "00000000-0000-0000-0000-000000000001".parse().unwrap()
}

/// ENG-1, titled `title`, updated at `updated_at`.
fn issue(title: &str, updated_at: &str) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Linear {
            organization: LinearOrganizationId::new("org-a"),
            issue: LinearIssueId::new("i-1"),
        },
        identifier: "ENG-1".to_owned(),
        title: title.to_owned(),
        url: "https://linear.app/acme/issue/ENG-1".to_owned(),
        container: None,
        project_name: None,
        priority: 0,
        state: IssueState::Unstarted,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: None,
        account: Some(account()),
        takers: Vec::new(),
        updated_at: updated_at.to_owned(),
    }
}

/// Returns issue ENG-1 with the supplied `title` and `description`.
fn detail(title: &str, description: &str) -> IssueDetail {
    IssueDetail {
        due_date: None,
        issue: issue(title, "2026-11-07T10:00:00Z"),
        state_id: "unstarted".to_owned(),
        state_name: "Todo".to_owned(),
        description: Some(description.to_owned()),
        comments: Vec::new(),
        labels: Vec::new(),
        comments_incomplete: false,
        cycle: None,
        branch_name: None,
    }
}

/// What the daemon says to a list read.
fn list(issues: &[TrackerIssue]) -> Value {
    json!({"ok": {
        "type": "integrations",
        "integrations": "linear_issues",
        "issues": issues,
        "narrowed": [],
    }})
}

/// What the daemon says to a read of one issue.
fn one(detail: &IssueDetail) -> Value {
    json!({"ok": {
        "type": "integrations",
        "integrations": "linear_issue",
        "detail": detail,
    }})
}

/// What the daemon says when it refuses.
fn refusal() -> Value {
    json!({"err": {
        "code": "integrations",
        "problem": "linear_script_other_command",
        "path": "/bin/other",
    }})
}

/// What the daemon says to a refresh of the Board's sources.
fn freshness() -> Value {
    json!({"ok": {"type": "integrations", "integrations": "freshness", "freshness": []}})
}

/// What the daemon says to opening a Workspace for an issue.
fn opened() -> Value {
    json!({"ok": {
        "type": "integrations",
        "integrations": "linear_issue_opened",
        "workspace": workspace_id(1),
        "created": false,
        "shown": false,
    }})
}

/// What the daemon says when several Projects take the issue.
fn several(projects: &[u128]) -> Value {
    let projects: Vec<_> = projects.iter().map(|n| project_id(*n)).collect();
    json!({"err": {
        "code": "integrations",
        "problem": "several_projects_for_issue",
        "identifier": "ENG-1",
        "projects": projects,
    }})
}

/// An app on a fake daemon that answers `list_answer` to a list read and
/// `issue_answer` to a read of one issue, with one connected account.
struct Harness {
    fake: FakeDaemon,
    app: Entity<AppState>,
    _runtime: tokio::runtime::Runtime,
}

/// Creates the app in `cx` and supplies canned list and detail answers.
fn harness(cx: &mut TestAppContext, list_answer: Value, issue_answer: Value) -> Harness {
    harness_with_projects(cx, list_answer, issue_answer, opened())
}

/// [`harness`] with two Projects, one Workspace of the first, and `open_answer`
/// as the answer to opening a Workspace for an issue.
fn harness_with_projects(
    cx: &mut TestAppContext,
    list_answer: Value,
    issue_answer: Value,
    open_answer: Value,
) -> Harness {
    let cached_answer = list_answer.clone();
    harness_answering(cx, (list_answer, cached_answer), issue_answer, open_answer)
}

/// [`harness_with_projects`] with `answers` to a list read that asks Linear
/// and to one that reads the daemon's cache.
fn harness_answering(
    cx: &mut TestAppContext,
    (list_answer, cached_answer): (Value, Value),
    issue_answer: Value,
    open_answer: Value,
) -> Harness {
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(
                &json!([project(1, "one"), project(2, "two")]),
                &json!([workspace(1, 1, "w")]),
            ),
            (Some("integrations"), Some("linear_issues")) => list_answer.clone(),
            (Some("integrations"), Some("linear_issues_cached")) => cached_answer.clone(),
            (Some("integrations"), Some("linear_issue")) => issue_answer.clone(),
            (Some("integrations"), Some("linear_asset")) => {
                json!({"ok":{"type":"integrations","integrations":"asset_file","path":"/cached-kaneo.png"}})
            }
            (Some("integrations"), Some("linear_metadata"))
                if request["account"]["tracker"] == "kaneo" =>
            {
                json!({"ok":{
                    "type":"integrations","integrations":"linear_metadata","metadata":{
                        "account":request["account"],"viewer":{"id":"user","name":"User"},
                        "teams":[{"id":"empty","key":"EMPTY","name":"Empty project","states":[]}],
                        "users":[{"id":"fresh","name":"Fresh member"}],"projects":[],"labels":[]
                    }
                }})
            }
            (Some("integrations"), Some("refresh_trackers")) => freshness(),
            (Some("integrations"), Some("open_linear_issue")) => open_answer.clone(),
            _ => crate::state::fake_daemon::done(),
        }
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places(fake.socket()), cx));
    wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
    app.update(cx, |app, _| {
        app.issues.info = Some(IntegrationsInfo {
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
                id: account().linear().unwrap(),
                organization: LinearOrganizationId::new("org-a"),
                organization_name: "Acme".to_owned(),
                url_key: "acme".to_owned(),
                viewer_id: "user-ada".to_owned(),
                viewer_name: "Ada".to_owned(),
                state: TrackerAccountState::Connected,
            }],
            infisical: Vec::new(),
            fleet: None,
        });
    });
    Harness {
        fake,
        app,
        _runtime: runtime,
    }
}

impl Harness {
    /// Opens `detail` in the pane as a read of it would.
    fn open(&self, detail: IssueDetail, cx: &mut TestAppContext) {
        self.app.update(cx, |app, _| {
            app.issues.open = Some(OpenIssue {
                account: Some(account()),
                identifier: detail.issue.identifier.clone(),
            });
            app.issues.detail = Some(detail);
        });
    }

    /// The requests of `integrations` kind `kind` the daemon has had.
    fn asked(&self, kind: &str) -> Vec<Value> {
        self.fake
            .requests("integrations")
            .into_iter()
            .filter(|request| request["integrations"] == kind)
            .collect()
    }

    /// Runs the app until the daemon has had `count` requests of `kind`.
    fn wait_for(&self, kind: &str, count: usize, cx: &mut TestAppContext) {
        wait_until(cx, |_| self.asked(kind).len() >= count);
        cx.run_until_parked();
    }
}

/// Runs the app a moment, for a request that must not come.
fn settle(cx: &mut TestAppContext) {
    std::thread::sleep(Duration::from_millis(50));
    cx.run_until_parked();
}

#[gpui::test]
fn the_refresh_runs_only_while_the_window_is_active_and_issues_or_the_board_shows(
    cx: &mut TestAppContext,
) {
    let app = cx.new(|_| AppState::offline());
    let running =
        |cx: &mut TestAppContext| app.read_with(cx, |app, _| app.refreshes_visible_view());

    app.update(cx, |app, cx| app.show(View::Issues, cx));
    assert!(!running(cx), "an inactive window refreshes nothing");
    app.update(cx, |app, cx| app.set_window_active(true, cx));
    assert!(running(cx));
    app.update(cx, |app, cx| app.show(View::Workspace, cx));
    assert!(!running(cx));
    app.update(cx, |app, cx| app.show(View::Board, cx));
    assert!(running(cx));
    app.update(cx, |app, cx| app.show(View::Onboarding, cx));
    assert!(!running(cx), "a view that covers the window is on screen");
    app.update(cx, AppState::back);
    assert!(running(cx));
    app.update(cx, |app, cx| app.set_window_active(false, cx));
    assert!(!running(cx));
}

#[gpui::test]
fn a_visible_issues_view_reads_quietly_at_once_then_every_minute_until_hidden(
    cx: &mut TestAppContext,
) {
    let harness = harness(cx, list(&[issue("One", "2026-11-07T10:00:00Z")]), refusal());
    harness.app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.set_window_active(true, cx);
    });

    harness.wait_for("linear_issues", 1, cx);
    let first = harness.asked("linear_issues");
    assert_eq!(first[0]["quiet"], true, "no narrowed notice, no spinner");
    assert_eq!(first[0]["force"], false);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| app.issues.issues.len() == 1)
    });
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.issues.len(), 1);
        assert!(!app.issues.loading && !app.issues.refreshing);
    });

    cx.executor().advance_clock(Duration::from_secs(59));
    settle(cx);
    assert_eq!(harness.asked("linear_issues").len(), 1);
    cx.executor().advance_clock(Duration::from_secs(2));
    harness.wait_for("linear_issues", 2, cx);

    harness
        .app
        .update(cx, |app, cx| app.set_window_active(false, cx));
    cx.executor().advance_clock(REFRESH_EVERY * 3);
    settle(cx);
    assert_eq!(harness.asked("linear_issues").len(), 2);
    assert!(
        harness.asked("linear_metadata").is_empty(),
        "a quiet read asks for no choices"
    );
}

/// The Show command, which the sidebar row and the palette both run, opens
/// the Issues view and, the window being active, the view asks for its list
/// on entry (ADR 0238).
#[gpui::test]
fn the_show_command_opens_the_issues_view_and_the_refresh_asks_on_entry(cx: &mut TestAppContext) {
    use crate::command::integrations::IntegrationsCommand;

    let harness = harness(cx, list(&[issue("One", "2026-11-07T10:00:00Z")]), refusal());
    harness
        .app
        .update(cx, |app, cx| app.set_window_active(true, cx));
    settle(cx);
    assert!(
        harness.asked("linear_issues").is_empty(),
        "nothing shows yet"
    );

    let window = cx.add_empty_window();
    let app = harness.app.clone();
    window.update(|_, cx| {
        crate::ui::integrations::issues::run(IntegrationsCommand::ShowLinear, &app, cx);
    });

    harness
        .app
        .read_with(cx, |app, _| assert_eq!(app.view(), View::Issues));
    harness.wait_for("linear_issues", 1, cx);
}

#[gpui::test]
fn a_visible_board_refreshes_its_sources_without_a_spinner(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), refusal());
    harness.app.update(cx, |app, cx| {
        app.show(View::Board, cx);
        app.set_window_active(true, cx);
    });

    harness.wait_for("refresh_trackers", 1, cx);
    assert_eq!(harness.asked("refresh_trackers")[0]["force"], false);
    harness
        .app
        .read_with(cx, |app, _| assert!(!app.trackers.backlog.refreshing));
    assert_eq!(harness.asked("linear_issues").len(), 0);
}

#[gpui::test]
fn a_quiet_read_that_fails_leaves_the_list_and_the_spinner_state_as_they_were(
    cx: &mut TestAppContext,
) {
    let harness = harness(cx, refusal(), refusal());
    harness.app.update(cx, |app, cx| {
        app.issues
            .set_list(vec![issue("Shown", "2026-11-07T10:00:00Z")], Vec::new());
        app.refresh_issues_quietly(cx);
    });

    harness.wait_for("linear_issues", 1, cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.issues[0].title, "Shown");
        assert_eq!(app.issues.failure, None);
        assert!(!app.issues.loading && !app.issues.refreshing);
    });
}

/// Checks the push requests sent by the app in `cx` and that the cache
/// cannot restore rows excluded by an earlier remote failure.
#[gpui::test]
fn the_push_reads_the_list_and_the_open_issue_only_when_it_was_written(cx: &mut TestAppContext) {
    let fresh = detail("Fresh title", "## Goal");
    let harness = harness(cx, list(std::slice::from_ref(&fresh.issue)), one(&fresh));
    let failure = AccountFailure {
        account: account(),
        organization_name: "Acme".to_owned(),
        problem: TrackerProblem::Unreachable,
    };
    harness
        .app
        .update(cx, |app, _| app.issues.narrowed = vec![failure.clone()]);
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, |app, cx| app.show(View::Issues, cx));

    harness
        .app
        .update(cx, |app, cx| app.linear_cache_changed(&[], cx));
    harness.wait_for("linear_issues_cached", 1, cx);
    settle(cx);
    assert_eq!(harness.asked("linear_issue").len(), 0);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.narrowed, [failure]);
        assert_eq!(app.issues.issues, [] as [TrackerIssue; 0]);
    });

    let written = [LinearIssueId::new("i-1")];
    harness
        .app
        .update(cx, |app, cx| app.linear_cache_changed(&written, cx));
    harness.wait_for("linear_issues_cached", 2, cx);
    harness.wait_for("linear_issue", 1, cx);
    wait_until(cx, |cx| {
        harness.app.read_with(cx, |app, _| {
            app.issues
                .detail
                .as_ref()
                .is_some_and(|shown| shown.issue.title == "Fresh title")
        })
    });

    harness.app.update(cx, |app, cx| app.show(View::Board, cx));
    harness
        .app
        .update(cx, |app, cx| app.linear_cache_changed(&written, cx));
    settle(cx);
    assert_eq!(harness.asked("linear_issues"), [] as [Value; 0]);
    assert_eq!(harness.asked("linear_issues_cached").len(), 2);
    assert_eq!(harness.asked("linear_issue").len(), 1);
}

#[gpui::test]
fn a_quiet_refresh_of_the_open_issue_keeps_the_images_and_the_edit_request(
    cx: &mut TestAppContext,
) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "## Goal")));
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, |app, cx| {
        app.issues.assets.insert(
            "https://uploads.linear.app/a.png".to_owned(),
            Ok("/a.png".into()),
        );
        app.issues.edit_request = 4;
        app.refresh_open_issue(cx);
    });

    harness.wait_for("linear_issue", 1, cx);
    wait_until(cx, |cx| {
        harness.app.read_with(cx, |app, _| {
            app.issues
                .detail
                .as_ref()
                .is_some_and(|shown| shown.issue.title == "Fresh title")
        })
    });
    harness.app.read_with(cx, |app, _| {
        assert_eq!(
            app.issues.detail.as_ref().unwrap().issue.title,
            "Fresh title"
        );
        assert_eq!(app.issues.assets.len(), 1);
        assert_eq!(app.issues.edit_request, 4);
        assert!(!app.issues.loading);
    });
}

#[gpui::test]
fn a_quiet_refresh_reads_a_picture_that_failed_again(cx: &mut TestAppContext) {
    const PICTURE: &str = "https://uploads.linear.app/a.png";
    let fresh = detail("Fresh title", &format!("![a]({PICTURE})"));
    let harness = harness(cx, list(&[]), one(&fresh));
    harness.open(detail("Old title", &format!("![a]({PICTURE})")), cx);
    harness.app.update(cx, |app, cx| {
        app.issues
            .assets
            .insert(PICTURE.to_owned(), Err("Offline.".to_owned()));
        app.refresh_open_issue(cx);
    });

    harness.wait_for("linear_asset", 1, cx);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| app.issues.assets[PICTURE].is_ok())
    });
}

#[gpui::test]
fn nothing_reads_the_open_issue_while_it_is_edited_or_saved(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "## Goal")));
    harness.open(detail("Old title", "## Goal"), cx);

    harness.app.update(cx, |app, cx| {
        app.issues.editing = true;
        app.refresh_open_issue(cx);
        app.issues.editing = false;
        app.issues.saving = Some(Saving {
            request: 1,
            draft: 0,
        });
        app.refresh_open_issue(cx);
    });
    settle(cx);
    assert_eq!(harness.asked("linear_issue").len(), 0);
}

#[gpui::test]
fn an_answer_that_comes_after_the_editor_opened_never_replaces_the_detail(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "Rewritten")));
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, AppState::refresh_open_issue);
    harness.app.update(cx, |app, cx| app.edit_linear(true, cx));

    harness.wait_for("linear_issue", 1, cx);
    settle(cx);
    harness.app.read_with(cx, |app, _| {
        let held = app.issues.detail.as_ref().expect("the open issue");
        assert_eq!(held.issue.title, "Old title", "Save compares with this");
        assert_eq!(held.description.as_deref(), Some("## Goal"));
    });
}

#[gpui::test]
fn an_answer_that_comes_after_another_edit_or_issue_is_dropped(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "## Goal")));
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, AppState::refresh_open_issue);
    harness.app.update(cx, |app, _| app.issues.edit_request = 9);
    harness.wait_for("linear_issue", 1, cx);
    settle(cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.detail.as_ref().unwrap().issue.title, "Old title");
    });

    harness.app.update(cx, AppState::refresh_open_issue);
    harness.app.update(cx, AppState::close_linear_issue);
    harness.wait_for("linear_issue", 2, cx);
    settle(cx);
    harness
        .app
        .read_with(cx, |app, _| assert!(app.issues.detail.is_none()));
}

#[gpui::test]
fn refresh_forces_the_choices_and_reads_the_open_issue_again(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "## Goal")));
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, |app, cx| {
        app.issues.metadata_asked.insert(account());
        app.reload_issues(cx);
    });

    harness.wait_for("linear_metadata", 1, cx);
    harness.wait_for("linear_issue", 1, cx);
    harness.wait_for("linear_issues", 1, cx);
    assert_eq!(harness.asked("linear_metadata")[0]["force"], true);
    assert_eq!(harness.asked("linear_issues")[0]["force"], true);
}

#[gpui::test]
fn a_late_list_answer_does_not_end_a_read_the_user_started_since(cx: &mut TestAppContext) {
    let harness = harness(
        cx,
        list(&[issue("Late", "2026-11-07T10:00:00Z")]),
        refusal(),
    );
    harness.app.update(cx, |app, cx| {
        app.refresh_issues_quietly(cx);
        app.issues.list_request = app.issues.list_request.wrapping_add(1);
        app.issues.refreshing = true;
        app.issues.loading = true;
    });

    harness.wait_for("linear_issues", 1, cx);
    settle(cx);
    harness.app.read_with(cx, |app, _| {
        assert!(app.issues.issues.is_empty(), "the newer read decides");
        assert!(app.issues.refreshing && app.issues.loading);
    });
}

/// A comment by Ada with `id`.
fn comment(id: &str) -> IssueComment {
    IssueComment {
        id: id.to_owned(),
        author: Some("Ada".to_owned()),
        body: "Hello".to_owned(),
        created_at: "2026-11-07T10:00:00Z".to_owned(),
    }
}

/// What the daemon says to a list read that left `account` out for `problem`.
fn list_without_account(problem: TrackerProblem) -> Value {
    let failure = AccountFailure {
        account: account(),
        organization_name: "Acme".to_owned(),
        problem,
    };
    json!({"ok": {
        "type": "integrations",
        "integrations": "linear_issues",
        "issues": [],
        "narrowed": [failure],
    }})
}

#[gpui::test]
fn selecting_a_workspace_while_issues_shows_ends_the_refresh(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.set_window_active(true, cx);
    });
    assert!(app.read_with(cx, |app, _| app.refreshes_visible_view()));

    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    assert!(!app.read_with(cx, |app, _| app.refreshes_visible_view()));
}

#[gpui::test]
fn a_visible_board_asks_nothing_while_no_linear_account_is_connected(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), refusal());
    harness.app.update(cx, |app, cx| {
        app.issues.info = None;
        app.show(View::Board, cx);
        app.set_window_active(true, cx);
    });

    settle(cx);
    assert_eq!(harness.asked("refresh_trackers"), [] as [Value; 0]);
}

#[gpui::test]
fn a_cache_push_during_a_quiet_read_waits_for_its_answer_and_then_runs(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[issue("One", "2026-11-07T10:00:00Z")]), refusal());
    harness.app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.refresh_issues_quietly(cx);
        let asked = app.issues.quiet_request;
        app.linear_cache_changed(&[], cx);
        assert_eq!(
            app.issues.quiet_request, asked,
            "the push supersedes nothing"
        );
        assert!(app.issues.cache_pending);
    });

    harness.wait_for("linear_issues", 1, cx);
    harness.wait_for("linear_issues_cached", 1, cx);
    harness.app.read_with(cx, |app, _| {
        assert!(!app.issues.cache_pending && !app.issues.quiet_remote);
        assert_eq!(app.issues.issues.len(), 1);
    });
}

#[gpui::test]
fn a_cache_push_during_a_read_the_user_started_runs_after_its_answer(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[issue("One", "2026-11-07T10:00:00Z")]), refusal());
    harness.app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.refresh_issues(cx);
        app.linear_cache_changed(&[], cx);
        assert!(app.issues.cache_pending);
    });
    assert_eq!(harness.asked("linear_issues_cached").len(), 0);

    harness.wait_for("linear_issues", 1, cx);
    harness.wait_for("linear_issues_cached", 1, cx);
}

#[gpui::test]
fn a_quiet_read_keeps_the_rows_of_an_account_that_failed_for_now(cx: &mut TestAppContext) {
    let harness = harness(
        cx,
        list_without_account(TrackerProblem::Unreachable),
        refusal(),
    );
    harness.app.update(cx, |app, cx| {
        app.issues
            .set_list(vec![issue("Shown", "2026-11-07T10:00:00Z")], Vec::new());
        app.refresh_issues_quietly(cx);
    });

    harness.wait_for("linear_issues", 1, cx);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| !app.issues.narrowed.is_empty())
    });
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.issues[0].title, "Shown");
        assert_eq!(app.issues.narrowed.len(), 1, "the failure is still said");
    });
}

#[gpui::test]
fn a_quiet_read_drops_the_rows_of_an_account_that_must_sign_in_again(cx: &mut TestAppContext) {
    let harness = harness(
        cx,
        list_without_account(TrackerProblem::ReconnectRequired),
        refusal(),
    );
    harness.app.update(cx, |app, cx| {
        app.issues
            .set_list(vec![issue("Shown", "2026-11-07T10:00:00Z")], Vec::new());
        app.refresh_issues_quietly(cx);
    });

    harness.wait_for("linear_issues", 1, cx);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| !app.issues.narrowed.is_empty())
    });
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.issues, [] as [TrackerIssue; 0]);
    });
}

#[gpui::test]
fn a_quiet_answer_older_than_the_newest_quiet_read_of_the_issue_is_dropped(
    cx: &mut TestAppContext,
) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "## Goal")));
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, |app, cx| {
        app.refresh_open_issue(cx);
        app.issues.quiet_detail_request = app.issues.quiet_detail_request.wrapping_add(1);
    });

    harness.wait_for("linear_issue", 1, cx);
    settle(cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.detail.as_ref().unwrap().issue.title, "Old title");
    });
}

#[gpui::test]
fn a_complete_quiet_answer_shows_a_deleted_comment_gone(cx: &mut TestAppContext) {
    let mut fresh = detail("Fresh title", "## Goal");
    fresh.comments = vec![comment("c-1")];
    let harness = harness(cx, list(&[]), one(&fresh));
    let mut shown = detail("Old title", "## Goal");
    shown.comments = vec![comment("c-1"), comment("c-2")];
    harness.open(shown, cx);
    harness.app.update(cx, AppState::refresh_open_issue);

    harness.wait_for("linear_issue", 1, cx);
    wait_until(cx, |cx| {
        harness.app.read_with(cx, |app, _| {
            app.issues
                .detail
                .as_ref()
                .is_some_and(|held| held.issue.title == "Fresh title")
        })
    });
    harness.app.read_with(cx, |app, _| {
        let held = app.issues.detail.as_ref().unwrap();
        let ids: Vec<_> = held.comments.iter().map(|held| held.id.as_str()).collect();
        assert_eq!(ids, ["c-1"]);
    });
}

#[gpui::test]
fn an_incomplete_quiet_answer_is_merged_with_the_comments_shown_by_id(cx: &mut TestAppContext) {
    let mut partial = detail("Fresh title", "## Goal");
    partial.comments = vec![comment("c-1")];
    partial.comments_incomplete = true;
    let harness = harness(cx, list(&[]), one(&partial));
    let mut shown = detail("Old title", "## Goal");
    shown.comments = vec![comment("c-1"), comment("c-2")];
    harness.open(shown, cx);
    harness.app.update(cx, AppState::refresh_open_issue);

    harness.wait_for("linear_issue", 1, cx);
    wait_until(cx, |cx| {
        harness.app.read_with(cx, |app, _| {
            app.issues
                .detail
                .as_ref()
                .is_some_and(|held| held.issue.title == "Fresh title")
        })
    });
    harness.app.read_with(cx, |app, _| {
        let held = app.issues.detail.as_ref().unwrap();
        let mut ids: Vec<_> = held.comments.iter().map(|held| held.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["c-1", "c-2"]);
        assert!(held.comments_incomplete);
    });
}

#[gpui::test]
fn a_cache_push_after_a_quiet_read_that_kept_rows_keeps_them(cx: &mut TestAppContext) {
    let cached = list(&[issue("Shown", "2026-11-07T10:00:00Z")]);
    let harness = harness_answering(
        cx,
        (list_without_account(TrackerProblem::Unreachable), cached),
        refusal(),
        opened(),
    );
    harness.app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.issues
            .set_list(vec![issue("Shown", "2026-11-07T10:00:00Z")], Vec::new());
        app.refresh_issues_quietly(cx);
    });
    harness.wait_for("linear_issues", 1, cx);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| !app.issues.narrowed.is_empty())
    });

    harness
        .app
        .update(cx, |app, cx| app.linear_cache_changed(&[], cx));
    harness.wait_for("linear_issues_cached", 1, cx);
    settle(cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.issues[0].title, "Shown");
        assert_eq!(app.issues.narrowed.len(), 1);
    });
}

#[gpui::test]
fn a_cache_push_after_a_quiet_read_that_dropped_rows_keeps_them_dropped(cx: &mut TestAppContext) {
    let cached = list(&[issue("Shown", "2026-11-07T10:00:00Z")]);
    let harness = harness_answering(
        cx,
        (
            list_without_account(TrackerProblem::ReconnectRequired),
            cached,
        ),
        refusal(),
        opened(),
    );
    harness.app.update(cx, |app, cx| {
        app.show(View::Issues, cx);
        app.issues
            .set_list(vec![issue("Shown", "2026-11-07T10:00:00Z")], Vec::new());
        app.refresh_issues_quietly(cx);
    });
    harness.wait_for("linear_issues", 1, cx);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| !app.issues.narrowed.is_empty())
    });

    harness
        .app
        .update(cx, |app, cx| app.linear_cache_changed(&[], cx));
    harness.wait_for("linear_issues_cached", 1, cx);
    settle(cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.issues, [] as [TrackerIssue; 0]);
    });
}

#[gpui::test]
fn a_visible_board_asks_nothing_while_every_linear_account_must_sign_in_again(
    cx: &mut TestAppContext,
) {
    let harness = harness(cx, list(&[]), refusal());
    harness.app.update(cx, |app, cx| {
        if let Some(info) = app.issues.info.as_mut() {
            info.linear[0].state = TrackerAccountState::ReconnectRequired;
        }
        app.show(View::Board, cx);
        app.set_window_active(true, cx);
    });

    settle(cx);
    assert_eq!(harness.asked("refresh_trackers"), [] as [Value; 0]);
}

#[gpui::test]
fn a_live_workspace_made_from_the_issue_is_selected_with_no_request(cx: &mut TestAppContext) {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::integrations::LinearIssueRef;

    use crate::state::app::Feed;

    let harness = work_on_harness(cx, opened());
    let window = root_window(cx);
    harness.app.update(cx, |app, cx| {
        let mut made = workspace(2, 2, "made");
        made.linear_issue = Some(Box::new(LinearIssueRef {
            organization: LinearOrganizationId::new("org-a"),
            issue: LinearIssueId::new("i-1"),
            identifier: "ENG-1".to_owned(),
            team: ensemblr_core::integrations::LinearTeamId::new("team-a"),
        }));
        app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(made)), cx);
        app.work_on_linear_issue(account(), "ENG-1".to_owned(), window, cx);
    });

    settle(cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.selected(), Some(workspace_id(2)));
        assert!(!app.issues.is_opening(account(), "ENG-1"));
    });
    assert_eq!(harness.asked("open_linear_issue"), [] as [Value; 0]);
}

#[gpui::test]
fn new_workspace_from_the_issues_view_leaves_the_project_to_the_daemon(cx: &mut TestAppContext) {
    let harness = work_on_harness(cx, opened());
    let window = root_window(cx);
    harness.app.update(cx, |app, cx| {
        app.work_on_linear_issue(account(), "ENG-1".to_owned(), window, cx);
    });

    harness.wait_for("open_linear_issue", 1, cx);
    settle(cx);
    let asked = harness.asked("open_linear_issue");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["work_dir"], Value::Null);
}

#[gpui::test]
fn several_projects_naming_the_selected_one_ask_again_with_its_checkout(cx: &mut TestAppContext) {
    let harness = work_on_harness(cx, several(&[1, 2]));
    let window = root_window(cx);
    harness.app.update(cx, |app, cx| {
        app.work_on_linear_issue(account(), "ENG-1".to_owned(), window, cx);
    });

    harness.wait_for("open_linear_issue", 2, cx);
    let asked = harness.asked("open_linear_issue");
    assert_eq!(asked[0]["work_dir"], Value::Null);
    assert_eq!(asked[1]["work_dir"], "/home/you/code/one");
}

#[gpui::test]
fn several_projects_without_the_selected_one_ask_once(cx: &mut TestAppContext) {
    let harness = work_on_harness(cx, several(&[2, 3]));
    let window = root_window(cx);
    harness.app.update(cx, |app, cx| {
        app.work_on_linear_issue(account(), "ENG-1".to_owned(), window, cx);
    });

    harness.wait_for("open_linear_issue", 1, cx);
    settle(cx);
    assert_eq!(harness.asked("open_linear_issue").len(), 1);
}

#[gpui::test]
fn the_issue_is_opening_from_the_click_until_the_answer(cx: &mut TestAppContext) {
    let harness = work_on_harness(cx, opened());
    let window = root_window(cx);
    harness.app.update(cx, |app, cx| {
        app.work_on_linear_issue(account(), "ENG-1".to_owned(), window, cx);
    });
    harness.app.read_with(cx, |app, _| {
        assert!(app.issues.is_opening(account(), "ENG-1"));
    });

    harness.wait_for("open_linear_issue", 1, cx);
    settle(cx);
    harness.app.read_with(cx, |app, _| {
        assert!(!app.issues.is_opening(account(), "ENG-1"));
    });
}

#[gpui::test]
fn a_refused_ask_ends_the_opening(cx: &mut TestAppContext) {
    let harness = work_on_harness(cx, several(&[3]));
    let window = root_window(cx);
    harness.app.update(cx, |app, cx| {
        app.work_on_linear_issue(account(), "ENG-1".to_owned(), window, cx);
    });

    harness.wait_for("open_linear_issue", 1, cx);
    settle(cx);
    harness.app.read_with(cx, |app, _| {
        assert!(!app.issues.is_opening(account(), "ENG-1"));
    });
}

/// A window whose root view takes toasts.
fn root_window(cx: &mut TestAppContext) -> gpui::AnyWindowHandle {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    cx.add_window(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    })
    .into()
}

/// A harness whose Workspace `w` of Project `one` is selected, and whose
/// daemon answers opening an issue with `open_answer`.
fn work_on_harness(cx: &mut TestAppContext, open_answer: Value) -> Harness {
    let harness = harness_with_projects(cx, list(&[]), refusal(), open_answer);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| app.store().live().count() == 1)
    });
    harness
        .app
        .update(cx, |app, cx| app.select(workspace_id(1), cx));
    harness
}

/// Verifies both colliding Kaneo rows retain organization scope through opens, refreshes and edits.
#[gpui::test]
fn kaneo_colliding_detail_reads_refreshes_and_edits_keep_scope(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let mut first = detail("Acme", "Markdown");
    let account = ensemblr_core::integrations::TrackerAccountRef::Kaneo(
        ensemblr_core::integrations::KaneoAccountId::from_uuid(uuid::Uuid::from_u128(30)),
    );
    first.issue.account = Some(account);
    first.issue.key = TrackerKey::Kaneo {
        organization: ensemblr_core::integrations::KaneoOrganizationId::new("acme"),
        key: "APP-30".into(),
    };
    first.issue.identifier = "APP-30".into();
    first.issue.url = "https://kaneo.example/acme/task/APP-30".into();
    let mut second = first.clone();
    second.issue.key = TrackerKey::Kaneo {
        organization: ensemblr_core::integrations::KaneoOrganizationId::new("beta"),
        key: "APP-30".into(),
    };
    second.issue.title = "Beta".into();
    second.issue.url = "https://kaneo.example/beta/task/APP-30".into();
    let samples = [first.clone(), second.clone()];
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("integrations"), Some("resolve_kaneo_link")) => {
                json!({"ok":{"type":"integrations","integrations":"kaneo_issue_resolved","issue":if request["link"].as_str().unwrap().contains("/beta/") {"beta-id"} else {"acme-id"}}})
            }
            (Some("integrations"), Some("linear_issue" | "linear_update_issue")) => {
                one(&samples[usize::from(request["issue"] == "beta-id")])
            }
            _ => crate::state::fake_daemon::done(),
        }
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places(fake.socket()), cx));
    wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
    for (sample, opaque) in [(&first, "acme-id"), (&second, "beta-id")] {
        app.update(cx, |app, cx| {
            app.open_linear_issue(Some(account), sample.issue.url.clone(), cx);
        });
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| {
                app.issues
                    .detail
                    .as_ref()
                    .is_some_and(|held| held.issue.key == sample.issue.key)
            })
        });
        let before = fake
            .requests("integrations")
            .iter()
            .filter(|r| r["integrations"] == "resolve_kaneo_link")
            .count();
        app.update(cx, AppState::refresh_open_issue);
        wait_until(cx, |_| {
            fake.requests("integrations")
                .iter()
                .filter(|r| r["integrations"] == "resolve_kaneo_link")
                .count()
                > before
        });
        app.update(cx, |app, cx| {
            app.update_linear_issue(
                ensemblr_client::integrations::IssuePatch {
                    title: Some("Edited".into()),
                    ..Default::default()
                },
                cx,
            );
        });
        wait_until(cx, |_| {
            fake.requests("integrations")
                .iter()
                .any(|r| r["integrations"] == "linear_update_issue" && r["issue"] == opaque)
        });
    }
}

/// Verifies Refresh requests choices for a Kaneo account even when it has no rows.
#[gpui::test]
fn refresh_loads_empty_kaneo_account_metadata(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Issue", "")));
    let id = ensemblr_core::integrations::KaneoAccountId::default();
    harness.app.update(cx, |app, cx| {
        let info = app.issues.info.as_mut().unwrap();
        info.linear.clear();
        info.kaneo = vec![ensemblr_client::integrations::KaneoAccountInfo {
            instance_name: None,
            id,
            address: "https://kaneo.example".into(),
            api_address: "https://kaneo.example/api".into(),
            user: ensemblr_core::integrations::Person {
                id: "user".into(),
                name: "User".into(),
            },
            organizations: vec![],
            state: ensemblr_client::integrations::KaneoAccountState::Connected,
            expires_at: None,
            capabilities: ensemblr_core::integrations::IssueCapabilities::default(),
        }];
        app.reload_issues(cx);
    });
    harness.wait_for("linear_metadata", 1, cx);
    let request = &harness.asked("linear_metadata")[0];
    assert_eq!(request["account"], json!({"tracker":"kaneo","account":id}));
    assert_eq!(request["force"], true);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| app.issues.metadata.contains_key(&id.into()))
    });
    harness.app.read_with(cx, |app, _| {
        let metadata = &app.issues.metadata[&id.into()];
        assert_eq!(metadata.users[0].name, "Fresh member");
        assert_eq!(metadata.containers[0].name, "Empty project");
        assert_eq!(app.issues.account_options()[1].1, "kaneo.example");
    });
}

/// Verifies a Kaneo Markdown image reaches the account-scoped fetch and the displayed image cache.
#[gpui::test]
fn kaneo_images_reach_the_private_display_cache(cx: &mut TestAppContext) {
    let id = ensemblr_core::integrations::KaneoAccountId::default();
    let mut image_detail = detail("Image", "![private](https://kaneo.example/api/asset/image)");
    image_detail.issue.account = Some(id.into());
    let harness = harness(cx, list(&[]), one(&image_detail));
    harness.app.update(cx, |app, cx| {
        app.issues.info.as_mut().unwrap().kaneo.push(
            ensemblr_client::integrations::KaneoAccountInfo {
                instance_name: None,
                id,
                address: "https://kaneo.example".into(),
                api_address: "https://kaneo.example/api".into(),
                user: ensemblr_core::integrations::Person {
                    id: "user".into(),
                    name: "User".into(),
                },
                organizations: vec![],
                state: ensemblr_client::integrations::KaneoAccountState::Connected,
                expires_at: None,
                capabilities: ensemblr_core::integrations::IssueCapabilities {
                    assets: true,
                    ..ensemblr_core::integrations::IssueCapabilities::default()
                },
            },
        );
        app.open_linear_issue(Some(id.into()), "issue".into(), cx);
    });
    harness.wait_for("linear_asset", 1, cx);
    wait_until(cx, |cx| {
        harness
            .app
            .read_with(cx, |app, _| !app.issues.assets.is_empty())
    });
    let request = &harness.asked("linear_asset")[0];
    assert_eq!(request["account"], json!({"tracker":"kaneo","account":id}));
    assert_eq!(request["url"], "https://kaneo.example/api/asset/image");
    harness.app.read_with(cx, |app, _| {
        assert_eq!(
            app.issues.assets["https://kaneo.example/api/asset/image"],
            Ok(std::path::PathBuf::from("/cached-kaneo.png"))
        );
    });
}

/// Returns the list answer whose account failed for `problem` yet still
/// answered `rows`.
fn list_with_failed_account(problem: TrackerProblem, rows: &[TrackerIssue]) -> Value {
    let mut answer = list_without_account(problem);
    answer["ok"]["issues"] = json!(rows);
    answer
}

/// Pushes a cache change after `harness` read its list, quietly or not as
/// `quiet` says, and checks in `cx` that the row is still listed.
fn a_cache_push_keeps_the_row(harness: &Harness, quiet: bool, cx: &mut TestAppContext) {
    harness.app.update(cx, |app, cx| {
        app.issues.set_list(Vec::new(), Vec::new());
        app.show(View::Issues, cx);
        if quiet {
            app.refresh_issues_quietly(cx);
        } else {
            app.refresh_issues(cx);
        }
    });
    wait_until(cx, |cx| {
        harness.app.read_with(cx, |app, _| {
            !app.issues.narrowed.is_empty() && !app.issues.refreshing && !app.issues.quiet_remote
        })
    });
    let before = harness.asked("linear_issues_cached").len();
    harness
        .app
        .update(cx, |app, cx| app.linear_cache_changed(&[], cx));
    harness.wait_for("linear_issues_cached", before + 1, cx);
    cx.run_until_parked();
    harness.app.read_with(cx, |app, _| {
        assert_eq!(
            app.issues.issues.len(),
            1,
            "the paced account keeps its row"
        );
    });
}

/// A pause reached before the first row hides nothing a later cache read
/// brings; `cx` is the test app.
#[gpui::test]
fn a_carried_pause_never_hides_the_rows_a_cache_push_brings(cx: &mut TestAppContext) {
    let row = issue("New", "2026-11-07T10:00:00Z");
    for problem in [
        TrackerProblem::SyncPaused,
        TrackerProblem::RateLimited { reset_at_ms: None },
    ] {
        let paused = list_with_failed_account(problem, &[]);
        let harness = harness_answering(
            cx,
            (paused, list(std::slice::from_ref(&row))),
            refusal(),
            opened(),
        );
        harness.app.update(cx, |app, cx| {
            app.issues.set_list(Vec::new(), Vec::new());
            app.show(View::Issues, cx);
            app.refresh_issues(cx);
        });
        wait_until(cx, |cx| {
            harness.app.read_with(cx, |app, _| {
                !app.issues.narrowed.is_empty() && !app.issues.refreshing
            })
        });
        harness
            .app
            .update(cx, |app, cx| app.linear_cache_changed(&[], cx));
        wait_until(cx, |cx| {
            harness
                .app
                .read_with(cx, |app, _| app.issues.issues.len() == 1)
        });
    }
}

#[gpui::test]
fn a_cache_push_keeps_the_rows_a_pacing_failure_came_with(cx: &mut TestAppContext) {
    let row = issue("Shown", "2026-11-07T10:00:00Z");
    for quiet in [false, true] {
        let answer =
            list_with_failed_account(TrackerProblem::SyncPaused, std::slice::from_ref(&row));
        let harness = harness_answering(
            cx,
            (answer, list(std::slice::from_ref(&row))),
            refusal(),
            opened(),
        );
        a_cache_push_keeps_the_row(&harness, quiet, cx);
    }
}
