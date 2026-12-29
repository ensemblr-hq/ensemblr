//! The Issues view's forge issues against two fake daemons, this Machine's and
//! another one.

use ensemblr_client::integrations::{
    ForgeIssueDetail, ForgeIssueList, ForgeIssueOutcome, IssuePatch,
};
use ensemblr_client::{Client, ForgeInfo, WorkspacesEvent};
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_core::integrations::{ContainerId, IssueState};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use crate::model::issues::forge_open::ForgeRef;
use crate::model::issues::forge_tests::{detail, env, github, list, row};
use crate::model::issues::origin::{IssueContainerPick, IssueOrigin};
use crate::model::issues::{IssueTarget, IssuesSaved, tests::one_connected_account};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::state::fake_daemon::{FakeDaemon, done, gate, wait_until};

pub(super) const PAGE: &str = "https://github.com/acme/api/issues/1";

/// What a daemon answers to a list read: `list` at the revision 1.
pub(super) fn listed(list: &ForgeIssueList) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "forge_listing",
        "listing": {"answer": "list", "revision": 1, "list": list}}})
}

/// What a daemon answers to a follow-up that saw no change.
pub(super) fn unchanged() -> Value {
    json!({"ok": {"type": "integrations", "integrations": "forge_listing",
        "listing": {"answer": "unchanged"}}})
}

/// What a daemon answers to a search.
pub(super) fn found(list: &ForgeIssueList) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "forge_issues", "list": list}})
}

/// What a daemon answers to a read of one issue.
pub(super) fn one(detail: &ForgeIssueDetail) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "forge_issue", "detail": detail}})
}

/// `acme/api#1`, titled `title`.
pub(super) fn api(title: &str) -> ForgeIssueDetail {
    let mut issue = github("acme/api", 1, 1);
    issue.title = title.to_owned();
    detail(
        issue,
        "node-1",
        "![shot](https://github.com/user-attachments/assets/u1)",
    )
}

/// A daemon that lists `list`, reads `held` and answers `updated` to an edit.
fn daemon(list: ForgeIssueList, held: ForgeIssueDetail, updated: Value) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("forge_issues") => listed(&list),
        Some("search_forge_issues") => found(&list),
        Some("forge_issue") => one(&held),
        Some("update_forge_issue") => updated.clone(),
        _ => done(),
    })
}

/// The requests of `integrations` kind `kind` that `fake` has had.
pub(super) fn asked(fake: &FakeDaemon, kind: &str) -> Vec<Value> {
    fake.requests("integrations")
        .into_iter()
        .filter(|request| request["integrations"] == kind)
        .collect()
}

/// An app on this Machine's daemon `own` and the other Machine's `studio`.
pub(super) struct Pair {
    pub(super) app: Entity<AppState>,
    pub(super) own: FakeDaemon,
    pub(super) studio: FakeDaemon,
    _runtime: tokio::runtime::Runtime,
}

/// Connects an app of two Environments to `own` and `studio`, driven by `cx`.
pub(super) fn pair(cx: &mut TestAppContext, own: FakeDaemon, studio: FakeDaemon) -> Pair {
    FakeDaemon::allow(cx);
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let connect = |fake: &FakeDaemon| {
        runtime
            .block_on(Client::connect(fake.socket(), "forge tests"))
            .expect("the fake answers")
    };
    let state = AppState::two_environments()
        .with_io(&io)
        .with_environment_client(env(1), connect(&own))
        .with_environment_client(env(2), connect(&studio));
    let app = cx.new(|_| state);
    Pair {
        app,
        own,
        studio,
        _runtime: runtime,
    }
}

impl Pair {
    /// Reads the lists and waits for `rows` of them.
    pub(super) fn list(&self, rows: usize, cx: &mut TestAppContext) {
        self.app.update(cx, AppState::refresh_issues);
        wait_until(cx, |cx| {
            self.app
                .read_with(cx, |app, _| app.issues.forges.rows().len() == rows)
        });
    }

