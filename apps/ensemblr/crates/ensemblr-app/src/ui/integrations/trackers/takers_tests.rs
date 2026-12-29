//! New Workspace's repository chooser with two Environments, each asked for
//! the Projects of its own that take the issue.

use std::time::Duration;

use ensemblr_client::Client;
use ensemblr_client::integrations::ForgeIssueRow;
use ensemblr_core::integrations::{TrackerIssue, TrackerKey};
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{App, AppContext as _, Entity, TestAppContext, VisualTestContext, Window};
use gpui_component::WindowExt as _;
use serde_json::{Value, json};
use tokio::runtime::{Handle, Runtime};
use tokio::time::Instant;

use super::{choose_forge_issue, choose_issue};
use crate::model::workspaces::testing::project_id;
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, PATIENCE, done, gate, overview, wait_until_window};
use crate::ui::create_from::testing::long_backlog;

/// The limit the paused clock runs to: past any the app ships with.
const LONG_LIMIT: Duration = Duration::from_hours(1);

/// The answer that `projects` take the issue.
fn taken_by(projects: &[ProjectId]) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "issue_takers", "projects": projects}})
}

/// The answer of a daemon that can't say.
fn refused() -> Value {
    json!({"err": {"code": "unsupported"}})
}

/// A daemon signed in to the issue's Linear organization that answers which
/// Projects take an issue with `answer`.
fn saying(answer: Value) -> FakeDaemon {
    signed_in(overview(&[(1, "org-acme")], &[]), answer)
}

/// A daemon with the accounts of `accounts` that answers which Projects take an
/// issue with `answer`.
fn signed_in(accounts: Value, answer: Value) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["integrations"].as_str() {
        Some("issue_takers") => answer.clone(),
        Some("overview") => accounts.clone(),
        _ => done(),
    })
}

/// [`ask_for`] the first issue of the Linear Backlog, at the tests' patience.
fn ask<'a>(
    here: &FakeDaemon,
    there: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (&'a mut VisualTestContext, Runtime) {
    ask_for(&long_backlog()[0], here, there, cx)
}

/// [`ask_through`] clients of `here` and `there` for `issue`, at the tests'
/// patience. Returns the window and the runtime the clients need.
fn ask_for<'a>(
    issue: &TrackerIssue,
    here: &FakeDaemon,
    there: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (&'a mut VisualTestContext, Runtime) {
    let runtime = crate::runtime::start().expect("the runtime starts");
    let clients = [here, there].map(|fake| client(runtime.handle(), fake));
    let window = ask_through(runtime.handle(), clients, issue, PATIENCE, cx);
    (window, runtime)
}

/// A client of `fake` on the runtime of `handle`.
fn client(handle: &Handle, fake: &FakeDaemon) -> Client {
    handle
        .block_on(Client::connect(fake.socket(), "takers tests"))
        .expect("the fake answers")
}

/// Asks for a Workspace of `issue` in a window of `cx`, with this Machine
/// reached through the first of `clients` and Studio through the second, on the
/// runtime of `handle` and each within `limit`, and waits for the chooser or the
/// word that replaces it. Returns the window, drawn.
fn ask_through<'a>(
    handle: &Handle,
    clients: [Client; 2],
    issue: &TrackerIssue,
    limit: Duration,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    let ask = |app: &Entity<AppState>, window: &mut Window, cx: &mut App| {
        choose_issue(app, issue, window, cx);
    };
    asked_through(handle, clients, ask, limit, cx)
}

/// [`ask_through`], with `ask` saying how the Workspace is asked for.
fn asked_through<'a>(
    handle: &Handle,
    clients: [Client; 2],
    ask: impl FnOnce(&Entity<AppState>, &mut Window, &mut App),
    limit: Duration,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let io = crate::runtime::Io::new(handle.clone());
    let [here, there] = clients;
    let env = |n| EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
    let mut state = AppState::two_environments()
        .with_io(&io)
        .with_environment_client(env(1), here)
        .with_environment_client(env(2), there);
    state.limits.issue_takers = limit;
    let app = cx.new(|_| state);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.update(|window, cx| ask(&app, window, cx));
    wait_until_window(window, |window| {
        window.update(|window, cx| {
            window.has_active_dialog(cx) || !window.notifications(cx).is_empty()
        })
    });
    for _ in 0..2 {
        window.update(|window, cx| window.draw(cx).clear(cx));
    }
    window
}

/// Runs a runtime of one thread, the only kind whose clock can be paused, until
/// the sender this returns with its handle is dropped.
fn pausable() -> (tokio::sync::oneshot::Sender<()>, Handle) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("the runtime starts");
    let handle = runtime.handle().clone();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || runtime.block_on(stopped));
    (stop, handle)
}

/// The Projects among the two Environments' whose rows `window` shows.
fn offered(window: &mut VisualTestContext) -> Vec<ProjectId> {
    [1, 101, 102]
        .map(project_id)
        .into_iter()
        .filter(|id| {
            let row = format!("choose-repository-{id}").leak();
            window.debug_bounds(row).is_some()
        })
        .collect()
}

