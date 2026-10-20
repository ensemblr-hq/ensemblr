//! Answering a permission prompt with "Allow for the rest of this Task", and
//! picking an Approval mode: Never ask asks first (ADR 0084).

use concierge_client::PermissionAnswer;
use concierge_core::ApprovalMode;
use gpui::TestAppContext;
use serde_json::{Value, json};

use super::connected;
use crate::model::approval::USE_NEVER_ASK;
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

fn daemon() -> FakeDaemon {
    FakeDaemon::start(|request: &Value| match request["type"].as_str() {
        Some("answer_permission" | "set_approval_mode") => done(),
        _ => refused("unsupported", "not in this test"),
    })
}

#[gpui::test]
fn allow_for_the_rest_of_this_task_goes_to_the_daemon_as_that_answer(cx: &mut TestAppContext) {
    let fake = daemon();
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| {
        model.answer_with("r1".to_owned(), PermissionAnswer::AllowForTask, cx);
    });
    wait_until(cx, |_| !fake.requests("answer_permission").is_empty());

    let sent = fake.requests("answer_permission");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["request"], json!("r1"));
    assert_eq!(sent[0]["answer"]["answer"], json!("allow_for_task"));
    model.read_with(cx, |model, _| assert!(model.is_answering("r1")));
}

#[gpui::test]
fn plain_allow_and_deny_still_send_their_own_answers(cx: &mut TestAppContext) {
    let fake = daemon();
    let (model, _runtime) = connected(&fake, cx);

    model.update(cx, |model, cx| model.answer("r1".to_owned(), true, cx));
    model.update(cx, |model, cx| model.answer("r2".to_owned(), false, cx));
    wait_until(cx, |_| fake.requests("answer_permission").len() == 2);

    let mut answers: Vec<(Value, Value)> = fake
        .requests("answer_permission")
        .iter()
        .map(|request| {
            let answer = request["answer"]["answer"].clone();
            (request["request"].clone(), answer)
        })
        .collect();
    // Each answer is a request of its own, so they can arrive in either order.
    answers.sort_by(|(a, _), (b, _)| a.as_str().cmp(&b.as_str()));
    assert_eq!(
        answers,
        [(json!("r1"), json!("allow")), (json!("r2"), json!("deny"))]
    );
}

#[gpui::test]
fn picking_never_ask_asks_first_and_sets_nothing_until_confirmed(cx: &mut TestAppContext) {
    let fake = daemon();
    let (model, _runtime) = connected(&fake, cx);

    let asked = model.update(cx, |model, cx| {
        model.pick_approval_mode(ApprovalMode::NeverAsk, cx)
    });

    assert_eq!(asked.unwrap().confirm, USE_NEVER_ASK);
    cx.run_until_parked();
    assert_eq!(fake.requests("set_approval_mode").len(), 0);

    // The view calls this when the user says "Use Never ask".
    model.update(cx, |model, cx| {
        model.set_approval_mode(ApprovalMode::NeverAsk, cx);
    });
    wait_until(cx, |_| !fake.requests("set_approval_mode").is_empty());
    assert_eq!(
        fake.requests("set_approval_mode"),
        [json!({"type": "set_approval_mode", "task": super::TASK, "approval_mode": "never_ask"})]
    );
}

#[gpui::test]
fn picking_auto_goes_ahead_without_a_question(cx: &mut TestAppContext) {
    let fake = daemon();
    let (model, _runtime) = connected(&fake, cx);

    let asked = model.update(cx, |model, cx| {
        model.pick_approval_mode(ApprovalMode::Auto, cx)
    });

    assert_eq!(asked, None);
    wait_until(cx, |_| !fake.requests("set_approval_mode").is_empty());
}