    /// Opens `PAGE` and waits for its detail.
    pub(super) fn open(&self, cx: &mut TestAppContext) {
        self.app.update(cx, |app, cx| {
            app.open_target(
                IssueTarget::Forge(ForgeRef {
                    url: PAGE.to_owned(),
                    id: None,
                }),
                cx,
            );
        });
        wait_until(cx, |cx| {
            self.app
                .read_with(cx, |app, _| app.issues.forge_open.is_some())
        });
    }

    /// Opens the editor and types a title.
    pub(super) fn retitle(&self, title: &str, cx: &mut TestAppContext) {
        self.app.update(cx, |app, cx| {
            app.edit_linear(true, cx);
            app.linear_draft_changed();
            app.save_linear_issue(
                IssuePatch {
                    title: Some(title.to_owned()),
                    ..IssuePatch::default()
                },
                cx,
            );
        });
    }

    /// Feeds `event` as the other Machine's connection would.
    pub(super) fn studio_says(&self, event: WorkspacesEvent, cx: &mut TestAppContext) {
        self.app.update(cx, |app, cx| {
            app.receive_from(Slot::Other(0), Feed::Event(event), cx);
        });
    }

    /// Whether the open issue has no edit on its way.
    pub(super) fn settled(&self, cx: &mut TestAppContext) {
        wait_until(cx, |cx| {
            self.app.read_with(cx, |app, _| {
                let open = app.issues.forge_open.as_ref();
                open.is_some_and(|open| open.writing.is_none())
            })
        });
    }
}

/// What a daemon answers to an edit that came out as `outcome`, leaving `held`.
pub(super) fn saved(outcome: &ForgeIssueOutcome, held: &ForgeIssueDetail) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "forge_issue_updated",
        "outcome": outcome, "detail": held}})
}

#[gpui::test]
fn a_dropped_machine_keeps_the_draft_and_saves_nothing_until_read_again(cx: &mut TestAppContext) {
    let held = api("Old");
    let own = daemon(
        list(vec![row(github("acme/web", 1, 2), "node-web")]),
        api("Never asked"),
        done(),
    );
    let outcome = saved(&ForgeIssueOutcome::Saved, &api("Mine"));
    let studio = daemon(
        list(vec![row(held.row.issue.clone(), "node-1")]),
        held,
        outcome,
    );
    let pair = pair(cx, own, studio);
    pair.list(2, cx);
    pair.open(cx);
    assert_eq!(
        asked(&pair.own, "forge_issue"),
        [] as [Value; 0],
        "the studio lists it"
    );
    pair.app.update(cx, |app, cx| app.edit_linear(true, cx));

    pair.studio_says(WorkspacesEvent::Disconnected, cx);
    pair.app.update(cx, |app, cx| {
        assert_eq!(app.issues.forges.rows().len(), 1, "its rows are gone");
        assert!(app.issues.editing, "the draft stays");
        assert!(!app.issues.forge_writable());
        app.linear_draft_changed();
        app.save_linear_issue(
            IssuePatch {
                title: Some("Mine".to_owned()),
                ..IssuePatch::default()
            },
            cx,
        );
    });
    assert_eq!(asked(&pair.studio, "update_forge_issue"), [] as [Value; 0]);

    pair.studio_says(
        WorkspacesEvent::Resubscribed {
            projects: Vec::new(),
            workspaces: Vec::new(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        },
        cx,
    );
    wait_until(cx, |cx| {
        pair.app.read_with(cx, |app, _| app.issues.forge_writable())
    });
    pair.app.update(cx, |app, cx| {
        app.save_linear_issue(
            IssuePatch {
                title: Some("Mine".to_owned()),
                ..IssuePatch::default()
            },
            cx,
        );
    });
    wait_until(cx, |cx| {
        pair.app.read_with(cx, |app, _| !app.issues.editing)
    });
    let update = &asked(&pair.studio, "update_forge_issue")[0];
    assert_eq!(update["url"], PAGE);
    assert_eq!(update["id"], "node-1");
    assert_eq!(
        update["patch"]["title"],
        json!({"from": "Old", "to": "Mine"})
    );
    assert_eq!(asked(&pair.own, "update_forge_issue"), [] as [Value; 0]);
}

#[gpui::test]
fn a_conflict_keeps_the_editor_and_the_next_save_is_against_theirs(cx: &mut TestAppContext) {
    let held = api("Old");
    let conflict = ForgeIssueOutcome::Conflict {
        changed: vec![ensemblr_client::integrations::ForgeIssueField::Title],
    };
    let answer = saved(&conflict, &api("Theirs"));
    let own = daemon(
        list(vec![row(held.row.issue.clone(), "node-1")]),
        held,
        answer,
    );
    let pair = pair(cx, own, daemon(list(Vec::new()), api("-"), done()));
    pair.list(1, cx);
    pair.open(cx);

    pair.retitle("Mine", cx);
    pair.settled(cx);
    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.editing);
        let open = app.issues.forge_open.as_ref().expect("still open");
        assert_eq!(open.outcome, Some(conflict.clone()));
        let detail = app.issues.detail.as_ref().expect("shown");
        assert_eq!(detail.issue.title, "Theirs");
    });

    pair.app.update(cx, |app, cx| {
        app.save_linear_issue(
            IssuePatch {
                title: Some("Mine".to_owned()),
                ..IssuePatch::default()
            },
            cx,
        );
    });
    pair.settled(cx);
    let updates = asked(&pair.own, "update_forge_issue");
    assert_eq!(updates[1]["patch"]["title"]["from"], "Theirs");
}

