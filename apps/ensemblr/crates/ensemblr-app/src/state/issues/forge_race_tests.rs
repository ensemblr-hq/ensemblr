//! Answers that arrive late, or for another issue or sign-in, against two fake
//! daemons whose answers change as a test goes on.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use ensemblr_client::integrations::{
    ForgeIssueDetail, ForgeIssueField, ForgeIssueList, ForgeIssueOutcome, ForgeIssueRefusal,
    IntegrationsFailure, IssuePatch, SourceProblem,
};
use ensemblr_client::{Failure, WorkspacesEvent};
use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::integrations::IssueState;
use gpui::TestAppContext;
use serde_json::{Value, json};

use super::forge_tests::{PAGE, Pair, api, asked, found, listed, one, pair, saved};
use crate::model::View;
use crate::model::issues::IssueTarget;
use crate::model::issues::forge_open::{Block, ForgeRef};
use crate::model::issues::forge_tests::{github, list, row};
use crate::model::workspaces::testing::{project_id, workspace_id};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, gate, wait_until};
use crate::strings::integrations::forge_issues as words;

/// What a fake Machine answers.
pub(super) struct Says {
    pub(super) list: Value,
    pub(super) found: Value,
    pub(super) one: Value,
    pub(super) updated: Value,
    /// The kind of request whose answers wait for the test.
    pub(super) held: Option<&'static str>,
}

/// A fake Machine whose answers the test changes, and lets go one at a time.
pub(super) struct Machine {
    says: Arc<Mutex<Says>>,
    release: Sender<()>,
}

impl Machine {
    /// Changes what it answers.
    pub(super) fn now(&self, change: impl FnOnce(&mut Says)) {
        change(&mut self.says.lock().expect("no test poisons it"));
    }

    /// Lets one held answer go.
    pub(super) fn release(&self) {
        self.release.send(()).expect("the fake waits");
    }
}

/// A fake daemon listing `rows` and reading `held`, and its script. An answer
/// is taken when its request arrives, so one held back answers as of then.
pub(super) fn scripted(rows: &ForgeIssueList, held: &ForgeIssueDetail) -> (FakeDaemon, Machine) {
    scripted_by(FakeDaemon::concurrent, rows, held)
}

/// [`scripted`], answering in the order asked, so whatever it answers after a
/// held answer is let go reaches the app after that answer.
pub(super) fn in_turn(rows: &ForgeIssueList, held: &ForgeIssueDetail) -> (FakeDaemon, Machine) {
    scripted_by(FakeDaemon::start, rows, held)
}

/// What a fake daemon answers each request with.
type Respond = Box<dyn Fn(&Value) -> Value + Send + Sync>;

/// [`scripted`], on the fake daemon `start` makes.
fn scripted_by(
    start: fn(Respond) -> FakeDaemon,
    rows: &ForgeIssueList,
    held: &ForgeIssueDetail,
) -> (FakeDaemon, Machine) {
    let says = Arc::new(Mutex::new(Says {
        list: listed(rows),
        found: found(&ForgeIssueList::default()),
        one: one(held),
        updated: saved(&ForgeIssueOutcome::Saved, held),
        held: None,
    }));
    let (release, wait) = gate();
    let script = Arc::clone(&says);
    let fake = start(Box::new(move |request| {
        let kind = request["integrations"].as_str().unwrap_or_default();
        let (answer, held) = {
            let says = script.lock().expect("no test poisons it");
            let answer = match kind {
                "forge_issues" => says.list.clone(),
                "search_forge_issues" => says.found.clone(),
                "forge_issue" => says.one.clone(),
                "update_forge_issue" => says.updated.clone(),
                _ => done(),
            };
            (answer, says.held == Some(kind))
        };
        if held {
            wait();
        }
        answer
    }));
    (fake, Machine { says, release })
}

/// A pair whose own daemon is scripted and whose other one has nothing.
pub(super) fn own_only(
    cx: &mut TestAppContext,
    rows: &ForgeIssueList,
    held: &ForgeIssueDetail,
) -> (Pair, Machine) {
    let (own, machine) = scripted(rows, held);
    let (studio, _other) = scripted(&ForgeIssueList::default(), held);
    (pair(cx, own, studio), machine)
}

