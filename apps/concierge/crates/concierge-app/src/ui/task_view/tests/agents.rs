//! Agents the Task started on other Harnesses (ADR 0326): a card says what it
//! runs on and has its own Stop, and a prompt or Questions say which agent
//! asks.

use concierge_client::{
    Author, Entry, EntryKind, PermissionPrompt, PromptAgent, Question, QuestionPrompt,
    RunningSubagent, TaskStatus, Update,
};
use concierge_core::{AskReason, Harness};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use serde_json::json;

use super::sending::connect;
use super::{attach, attach_asking, draw, entry, said, shown, task_view};
use ensemblr_ui::harness_mark::Mark;
use ensemblr_ui::parts::Asker;

use crate::model::rows::Row;
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::task_view::permission::permission_card;

/// The history of a turn that set an agent on Codex to work with the call
/// `a1`.
fn one_agent() -> Vec<Entry> {
    vec![
        said(1, Author::User, "Check March", None),
        entry(
            2,
            EntryKind::ToolCall {
                call: "a1".to_owned(),
                tool: "mcp__concierge-agents__start_agent".to_owned(),
                input: r#"{"description": "Check the totals", "prompt": "Add up"}"#.to_owned(),
            },
        ),
        entry(
            3,
            EntryKind::AgentStarted {
                call: "a1".to_owned(),
                harness: Harness::Codex,
                model: None,
                description: "Check the totals".to_owned(),
            },
        ),
    ]
}

/// Tells `model` that the agents under `calls` are at work.
fn running(model: &Entity<TaskModel>, calls: &[&str], cx: &mut VisualTestContext) {
    let running = calls.iter().map(|&call| RunningSubagent {
        call: call.to_owned(),
        stoppable: true,
    });
    let running = running.collect();
    model.update(cx, |model, cx| {
        model.receive(TaskFeed::Update(Update::SubagentsChanged { running }), cx);
    });
}

/// The agent on Codex that checks the totals, as its prompts name it.
fn asker() -> PromptAgent {
    PromptAgent {
        call: "a1".to_owned(),
        description: Some("Check the totals".to_owned()),
        harness: Harness::Codex,
    }
}

/// A prompt to run a command, from `agent` or else from the Task's own.
fn prompt(agent: Option<PromptAgent>) -> PermissionPrompt {
    PermissionPrompt {
        request: "perm-1".to_owned(),
        tool: "Bash".to_owned(),
        display_name: None,
        description: None,
        input: r#"{"command": "curl example.com"}"#.to_owned(),
        reason: None,
        blocked_path: None,
        why: AskReason::ApprovalMode,
        trigger: None,
        allow_for_task: None,
        agent,
    }
}

#[gpui::test]
fn stop_on_a_running_agents_card_stops_that_one_and_leaves_the_card_shut(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("stop_subagent") => done(),
        _ => refused("unsupported", "not in this test"),
    });
    let (view, model, cx, kept) = task_view(cx);
    connect(&model, &fake, &kept, cx);
    attach(&model, one_agent(), TaskStatus::Working, cx);
    draw(cx);
    assert_eq!(cx.debug_bounds("stop-subagent-1"), None);

    running(&model, &["a1"], cx);
    draw(cx);
    let stop = cx.debug_bounds("stop-subagent-1").unwrap();
    cx.simulate_click(stop.center(), Modifiers::none());

    wait_until(cx, |_| !fake.requests("stop_subagent").is_empty());
    let asked = fake.requests("stop_subagent");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["call"], json!("a1"));
    assert_eq!(fake.requests("interrupt"), Vec::<serde_json::Value>::new());
    draw(cx);
    let rows = shown(&view, cx);
    assert!(
        matches!(rows[1], Row::Subagent { open: false, .. }),
        "{rows:?}"
    );

    running(&model, &[], cx);
    draw(cx);
    assert_eq!(cx.debug_bounds("stop-subagent-1"), None);
}

#[gpui::test]
fn a_running_agents_card_keeps_its_stop_inside_the_smallest_window(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach(&model, one_agent(), TaskStatus::Working, cx);
    running(&model, &["a1"], cx);
    cx.simulate_resize(size(px(400.), px(600.)));
    draw(cx);

    let card = cx.debug_bounds("subagent-1").unwrap();
    let stop = cx.debug_bounds("stop-subagent-1").unwrap();
    assert!(
        stop.left() >= card.left() && stop.right() <= card.right(),
        "{card:?} {stop:?}"
    );
}

#[test]
fn a_prompt_of_an_agent_names_its_harness_and_its_work() {
    let (_, theirs) = permission_card(&prompt(Some(asker())), "Claude", (false, false), false);
    assert_eq!(theirs.title, "Codex wants to run a command");
    assert_eq!(
        theirs.asker,
        Some(Asker {
            text: "Subagent on Codex: Check the totals".into(),
            mark: Mark::Codex,
        })
    );

    let (_, own) = permission_card(&prompt(None), "Claude", (false, false), false);
    assert_eq!(own.title, "Claude wants to run a command");
    assert_eq!(own.asker, None);
}

#[gpui::test]
fn prompts_and_questions_draw_the_agent_that_asks(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let waiting = TaskStatus::AwaitingApproval;
    attach_asking(
        &model,
        one_agent(),
        waiting.clone(),
        vec![prompt(Some(asker()))],
        cx,
    );
    draw(cx);
    assert!(cx.debug_bounds("asker").is_some());

    attach(&model, one_agent(), waiting, cx);
    draw(cx);
    assert_eq!(cx.debug_bounds("asker"), None);

    let questions = QuestionPrompt {
        request: "ask-1".to_owned(),
        questions: vec![Question {
            question: "Formal or friendly?".to_owned(),
            header: "Tone".to_owned(),
            multi_select: false,
            options: Vec::new(),
        }],
        agent: Some(asker()),
    };
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::QuestionAsked { prompt: questions }),
            cx,
        );
    });
    draw(cx);
    assert!(cx.debug_bounds("asker").is_some());
}
