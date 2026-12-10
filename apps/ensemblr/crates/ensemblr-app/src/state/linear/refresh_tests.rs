use std::time::Duration;

use ensemblr_client::integrations::{
    AccountFailure, IntegrationsInfo, KeyringState, LinearAccountInfo, LinearAccountState,
    LinearIssueDetail, LinearProblem,
};
use ensemblr_core::integrations::{
    IssueState, LinearAccountId, LinearIssueId, LinearOrganizationId, TrackerIssue, TrackerKey,
};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use crate::model::View;
use crate::model::linear::{OpenIssue, Saving};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::app::tests::places;
use crate::state::fake_daemon::{FakeDaemon, subscribed, wait_until};
use crate::state::refresh::REFRESH_EVERY;

/// The one account these tests read.
fn account() -> LinearAccountId {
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
        team: None,
        project_name: None,
        priority: 0,
        state: IssueState::Unstarted,
        state_name: String::new(),
        assignee: None,
        organization_name: None,
        account: Some(account()),
        takers: Vec::new(),
        updated_at: updated_at.to_owned(),
    }
}

/// ENG-1 in full, with `description`.
fn detail(title: &str, description: &str) -> LinearIssueDetail {
    LinearIssueDetail {
        issue: issue(title, "2026-11-07T10:00:00Z"),
        state_id: "unstarted".to_owned(),
        state_name: "Todo".to_owned(),
        description: Some(description.to_owned()),
        comments: Vec::new(),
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
fn one(detail: &LinearIssueDetail) -> Value {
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

/// An app on a fake daemon that answers `list_answer` to a list read and
/// `issue_answer` to a read of one issue, with one connected account.
struct Harness {
    fake: FakeDaemon,
    app: Entity<AppState>,
    _runtime: tokio::runtime::Runtime,
}

/// Creates the app in `cx` and supplies canned list and detail answers.
fn harness(cx: &mut TestAppContext, list_answer: Value, issue_answer: Value) -> Harness {
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("integrations"), Some("linear_issues" | "linear_issues_cached")) => {
                list_answer.clone()
            }
            (Some("integrations"), Some("linear_issue")) => issue_answer.clone(),
            (Some("integrations"), Some("refresh_trackers")) => freshness(),
            _ => crate::state::fake_daemon::done(),
        }
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places(fake.socket()), cx));
    wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
    app.update(cx, |app, _| {
        app.linear.info = Some(IntegrationsInfo {
            keyring: KeyringState::Memory,
            linear_client_id: true,
            linear: vec![LinearAccountInfo {
                id: account(),
                organization: LinearOrganizationId::new("org-a"),
                organization_name: "Acme".to_owned(),
                url_key: "acme".to_owned(),
                viewer_id: "user-ada".to_owned(),
                viewer_name: "Ada".to_owned(),
                state: LinearAccountState::Connected,
            }],
            infisical: Vec::new(),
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
    fn open(&self, detail: LinearIssueDetail, cx: &mut TestAppContext) {
        self.app.update(cx, |app, _| {
            app.linear.open = Some(OpenIssue {
                account: Some(account()),
                identifier: detail.issue.identifier.clone(),
            });
            app.linear.detail = Some(detail);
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
fn the_refresh_runs_only_while_the_window_is_active_and_linear_or_the_board_shows(
    cx: &mut TestAppContext,
) {
    let app = cx.new(|_| AppState::offline());
    let running =
        |cx: &mut TestAppContext| app.read_with(cx, |app, _| app.refreshes_visible_view());

    app.update(cx, |app, cx| app.show(View::Linear, cx));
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
fn a_visible_linear_view_reads_quietly_at_once_then_every_minute_until_hidden(
    cx: &mut TestAppContext,
) {
    let harness = harness(cx, list(&[issue("One", "2026-11-07T10:00:00Z")]), refusal());
    harness.app.update(cx, |app, cx| {
        app.show(View::Linear, cx);
        app.set_window_active(true, cx);
    });

    harness.wait_for("linear_issues", 1, cx);
    let first = harness.asked("linear_issues");
    assert_eq!(first[0]["quiet"], true, "no narrowed notice, no spinner");
    assert_eq!(first[0]["force"], false);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.linear.issues.len(), 1);
        assert!(!app.linear.loading && !app.linear.refreshing);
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
        app.linear
            .set_list(vec![issue("Shown", "2026-11-07T10:00:00Z")], Vec::new());
        app.refresh_linear_quietly(cx);
    });

    harness.wait_for("linear_issues", 1, cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.linear.issues[0].title, "Shown");
        assert_eq!(app.linear.failure, None);
        assert!(!app.linear.loading && !app.linear.refreshing);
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
        problem: LinearProblem::Unreachable,
    };
    harness
        .app
        .update(cx, |app, _| app.linear.narrowed = vec![failure.clone()]);
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, |app, cx| app.show(View::Linear, cx));

    harness
        .app
        .update(cx, |app, cx| app.linear_cache_changed(&[], cx));
    harness.wait_for("linear_issues_cached", 1, cx);
    settle(cx);
    assert_eq!(harness.asked("linear_issue").len(), 0);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.linear.narrowed, [failure]);
        assert_eq!(app.linear.issues, [] as [TrackerIssue; 0]);
    });

    let written = [LinearIssueId::new("i-1")];
    harness
        .app
        .update(cx, |app, cx| app.linear_cache_changed(&written, cx));
    harness.wait_for("linear_issues_cached", 2, cx);
    harness.wait_for("linear_issue", 1, cx);
    harness.app.read_with(cx, |app, _| {
        let shown = app.linear.detail.as_ref().expect("the open issue");
        assert_eq!(shown.issue.title, "Fresh title");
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
        app.linear.assets.insert(
            "https://uploads.linear.app/a.png".to_owned(),
            "/a.png".into(),
        );
        app.linear.edit_request = 4;
        app.refresh_open_linear_issue(cx);
    });

    harness.wait_for("linear_issue", 1, cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(
            app.linear.detail.as_ref().unwrap().issue.title,
            "Fresh title"
        );
        assert_eq!(app.linear.assets.len(), 1);
        assert_eq!(app.linear.edit_request, 4);
        assert!(!app.linear.loading);
    });
}