/// The list of the one issue `held`.
pub(super) fn of(held: &ForgeIssueDetail) -> ForgeIssueList {
    list(vec![row(
        held.row.issue.clone(),
        held.row.id.as_deref().expect("an id"),
    )])
}

/// `held` as the signed-in user `viewer` reads it.
pub(super) fn read_as(viewer: &str, mut held: ForgeIssueDetail) -> ForgeIssueDetail {
    held.row.issue.viewer = Some(viewer.to_owned());
    held.detail.issue.viewer = Some(viewer.to_owned());
    held
}

/// The list of `held`, its repository read as `viewer`.
pub(super) fn listed_as(viewer: &str, held: &ForgeIssueDetail) -> ForgeIssueList {
    let mut rows = of(&read_as(viewer, held.clone()));
    for repository in &mut rows.repositories {
        repository.viewer = Some(viewer.to_owned());
    }
    rows
}

/// The daemon's refusal `refusal`.
pub(super) fn refused(refusal: ForgeIssueRefusal) -> Value {
    let failure = Failure::Integrations(IntegrationsFailure::ForgeIssue { refusal });
    json!({"err": serde_json::to_value(failure).expect("it writes")})
}

/// The issue of `PAGE` with the forge's `id`.
pub(super) fn page(id: &str) -> ForgeRef {
    ForgeRef {
        url: PAGE.to_owned(),
        id: Some(id.to_owned()),
    }
}

/// The page `url` as a link without the forge's id names it.
pub(super) fn linked(url: &str) -> ForgeRef {
    ForgeRef {
        url: url.to_owned(),
        id: None,
    }
}

/// The editor's patch with `title`.
pub(super) fn retitle(title: &str) -> IssuePatch {
    IssuePatch {
        title: Some(title.to_owned()),
        ..IssuePatch::default()
    }
}

/// Waits until `held` holds of the app.
pub(super) fn until(pair: &Pair, cx: &mut TestAppContext, held: impl Fn(&AppState) -> bool) {
    wait_until(cx, |cx| pair.app.read_with(cx, |app, _| held(app)));
}

/// Waits until `fake` has had `count` requests of `kind`.
pub(super) fn had(fake: &FakeDaemon, kind: &str, count: usize, cx: &mut TestAppContext) {
    wait_until(cx, |_| asked(fake, kind).len() >= count);
}

/// The title the pane shows.
pub(super) fn title(pair: &Pair, cx: &mut TestAppContext) -> Option<String> {
    pair.app.read_with(cx, |app, _| {
        app.issues
            .detail
            .as_ref()
            .map(|held| held.issue.title.clone())
    })
}

/// Why the open issue can't be written.
pub(super) fn block(app: &AppState) -> Option<&Block> {
    app.issues.forge_open.as_ref()?.block.as_ref()
}

/// Drops the other Machine and brings it back.
fn reconnect(pair: &Pair, cx: &mut TestAppContext) {
    pair.studio_says(WorkspacesEvent::Disconnected, cx);
    pair.studio_says(
        WorkspacesEvent::Resubscribed {
            projects: Vec::new(),
            workspaces: Vec::new(),
            sessions: Vec::new(),
            harnesses: Vec::new(),
        },
        cx,
    );
}

/// A pair whose other Machine lists and reads `held`, its editor open there.
pub(super) fn editing_on_the_studio(
    cx: &mut TestAppContext,
    held: &ForgeIssueDetail,
) -> (Pair, Machine) {
    let (own, _mine) = scripted(&ForgeIssueList::default(), held);
    let (studio, machine) = scripted(&of(held), held);
    let pair = pair(cx, own, studio);
    pair.list(1, cx);
    pair.open(cx);
    pair.app.update(cx, |app, cx| app.edit_linear(true, cx));
    (pair, machine)
}

#[gpui::test]
fn a_replacement_at_the_same_address_blocks_the_draft_and_is_never_written(
    cx: &mut TestAppContext,
) {
    let held = api("Old");
    let (pair, studio) = editing_on_the_studio(cx, &held);
    let mut replacement = api("Replacement");
    replacement.row.id = Some("node-2".to_owned());
    studio.now(|says| says.one = one(&replacement));

    reconnect(&pair, cx);
    until(&pair, cx, |app| block(app) == Some(&Block::Replaced));

    pair.app.update(cx, |app, cx| {
        assert!(app.issues.editing, "the draft stays");
        app.save_linear_issue(retitle("Mine"), cx);
        app.set_forge_issue_open(false, cx);
    });
    assert_eq!(title(&pair, cx).as_deref(), Some("Old"));
    assert_eq!(asked(&pair.studio, "update_forge_issue"), [] as [Value; 0]);
}