/// Whether `window` has a dialog open.
fn has_dialog(window: &mut VisualTestContext) -> bool {
    window.update(gpui_component::WindowExt::has_active_dialog)
}

#[gpui::test]
fn a_repository_only_another_machine_takes_the_issue_with_is_offered(cx: &mut TestAppContext) {
    let (here, there) = (saying(taken_by(&[])), saying(taken_by(&[project_id(102)])));
    let (window, _runtime) = ask(&here, &there, cx);
    assert_eq!(offered(window), [project_id(102)]);
}

#[gpui::test]
fn both_machines_repositories_are_offered_each_once(cx: &mut TestAppContext) {
    let here = saying(taken_by(&[project_id(1)]));
    let there = saying(taken_by(&[project_id(101), project_id(102)]));
    let (window, _runtime) = ask(&here, &there, cx);
    assert_eq!(offered(window), [project_id(1), project_id(102)]);
}

#[gpui::test]
fn a_clone_there_that_takes_the_issue_is_offered_in_place_of_the_one_here(cx: &mut TestAppContext) {
    let (here, there) = (saying(taken_by(&[])), saying(taken_by(&[project_id(101)])));
    let (window, _runtime) = ask(&here, &there, cx);
    assert_eq!(offered(window), [project_id(101)]);
}

#[gpui::test]
fn an_issue_no_machine_takes_opens_no_chooser(cx: &mut TestAppContext) {
    let (here, there) = (saying(taken_by(&[])), saying(taken_by(&[])));
    let (window, _runtime) = ask(&here, &there, cx);
    assert!(!has_dialog(window));
}

#[gpui::test]
fn a_machine_that_cannot_say_leaves_the_others_answer(cx: &mut TestAppContext) {
    let (here, there) = (saying(refused()), saying(taken_by(&[project_id(102)])));
    let (window, _runtime) = ask(&here, &there, cx);
    assert_eq!(offered(window), [project_id(102)]);
}

/// One that takes too long counts as one that can't say, which
/// [`a_machine_that_cannot_say_leaves_the_others_answer`] covers; here neither
/// ever answers, so nothing but the limit ends the wait. A paused clock jumps to
/// the next deadline, so where it stands afterwards is the limit that was kept.
/// It would jump to the first Machine's before the second was asked, so a
/// blocking task, which holds a paused clock still, runs until both were.
#[gpui::test]
fn machines_that_never_answer_are_given_up_on(cx: &mut TestAppContext) {
    let [here, there] = [(), ()].map(|()| {
        let (release, hold) = gate();
        let (heard, asked) = std::sync::mpsc::channel();
        let daemon = FakeDaemon::start(move |_| {
            let _nobody_waits = heard.send(());
            hold();
            done()
        });
        (release, daemon, asked)
    });
    let (_stop, handle) = pausable();
    let clients = [&here.1, &there.1].map(|fake| client(&handle, fake));
    let both_asked = [here.2, there.2];
    let began = handle.block_on(async {
        tokio::task::spawn_blocking(move || {
            for asked in both_asked {
                asked.recv_timeout(PATIENCE).expect("the Machine is asked");
            }
        });
        tokio::time::pause();
        Instant::now()
    });
    let window = ask_through(&handle, clients, &long_backlog()[0], LONG_LIMIT, cx);
    assert!(!has_dialog(window));
    let waited = handle.block_on(async move { began.elapsed() });
    assert_eq!(waited.as_secs(), LONG_LIMIT.as_secs());
    drop([here.0, there.0]);
}

/// Both Machines have a clone the links take the issue for, but only Studio has
/// an account that reads it, so only there a Workspace can be made.
#[gpui::test]
fn a_clone_whose_machine_is_signed_out_of_the_issues_account_is_not_offered(
    cx: &mut TestAppContext,
) {
    let issue = &crate::ui::snapshots::issues_view::kaneo_fixture(false).issues[0];
    let elsewhere = || overview(&[(1, "org-acme")], &[(2, "org-other")]);
    let here = signed_in(elsewhere(), taken_by(&[project_id(1)]));
    let there = signed_in(
        overview(&[], &[(3, "org-acme")]),
        taken_by(&[project_id(101)]),
    );
    let (window, _runtime) = ask_for(issue, &here, &there, cx);
    assert_eq!(offered(window), [project_id(101)]);
}

/// Both Machines hold an account of the issue's organization, but the instance
/// this one's is on refuses every read, so its clone gives way to Studio's.
#[gpui::test]
fn a_clone_whose_account_is_refused_gives_way_to_the_other_machines(cx: &mut TestAppContext) {
    let issue = &crate::ui::snapshots::issues_view::kaneo_fixture(false).issues[0];
    let mut refused = overview(&[], &[(2, "org-acme")]);
    refused["ok"]["info"]["kaneo"][0]["state"] = json!({"state": "spec_refused"});
    let here = signed_in(refused, taken_by(&[project_id(1)]));
    let there = signed_in(
        overview(&[], &[(3, "org-acme")]),
        taken_by(&[project_id(101)]),
    );
    let (window, _runtime) = ask_for(issue, &here, &there, cx);
    assert_eq!(offered(window), [project_id(101)]);
}