#[gpui::test]
fn nothing_reads_the_open_issue_while_it_is_edited_or_saved(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "## Goal")));
    harness.open(detail("Old title", "## Goal"), cx);

    harness.app.update(cx, |app, cx| {
        app.linear.editing = true;
        app.refresh_open_linear_issue(cx);
        app.linear.editing = false;
        app.linear.saving = Some(Saving {
            request: 1,
            draft: 0,
        });
        app.refresh_open_linear_issue(cx);
    });
    settle(cx);
    assert_eq!(harness.asked("linear_issue").len(), 0);
}

#[gpui::test]
fn an_answer_that_comes_after_the_editor_opened_never_replaces_the_detail(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "Rewritten")));
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, AppState::refresh_open_linear_issue);
    harness.app.update(cx, |app, cx| app.edit_linear(true, cx));

    harness.wait_for("linear_issue", 1, cx);
    harness.app.read_with(cx, |app, _| {
        let held = app.linear.detail.as_ref().expect("the open issue");
        assert_eq!(held.issue.title, "Old title", "Save compares with this");
        assert_eq!(held.description.as_deref(), Some("## Goal"));
    });
}

#[gpui::test]
fn an_answer_that_comes_after_another_edit_or_issue_is_dropped(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "## Goal")));
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, AppState::refresh_open_linear_issue);
    harness.app.update(cx, |app, _| app.linear.edit_request = 9);
    harness.wait_for("linear_issue", 1, cx);
    harness.app.read_with(cx, |app, _| {
        assert_eq!(app.linear.detail.as_ref().unwrap().issue.title, "Old title");
    });

    harness.app.update(cx, AppState::refresh_open_linear_issue);
    harness.app.update(cx, AppState::close_linear_issue);
    harness.wait_for("linear_issue", 2, cx);
    harness
        .app
        .read_with(cx, |app, _| assert!(app.linear.detail.is_none()));
}

#[gpui::test]
fn refresh_forces_the_choices_and_reads_the_open_issue_again(cx: &mut TestAppContext) {
    let harness = harness(cx, list(&[]), one(&detail("Fresh title", "## Goal")));
    harness.open(detail("Old title", "## Goal"), cx);
    harness.app.update(cx, |app, cx| {
        app.linear.metadata_asked.insert(account());
        app.reload_linear(cx);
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
        app.refresh_linear_quietly(cx);
        app.linear.list_request = app.linear.list_request.wrapping_add(1);
        app.linear.refreshing = true;
        app.linear.loading = true;
    });

    harness.wait_for("linear_issues", 1, cx);
    harness.app.read_with(cx, |app, _| {
        assert!(app.linear.issues.is_empty(), "the newer read decides");
        assert!(app.linear.refreshing && app.linear.loading);
    });
}