#[gpui::test]
fn the_same_issue_under_a_new_name_keeps_the_draft(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, studio) = editing_on_the_studio(cx, &held);
    let mut renamed = detail_of_renamed();
    renamed.row.id.clone_from(&held.row.id);
    studio.now(|says| says.one = one(&renamed));

    reconnect(&pair, cx);
    until(&pair, cx, |app| app.issues.forge_writable());

    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.editing);
        let url = app.issues.detail.as_ref().map(|d| d.issue.url.clone());
        assert_eq!(url.as_deref(), Some(renamed.row.issue.url.as_str()));
    });
}

/// `acme/api#1` once its repository was renamed `acme/api2`.
fn detail_of_renamed() -> ForgeIssueDetail {
    let mut held = api("Old");
    for issue in [&mut held.row.issue, &mut held.detail.issue] {
        *issue = github("acme/api2", 1, 1);
        issue.title = "Old".to_owned();
    }
    held
}

#[gpui::test]
fn the_rows_id_decides_which_issue_a_shared_address_opens(cx: &mut TestAppContext) {
    let newer = {
        let mut held = api("Newer");
        held.row.id = Some("node-2".to_owned());
        held
    };
    let rows = list(vec![
        row(api("Older").row.issue, "node-1"),
        row(newer.row.issue.clone(), "node-2"),
    ]);
    let (pair, _own) = own_only(cx, &rows, &newer);
    pair.list(2, cx);

    pair.app
        .update(cx, |app, cx| app.open_forge_issue(page("node-1"), cx));
    until(&pair, cx, |app| app.issues.failure.is_some());
    pair.app.read_with(cx, |app, _| {
        assert_eq!(app.issues.failure.as_deref(), Some(words::REPLACED.get()));
        assert!(app.issues.detail.is_none());
    });

    pair.app
        .update(cx, |app, cx| app.open_forge_issue(page("node-2"), cx));
    until(&pair, cx, |app| app.issues.detail.is_some());
    assert_eq!(title(&pair, cx).as_deref(), Some("Newer"));
}

#[gpui::test]
fn a_switch_of_sign_in_blocks_the_draft_until_the_first_user_is_back(cx: &mut TestAppContext) {
    let held = read_as("mia", api("Old"));
    let (pair, studio) = editing_on_the_studio(cx, &held);
    studio.now(|says| says.one = one(&read_as("bo", api("Bo's"))));

    reconnect(&pair, cx);
    until(&pair, cx, |app| {
        matches!(block(app), Some(Block::SignIn(_)))
    });
    pair.app
        .update(cx, |app, cx| app.save_linear_issue(retitle("Mine"), cx));
    assert_eq!(title(&pair, cx).as_deref(), Some("Old"));
    assert_eq!(asked(&pair.studio, "update_forge_issue"), [] as [Value; 0]);

    studio.now(|says| says.one = one(&held));
    pair.app.update(cx, AppState::refresh_open_forge_issue);
    until(&pair, cx, |app| app.issues.forge_writable());
    pair.app
        .update(cx, |app, cx| app.save_linear_issue(retitle("Mine"), cx));
    had(&pair.studio, "update_forge_issue", 1, cx);
    assert_eq!(
        asked(&pair.studio, "update_forge_issue")[0]["viewer"],
        "mia"
    );
}

#[gpui::test]
fn cancel_after_a_switch_starts_over_as_the_user_signed_in_now(cx: &mut TestAppContext) {
    let held = read_as("mia", api("Old"));
    let (pair, studio) = editing_on_the_studio(cx, &held);
    studio.now(|says| says.one = one(&read_as("bo", api("Bo's"))));
    reconnect(&pair, cx);
    until(&pair, cx, |app| {
        matches!(block(app), Some(Block::SignIn(_)))
    });

    pair.app.update(cx, |app, cx| app.edit_linear(false, cx));
    until(&pair, cx, |app| app.issues.forge_writable());

    assert_eq!(title(&pair, cx).as_deref(), Some("Bo's"));
    pair.app
        .update(cx, |app, cx| app.set_forge_issue_open(false, cx));
    had(&pair.studio, "update_forge_issue", 1, cx);
    assert_eq!(asked(&pair.studio, "update_forge_issue")[0]["viewer"], "bo");
}