#[gpui::test]
fn a_tick_and_a_close_change_one_thing_each(cx: &mut TestAppContext) {
    let held = api("Old");
    let answer = saved(&ForgeIssueOutcome::Saved, &held);
    let own = daemon(
        list(vec![row(held.row.issue.clone(), "node-1")]),
        held,
        answer,
    );
    let pair = pair(cx, own, daemon(list(Vec::new()), api("-"), done()));
    pair.list(1, cx);
    pair.open(cx);

    pair.app.update(cx, |app, cx| {
        app.tick_forge_assignee("mia".to_owned(), true, cx);
    });
    pair.settled(cx);
    pair.app
        .update(cx, |app, cx| app.set_forge_issue_open(false, cx));
    pair.settled(cx);
    let updates = asked(&pair.own, "update_forge_issue");
    assert_eq!(
        updates[0]["patch"],
        json!({"assignee": {"id": "mia", "assigned": true}})
    );
    assert_eq!(updates[1]["patch"], json!({"open": false}));
}

#[gpui::test]
fn a_pictures_bytes_are_asked_of_the_pinned_machine(cx: &mut TestAppContext) {
    let held = api("Old");
    let own = daemon(list(Vec::new()), api("-"), done());
    let studio = daemon(
        list(vec![row(held.row.issue.clone(), "node-1")]),
        held,
        done(),
    );
    let pair = pair(cx, own, studio);
    pair.list(1, cx);
    pair.open(cx);

    wait_until(cx, |cx| {
        pair.app
            .read_with(cx, |app, _| !app.issues.assets.is_empty())
    });
    let blob = pair.studio.requests("blob");
    assert!(blob[0].to_string().contains("user-attachments/assets/u1"));
    assert_eq!(pair.own.requests("blob"), [] as [Value; 0]);
}