#[gpui::test]
fn machines_that_all_fail_say_so_and_open_no_chooser(cx: &mut TestAppContext) {
    let (here, there) = (saying(refused()), saying(refused()));
    let (window, _runtime) = ask(&here, &there, cx);
    assert!(!has_dialog(window));
}

/// A GitHub row of the Issues view for `#42` of `octocat/demo`, taken by
/// `takers` as the Machine that listed it said.
fn forge_row(takers: Vec<ProjectId>) -> ForgeIssueRow {
    let listed = long_backlog()[0].clone();
    ForgeIssueRow {
        issue: TrackerIssue {
            key: TrackerKey::Github {
                repo: "octocat/demo".to_owned(),
                number: 42,
            },
            identifier: "#42".to_owned(),
            url: "https://github.com/octocat/demo/issues/42".to_owned(),
            account: None,
            takers,
            ..listed
        },
        id: Some("I_42".to_owned()),
    }
}

/// Asks through [`choose_issue`] or, with `id`, [`choose_forge_issue`] for
/// `issue`, which Workspace 5's batch holds as `held`, on `pages`; returns the
/// Workspace selected and whether a dialog opened.
fn chosen_while_held(
    issue: &TrackerIssue,
    id: Option<&str>,
    held: TrackerKey,
    pages: Vec<ensemblr_client::IssuePage>,
    cx: &mut TestAppContext,
) -> (Option<ensemblr_core::WorkspaceId>, bool) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
    });
    let mut batch = crate::model::workspaces::testing::workspace(5, 1, "warm-otter");
    batch.pickup = Some(ensemblr_client::WorkspacePickup {
        automation: "implement".parse().expect("a name"),
        issues: vec![held],
        pages,
        released: false,
    });
    let app = cx.new(|_| AppState::two_environments());
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.update(|window, cx| {
        app.update(cx, |app, cx| {
            let event = ensemblr_client::WorkspacesEvent::WorkspaceChanged(batch);
            app.receive(crate::state::app::Feed::Event(event), cx);
        });
        match id {
            Some(id) => {
                let row = ForgeIssueRow {
                    issue: issue.clone(),
                    id: Some(id.to_owned()),
                };
                choose_forge_issue(&app, &row, window, cx);
            }
            None => choose_issue(&app, issue, window, cx),
        }
    });
    window.run_until_parked();
    let selected = window.update(|_, cx| app.read(cx).selected());
    (selected, has_dialog(window))
}

#[gpui::test]
fn an_issue_a_batch_holds_shows_its_workspace_and_no_chooser(cx: &mut TestAppContext) {
    let held = Some(crate::model::workspaces::testing::workspace_id(5));
    let kaneo = &crate::ui::snapshots::issues_view::kaneo_fixture(false).issues[0];
    assert_eq!(
        chosen_while_held(kaneo, None, kaneo.key.clone(), Vec::new(), cx),
        (held, false)
    );

    let forge = forge_row(vec![project_id(1)]).issue;
    let before = TrackerKey::Github {
        repo: "octocat/before".to_owned(),
        number: 42,
    };
    let page = ensemblr_client::IssuePage {
        url: "https://github.com/octocat/before/issues/42".to_owned(),
        id: Some("I_42".to_owned()),
    };
    assert_eq!(
        chosen_while_held(&forge, Some("I_42"), before, vec![page], cx),
        (held, false)
    );
}

/// A forge issue needs no account: the row's own takers are offered with the
/// other Machine's, and no account overview is asked for.
#[gpui::test]
fn a_forge_issue_offers_the_rows_takers_and_the_other_machines(cx: &mut TestAppContext) {
    let answers = |answer: Value| {
        FakeDaemon::start(move |request| match request["integrations"].as_str() {
            Some("issue_takers") => answer.clone(),
            _ => done(),
        })
    };
    let (here, there) = (answers(refused()), answers(taken_by(&[project_id(102)])));
    let runtime = crate::runtime::start().expect("the runtime starts");
    let clients = [&here, &there].map(|fake| client(runtime.handle(), fake));
    let row = forge_row(vec![project_id(1)]);
    let ask = |app: &Entity<AppState>, window: &mut Window, cx: &mut App| {
        choose_forge_issue(app, &row, window, cx);
    };
    let window = asked_through(runtime.handle(), clients, ask, PATIENCE, cx);
    assert_eq!(offered(window), [project_id(1), project_id(102)]);
    assert!(
        here.requests("integrations")
            .iter()
            .all(|request| request["integrations"] != "overview")
    );
}
