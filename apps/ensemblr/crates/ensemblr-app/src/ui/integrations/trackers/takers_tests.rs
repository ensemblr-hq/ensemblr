//! New Workspace's repository chooser with two Environments, each asked for
//! the Projects of its own that take the issue.

use std::time::Duration;

use ensemblr_client::Client;
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{AppContext as _, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::{Value, json};

use super::choose_issue;
use crate::model::workspaces::testing::project_id;
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, PATIENCE, done, gate, overview, wait_until_window};
use crate::ui::create_from::testing::long_backlog;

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
) -> (&'a mut VisualTestContext, tokio::runtime::Runtime) {
    ask_for(&long_backlog()[0], PATIENCE, here, there, cx)
}

/// Asks for a Workspace of `issue` in a window of `cx`, with this Machine
/// reached through `here` and Studio through `there`, each within `limit`, and
/// waits for the chooser or the word that replaces it. Returns the window,
/// drawn, and the runtime the clients need.
fn ask_for<'a>(
    issue: &TrackerIssue,
    limit: Duration,
    here: &FakeDaemon,
    there: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (&'a mut VisualTestContext, tokio::runtime::Runtime) {
    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let client = |fake: &FakeDaemon| {
        runtime
            .block_on(Client::connect(fake.socket(), "takers tests"))
            .expect("the fake answers")
    };
    let env = |n| EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
    let mut state = AppState::two_environments()
        .with_io(&io)
        .with_environment_client(env(1), client(here))
        .with_environment_client(env(2), client(there));
    state.limits.issue_takers = limit;
    let app = cx.new(|_| state);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.update(|window, cx| choose_issue(&app, issue, window, cx));
    wait_until_window(window, |window| {
        window.update(|window, cx| {
            window.has_active_dialog(cx) || !window.notifications(cx).is_empty()
        })
    });
    for _ in 0..2 {
        window.update(|window, cx| window.draw(cx).clear(cx));
    }
    (window, runtime)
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
/// ever answers, so nothing but the limit ends the wait.
#[gpui::test]
fn machines_that_never_answer_are_given_up_on(cx: &mut TestAppContext) {
    let (releases, daemons): (Vec<_>, Vec<_>) = [(), ()]
        .map(|()| {
            let (release, hold) = gate();
            let daemon = FakeDaemon::start(move |_| {
                hold();
                done()
            });
            (release, daemon)
        })
        .into_iter()
        .unzip();
    let issue = &long_backlog()[0];
    let (window, _runtime) = ask_for(issue, Duration::ZERO, &daemons[0], &daemons[1], cx);
    assert!(!has_dialog(window));
    drop(releases);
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
    let (window, _runtime) = ask_for(issue, PATIENCE, &here, &there, cx);
    assert_eq!(offered(window), [project_id(101)]);
}

#[gpui::test]
fn machines_that_all_fail_say_so_and_open_no_chooser(cx: &mut TestAppContext) {
    let (here, there) = (saying(refused()), saying(refused()));
    let (window, _runtime) = ask(&here, &there, cx);
    assert!(!has_dialog(window));
}