#[gpui::test]
fn a_slow_machine_holds_back_neither_linear_nor_the_others_rows(cx: &mut TestAppContext) {
    let (release, hold) = gate();
    let studio = FakeDaemon::concurrent(move |request| {
        if request["integrations"] == "forge_issues" {
            hold();
        }
        done()
    });
    let mine = list(vec![row(github("acme/web", 1, 1), "node-web")]);
    let own = FakeDaemon::concurrent(move |request| match request["integrations"].as_str() {
        Some("forge_issues") => listed(&mine),
        Some("linear_issues") => json!({"ok": {"type": "integrations",
            "integrations": "linear_issues", "issues": [], "narrowed": []}}),
        _ => done(),
    });
    let pair = pair(cx, own, studio);
    pair.app.update(cx, |app, _| {
        app.issues.info = Some(one_connected_account(
            "00000000-0000-0000-0000-000000000001"
                .parse()
                .expect("an id"),
        ));
    });

    pair.list(1, cx);
    wait_until(cx, |cx| {
        pair.app
            .read_with(cx, |app, _| !app.issues.reads.is_shown())
    });
    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.forges.reading(), "the studio hasn't answered");
        assert!(!app.issues.forges.loading(), "and nothing waits on it");
    });
    drop(release);
}

#[gpui::test]
fn a_github_source_asks_no_tracker_and_only_github(cx: &mut TestAppContext) {
    let held = list(vec![row(github("acme/api", 1, 1), "node-1")]);
    let own = daemon(held, api("-"), done());
    let pair = pair(cx, own, daemon(list(Vec::new()), api("-"), done()));
    pair.list(1, cx);
    pair.app.update(cx, |app, cx| {
        app.set_issues_origin(IssueOrigin::Forge(Forge::Github), cx);
        app.set_issues_search("flaky", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    wait_until(cx, |cx| {
        pair.app.read_with(cx, |app, _| !app.issues.searching)
    });
    assert_eq!(asked(&pair.own, "linear_search"), [] as [Value; 0]);
    let search = &asked(&pair.own, "search_forge_issues")[0];
    assert_eq!(search["forge"], "github");
    assert_eq!(
        asked(&pair.studio, "search_forge_issues"),
        [] as [Value; 0],
        "it lists no GitHub repository"
    );

    let api_repository = ContainerId::from("github.com/acme/api".to_owned());
    pair.app.update(cx, |app, cx| {
        app.set_issues_container(Some(IssueContainerPick::Repository(api_repository)), cx);
    });
    wait_until(cx, |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        asked(&pair.own, "search_forge_issues").len() > 1
    });
    let again = &asked(&pair.own, "search_forge_issues")[1];
    assert_eq!(again["repository"], "github.com/acme/api");
}

#[gpui::test]
fn a_project_with_a_forge_needs_no_account(cx: &mut TestAppContext) {
    let pair = pair(
        cx,
        daemon(list(Vec::new()), api("-"), done()),
        daemon(list(Vec::new()), api("-"), done()),
    );
    pair.app
        .read_with(cx, |app, _| assert!(!app.has_issue_sources()));
    let mut project = crate::model::workspaces::testing::project(101, "r");
    project.forge = Some(ForgeInfo {
        forge: Forge::Github,
        host: "github.com".to_owned(),
        path: "acme/api".to_owned(),
        web_url: "https://github.com/acme/api".to_owned(),
        capabilities: ForgeCapabilities::default(),
    });
    pair.studio_says(WorkspacesEvent::ProjectChanged(project), cx);
    pair.app.read_with(cx, |app, _| {
        assert!(app.has_issue_sources());
    });
    assert_eq!(api("Old").row.issue.state, IssueState::Open);
}

#[gpui::test]
fn a_saved_filter_waits_for_a_machine_still_connecting(cx: &mut TestAppContext) {
    let pair = pair(
        cx,
        daemon(list(Vec::new()), api("-"), done()),
        daemon(list(Vec::new()), api("-"), done()),
    );
    pair.studio_says(WorkspacesEvent::Disconnected, cx);
    pair.app.update(cx, |app, cx| {
        app.restore_issues_filters(
            IssuesSaved {
                forge: Some(Forge::Github),
                ..IssuesSaved::default()
            },
            cx,
        );
        app.refresh_issues(cx);
    });
    wait_until(cx, |cx| {
        pair.app
            .read_with(cx, |app, _| !app.issues.forges.reading())
    });
    pair.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.forge_filter, Some(Forge::Github));
    });
}