#[gpui::test]
fn a_detail_read_as_somebody_else_than_its_row_is_not_written(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &listed_as("mia", &held), &read_as("bo", held.clone()));
    pair.list(1, cx);
    pair.open(cx);

    pair.app.update(cx, |app, cx| {
        assert!(matches!(block(app), Some(Block::SignIn(_))));
        app.tick_forge_assignee("mia".to_owned(), true, cx);
        app.set_forge_issue_open(false, cx);
    });

    assert_eq!(asked(&pair.own, "update_forge_issue"), [] as [Value; 0]);
    drop(own);
}

#[gpui::test]
fn a_tick_refused_for_a_switched_sign_in_reads_again_and_writes_no_more(cx: &mut TestAppContext) {
    let held = read_as("mia", api("Old"));
    let (pair, own) = own_only(cx, &of(&held), &held);
    pair.list(1, cx);
    pair.open(cx);
    own.now(|says| {
        says.updated = refused(ForgeIssueRefusal::SignInChanged);
        says.one = one(&read_as("bo", api("Bo's")));
    });

    pair.app.update(cx, |app, cx| {
        app.tick_forge_assignee("mia".to_owned(), true, cx);
    });
    until(&pair, cx, |app| {
        matches!(block(app), Some(Block::SignIn(_)))
    });
    pair.app
        .update(cx, |app, cx| app.set_forge_issue_open(false, cx));

    assert_eq!(asked(&pair.own, "update_forge_issue").len(), 1);
    assert_eq!(asked(&pair.own, "update_forge_issue")[0]["viewer"], "mia");
}

/// A pair with `acme/api#1` and `#2` listed, the first open in the editor and
/// its Save held back, to answer `updated`.
fn saving(cx: &mut TestAppContext, updated: Value) -> (Pair, Machine) {
    let held = api("Old");
    let rows = list(vec![
        row(held.row.issue.clone(), "node-1"),
        row(github("acme/api", 2, 1), "node-2"),
    ]);
    let (pair, own) = own_only(cx, &rows, &held);
    pair.list(2, cx);
    pair.open(cx);
    own.now(|says| {
        says.updated = updated;
        says.held = Some("update_forge_issue");
    });
    pair.retitle("Mine", cx);
    had(&pair.own, "update_forge_issue", 1, cx);
    (pair, own)
}

/// Selects the other row, presses Back and closes the editor, as a pointer or
/// the keyboard would.
fn leave(pair: &Pair, cx: &mut TestAppContext) {
    pair.app.update(cx, |app, cx| {
        app.open_forge_issue(
            ForgeRef {
                url: github("acme/api", 2, 1).url,
                id: Some("node-2".to_owned()),
            },
            cx,
        );
        app.open_forge_issue(linked(&github("acme/api", 2, 1).url), cx);
        app.close_linear_issue(cx);
        app.edit_linear(false, cx);
    });
}

#[gpui::test]
fn a_save_in_flight_keeps_its_editor_until_the_conflict_answers(cx: &mut TestAppContext) {
    let conflict = ForgeIssueOutcome::Conflict {
        changed: vec![ForgeIssueField::Title],
    };
    let (pair, own) = saving(cx, saved(&conflict, &api("Theirs")));

    leave(&pair, cx);
    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.editing);
        assert!(app.issues.detail.is_some());
    });
    assert_eq!(asked(&pair.own, "forge_issue").len(), 1, "no other read");
    own.release();
    pair.settled(cx);

    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.editing);
        let open = app.issues.forge_open.as_ref().expect("open");
        assert_eq!(open.outcome, Some(conflict.clone()));
    });
}

#[gpui::test]
fn a_save_in_flight_keeps_the_draft_when_it_is_denied(cx: &mut TestAppContext) {
    let (pair, own) = saving(cx, refused(ForgeIssueRefusal::Denied));

    leave(&pair, cx);
    own.release();
    until(&pair, cx, |app| app.issues.failure.is_some());

    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.editing, "the draft and why it stayed");
    });
    assert_eq!(title(&pair, cx).as_deref(), Some("Old"));
}

