//! A permission request says why Concierge asks and quotes what made it ask,
//! and a delete in Auto offers "Allow for the rest of this Task"; the prompts
//! that ended are one line each in the history (ADR 0084).

use concierge_client::{Author, EntryKind, PermissionPrompt, Resolution, TaskStatus};
use concierge_core::AskReason;
use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, px, size};

use super::{attach, attach_asking, draw, entry, history, task_view};
use crate::model::timeline::Item;
use crate::state::app::NOT_CONNECTED;
use crate::state::task::TaskModel;

fn delete_prompt(allow_for_task: Option<&str>) -> PermissionPrompt {
    PermissionPrompt {
        request: "perm-1".to_owned(),
        tool: "Bash".to_owned(),
        display_name: Some("Bash".to_owned()),
        description: Some("Remove the old archive".to_owned()),
        input: "{\"command\": \"ls && rm -r 2025-archive\"}".to_owned(),
        reason: None,
        blocked_path: None,
        why: AskReason::PermanentDelete,
        trigger: Some("rm -r 2025-archive".to_owned()),
        allow_for_task: allow_for_task.map(str::to_owned),
    }
}

fn bounds(selector: &'static str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.debug_bounds(selector)
}

#[gpui::test]
fn a_prompt_says_why_it_asks_and_quotes_what_made_it_ask(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach_asking(
        &model,
        history(kept.files.path()),
        TaskStatus::AwaitingApproval,
        vec![delete_prompt(None)],
        cx,
    );
    cx.simulate_resize(size(px(1200.), px(800.)));
    draw(cx);

    let heading = bounds("permission-heading", cx).unwrap();
    let why = bounds("permission-why", cx).unwrap();
    let trigger = bounds("permission-trigger", cx).unwrap();

    // The reason comes under the heading, then the quote.
    assert!(why.top() >= heading.bottom(), "{heading:?} {why:?}");
    assert!(trigger.top() >= why.bottom(), "{why:?} {trigger:?}");
}

#[gpui::test]
fn the_third_answer_shows_only_on_a_prompt_that_offers_it(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach_asking(
        &model,
        history(kept.files.path()),
        TaskStatus::AwaitingApproval,
        vec![delete_prompt(None)],
        cx,
    );
    cx.simulate_resize(size(px(1200.), px(800.)));
    draw(cx);
    assert_eq!(bounds("allow-for-task-perm-1", cx), None);

    attach_asking(
        &model,
        history(kept.files.path()),
        TaskStatus::AwaitingApproval,
        vec![delete_prompt(Some("rm"))],
        cx,
    );
    draw(cx);
    assert!(bounds("allow-for-task-perm-1", cx).is_some());
}

#[gpui::test]
fn the_third_answer_stays_inside_a_narrow_card_and_answers_on_a_click(cx: &mut TestAppContext) {
    let (_view, model, cx, kept) = task_view(cx);
    attach_asking(
        &model,
        history(kept.files.path()),
        TaskStatus::AwaitingApproval,
        vec![delete_prompt(Some("rm"))],
        cx,
    );
    model.update(cx, TaskModel::toggle_outputs);
    cx.simulate_resize(size(px(400.), px(800.)));
    draw(cx);

    let card = bounds("permission-perm-1", cx).unwrap();
    let button = bounds("allow-for-task-perm-1", cx).unwrap();
    assert!(
        button.left() >= card.left() && button.right() <= card.right(),
        "{card:?} {button:?}"
    );

    // No daemon is here, so the answer is refused at once, which shows the
    // click reached the model.
    cx.simulate_click(button.center(), Modifiers::none());
    draw(cx);
    model.read_with(cx, |model, _| {
        assert_eq!(model.error(), Some(NOT_CONNECTED.get()));
    });
}

#[gpui::test]
fn a_prompt_that_ended_is_one_quiet_line_in_the_history(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach(
        &model,
        vec![
            entry(
                1,
                EntryKind::Message {
                    author: Author::User,
                    text: "Clean up".to_owned(),
                    attachments: Vec::new(),
                    mentions: Vec::new(),
                    sender: None,
                },
            ),
            entry(
                2,
                EntryKind::PermissionAsked {
                    call: None,
                    tool: "Bash".to_owned(),
                    why: AskReason::PermanentDelete,
                    trigger: Some("rm -r 2025-archive".to_owned()),
                    deleter: Some("rm".to_owned()),
                    resolution: Resolution::AllowedForTask,
                },
            ),
        ],
        TaskStatus::Idle,
        cx,
    );
    cx.simulate_resize(size(px(400.), px(800.)));
    draw(cx);

    let index = model
        .read_with(cx, |model, _| {
            model
                .timeline()
                .items()
                .iter()
                .position(|item| matches!(item, Item::Permission(_)))
        })
        .unwrap();
    let selector: &'static str = Box::leak(format!("permission-line-{index}").into_boxed_str());
    let line = bounds(selector, cx).unwrap();

    assert!(line.right() <= px(400.), "{line:?}");
}
