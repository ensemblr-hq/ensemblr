//! The Questions' seam in Ensemblr: what the card sends goes to the daemon
//! that holds the Session.

use gpui::{AppContext as _, Focusable as _, TestAppContext};

use super::card;
use crate::state::app::tests::{remote, remote_session};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::fake_daemon::wait_until;
use crate::ui::snapshots::chat::fixtures;

#[gpui::test]
fn an_answer_reaches_the_environment_that_holds_the_session(cx: &mut TestAppContext) {
    let remote = remote(cx);
    cx.update(gpui_component::init);
    let (rows, detail) = fixtures::questions(false);
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(remote_session(), rows, Vec::new(), Some(detail)));
    let app = remote.app.clone();
    let mut made = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let questions = card(&app, &timeline, window, cx);
        made = Some(questions.clone());
        gpui_component::Root::new(questions, window, cx)
    });
    let questions = made.expect("the window built the card");
    window.update(|window, cx| window.focus(&questions.focus_handle(cx), cx));
    window.run_until_parked();

    window.simulate_keystrokes("2 enter");

    wait_until(window, |_| {
        !remote.other.requests("answer_question").is_empty()
    });
    assert!(
        remote.own.requests("answer_question").is_empty(),
        "the own daemon knows no Session of another Environment"
    );
}