#[gpui::test]
fn a_save_in_flight_keeps_the_draft_when_its_machine_drops(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, studio) = editing_on_the_studio(cx, &held);
    studio.now(|says| says.held = Some("update_forge_issue"));
    pair.app.update(cx, |app, cx| {
        app.linear_draft_changed();
        app.save_linear_issue(retitle("Mine"), cx);
    });
    had(&pair.studio, "update_forge_issue", 1, cx);

    pair.studio_says(WorkspacesEvent::Disconnected, cx);
    leave(&pair, cx);
    pair.app.read_with(cx, |app, _| {
        assert!(app.issues.editing);
        assert_eq!(block(app), Some(&Block::Stale));
    });
    studio.release();
}

#[gpui::test]
fn a_save_drops_a_selection_still_being_read(cx: &mut TestAppContext) {
    let held = api("Old");
    let rows = list(vec![
        row(held.row.issue.clone(), "node-1"),
        row(github("acme/api", 2, 1), "node-2"),
    ]);
    let (pair, own) = own_only(cx, &rows, &held);
    pair.list(2, cx);
    pair.open(cx);
    pair.app.update(cx, |app, cx| app.edit_linear(true, cx));
    own.now(|says| says.held = Some("forge_issue"));
    pair.app.update(cx, |app, cx| {
        app.open_forge_issue(linked(&github("acme/api", 2, 1).url), cx);
    });
    had(&pair.own, "forge_issue", 2, cx);

    pair.app.update(cx, |app, cx| {
        app.linear_draft_changed();
        app.save_linear_issue(retitle("Mine"), cx);
    });

    pair.app.read_with(cx, |app, _| {
        assert!(!app.issues.loading());
        let open = app.issues.open.as_ref().expect("highlighted");
        assert_eq!(open.identifier, PAGE);
    });
    own.release();
}

#[gpui::test]
fn a_read_sent_before_a_close_is_dropped_when_it_answers_after_it(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &of(&held), &held);
    pair.list(1, cx);
    pair.open(cx);
    own.now(|says| says.held = Some("forge_issue"));
    pair.app.update(cx, AppState::refresh_open_forge_issue);
    had(&pair.own, "forge_issue", 2, cx);

    let mut closed = api("Old");
    closed.row.issue.state = IssueState::Completed;
    closed.detail.issue.state = IssueState::Completed;
    own.now(|says| {
        says.held = None;
        says.updated = saved(&ForgeIssueOutcome::Saved, &closed);
    });
    pair.app
        .update(cx, |app, cx| app.set_forge_issue_open(false, cx));
    pair.settled(cx);
    own.release();
    own.now(|says| {
        says.list = listed(&list(vec![row(github("acme/web", 4, 1), "node-4")]));
    });
    pair.list(1, cx);

    pair.app.read_with(cx, |app, _| {
        let held = app.issues.detail.as_ref().expect("shown");
        assert_eq!(held.issue.state, IssueState::Completed);
    });
}

#[gpui::test]
fn a_close_reaches_the_list_after_another_issue_was_selected(cx: &mut TestAppContext) {
    let held = api("Old");
    let rows = list(vec![
        row(held.row.issue.clone(), "node-1"),
        row(github("acme/api", 2, 1), "node-2"),
    ]);
    let (pair, own) = own_only(cx, &rows, &held);
    pair.list(2, cx);
    pair.open(cx);
    let mut closed = api("Old");
    closed.row.issue.state = IssueState::Completed;
    closed.detail.issue.state = IssueState::Completed;
    closed.row.issue.updated_at = "2026-03-09T00:00:00Z".to_owned();
    own.now(|says| {
        says.held = Some("update_forge_issue");
        says.updated = saved(&ForgeIssueOutcome::Saved, &closed);
    });
    pair.app
        .update(cx, |app, cx| app.set_forge_issue_open(false, cx));
    had(&pair.own, "update_forge_issue", 1, cx);

    pair.app.update(cx, AppState::close_linear_issue);
    own.release();

    until(&pair, cx, |app| app.issues.forges.rows().len() == 1);
}

