//! New Workspace's repository chooser with two Environments, each asked for
//! the Projects of its own that take the issue.

use ensemblr_client::Client;
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{AppContext as _, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::{Value, json};

use super::choose_issue;
use crate::model::workspaces::testing::project_id;
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, gate, wait_until_window};
use crate::ui::create_from::testing::long_backlog;

/// The answer that `projects` take the issue.
fn taken_by(projects: &[ProjectId]) -> Value {
    json!({"ok": {"type": "integrations", "integrations": "issue_takers", "projects": projects}})
}

/// The answer of a daemon that can't say.
fn refused() -> Value {
    json!({"err": {"code": "unsupported"}})
}

/// A daemon that answers which Projects take an issue with `answer`.
fn saying(answer: Value) -> FakeDaemon {
    FakeDaemon::start(move |request| {
        if request["integrations"] == "issue_takers" {
            answer.clone()
        } else {
            done()
        }
    })
}

/// Asks for a Workspace of an issue in a window of `cx`, with this Machine
/// reached through `here` and Studio through `there`, and waits for the chooser
/// or the word that replaces it. Returns the window, drawn, and the runtime the
/// clients need.
fn ask<'a>(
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
    let state = AppState::two_environments()
        .with_io(&io)
        .with_environment_client(env(1), client(here))
        .with_environment_client(env(2), client(there));
    let app = cx.new(|_| state);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let issue = long_backlog().remove(0);
    window.update(|window, cx| choose_issue(&app, &issue, window, cx));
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

#[gpui::test]
fn a_machine_that_never_answers_leaves_the_others_answer(cx: &mut TestAppContext) {
    let here = saying(taken_by(&[project_id(1)]));
    let (release, hold) = gate();
    let there = FakeDaemon::start(move |request| {
        if request["integrations"] == "issue_takers" {
            hold();
        }
        done()
    });
    let (window, _runtime) = ask(&here, &there, cx);
    assert_eq!(offered(window), [project_id(1)]);
    drop(release);
}

#[gpui::test]
fn machines_that_all_fail_say_so_and_open_no_chooser(cx: &mut TestAppContext) {
    let (here, there) = (saying(refused()), saying(refused()));
    let (window, _runtime) = ask(&here, &there, cx);
    assert!(!has_dialog(window));
}