#[gpui::test]
fn a_workspace_on_either_machine_is_asked_for_the_rows_issue(cx: &mut TestAppContext) {
    let held = api("Old");
    let (own, _mine) = scripted(&of(&held), &held);
    let (studio, _theirs) = scripted(&of(&held), &held);
    let pair = pair(cx, own, studio);

    for project in [project_id(1), project_id(101)] {
        cx.update(|cx| {
            let takes = (project, true, Some("node-1".to_owned()));
            crate::state::trackers::create(&pair.app, &held.row.issue, takes, None, cx);
        });
    }

    for fake in [&pair.own, &pair.studio] {
        wait_until(cx, |_| !fake.requests("create_workspace").is_empty());
        let asked = &fake.requests("create_workspace")[0];
        assert_eq!(asked["source"]["id"], "node-1");
    }
}

#[gpui::test]
fn a_cold_chip_opens_in_the_view_once_read(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, _own) = own_only(cx, &of(&held), &held);

    let window = cx.add_empty_window();
    window.update(|window, cx| {
        crate::ui::chat::attachment::click(
            &pair.app,
            (workspace_id(1), AttachmentKind::GithubIssue),
            None,
            std::path::Path::new(PAGE),
            window.window_handle(),
            cx,
        );
        assert_ne!(
            pair.app.read(cx).view(),
            View::Issues,
            "not before it was read"
        );
    });
    until(&pair, cx, |app| app.issues.detail.is_some());

    pair.app.read_with(cx, |app, _| {
        assert_eq!(app.view(), View::Issues);
    });
}

#[gpui::test]
fn a_link_under_an_old_name_opens_what_the_daemon_read_for_it(cx: &mut TestAppContext) {
    let renamed = detail_of_renamed();
    let (pair, _own) = own_only(cx, &of(&renamed), &renamed);

    pair.app.update(cx, |app, cx| {
        app.reveal_target(IssueTarget::Forge(linked(PAGE)), cx);
    });
    until(&pair, cx, |app| app.issues.detail.is_some());

    pair.app.read_with(cx, |app, _| {
        let url = app.issues.detail.as_ref().map(|d| d.issue.url.clone());
        assert_eq!(url.as_deref(), Some(renamed.row.issue.url.as_str()));
    });
}

#[gpui::test]
fn a_link_no_machine_serves_opens_in_the_browser(cx: &mut TestAppContext) {
    let cases = [
        (
            "https://github.com/upstream/api/issues/3",
            ForgeIssueRefusal::UnknownRepository,
        ),
        (
            "https://github.enterprise.test/acme/api/issues/3",
            ForgeIssueRefusal::UnknownRepository,
        ),
        (
            "https://gitlab.com/acme/api/-/work_items/3",
            ForgeIssueRefusal::NotAnIssue,
        ),
    ];
    let held = api("Old");
    let (own, mine) = scripted(&ForgeIssueList::default(), &held);
    let (studio, theirs) = scripted(&ForgeIssueList::default(), &held);
    let pair = pair(cx, own, studio);

    for (url, refusal) in cases {
        for machine in [&mine, &theirs] {
            machine.now(|says| says.one = refused(refusal.clone()));
        }
        pair.app.update(cx, |app, cx| {
            app.reveal_target(IssueTarget::Forge(linked(url)), cx);
        });
        wait_until(cx, |cx| cx.opened_url().as_deref() == Some(url));
        pair.app.read_with(cx, |app, _| {
            assert_ne!(app.view(), View::Issues);
            assert_eq!(app.issues.failure, None);
        });
    }
}

#[gpui::test]
fn a_links_read_failure_and_id_mismatch_are_said(cx: &mut TestAppContext) {
    let held = api("Old");
    let (pair, own) = own_only(cx, &of(&held), &held);
    own.now(|says| {
        says.one = refused(ForgeIssueRefusal::Unread {
            problem: SourceProblem::GhNotAuthenticated,
        });
    });

    pair.app.update(cx, |app, cx| {
        app.reveal_target(IssueTarget::Forge(page("node-1")), cx);
    });
    until(&pair, cx, |app| app.issues.failure.is_some());
    pair.app.read_with(cx, |app, _| {
        assert_eq!(app.view(), View::Issues);
    });

    own.now(|says| says.one = one(&held));
    pair.app.update(cx, |app, cx| {
        app.reveal_target(IssueTarget::Forge(page("node-9")), cx);
    });
    until(&pair, cx, |app| {
        app.issues.failure.as_deref() == Some(words::REPLACED.get())
    });
    assert_eq!(cx.opened_url(), None);
}
