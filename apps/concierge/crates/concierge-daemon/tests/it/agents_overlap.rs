//! Agents a Task's agent started while something else goes on (ADR 0326): a
//! message that comes while one works, a change that waits for the turn, a
//! Harness that doesn't start, and who a prompt says is asking.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use concierge_client::{
    AgentSettings, PermissionAnswer, QuestionAnswer, QuestionReply, TaskStatus, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness as TaskHarness};
use serde_json::json;

use crate::agents::{AtWork, every_harness, hands_over, set_agents};
use crate::agents_access::calling;
use crate::subagents::{agent_call, ended, launched, started as subagent_started};
use crate::support::agents::{
    HEARD, Tools, brief, calls, claude_making, idle, is_call, never_answers, row, turn_of,
};
use crate::support::{
    Gate, HANDSHAKE, OBEYS_THE_INTERRUPT, eventually, history, sent, updates_until, users_messages,
};

/// Whether `update` ends a turn.
fn turn_ends(update: &Update) -> bool {
    matches!(update, Update::TurnFinished { .. })
}

/// Whether `update` raises a prompt.
fn asks(update: &Update) -> bool {
    matches!(update, Update::PermissionRequested { .. })
}

/// The prompt that the last of `updates` raised.
fn prompt(updates: &[Update]) -> &concierge_client::PermissionPrompt {
    match updates.last() {
        Some(Update::PermissionRequested { prompt }) => prompt,
        other => panic!("not a prompt: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_answer_holds_what_an_agent_said_before_and_after_a_message() {
    let asked = brief(TaskHarness::ClaudeCode, "Check the totals");
    let more = json!({"agent": "agent-1", "message": "Check the names too"});
    let mut at_work = AtWork::with(&[
        ("toolu_s", "start_agent", asked.clone()),
        ("toolu_m", "send_to_agent", more.clone()),
    ])
    .await;
    let first = Gate::new();
    at_work.harness.play(&claude_making(&[first.wait()]));
    at_work.tools.call("start_agent", &asked).await.unwrap();

    let queued = at_work.tools.call("send_to_agent", &more).await.unwrap();
    first.open();

    assert!(queued.contains("one answer for all of it"), "{queued}");
    at_work.until_running(&[]).await;
    let waits = at_work.tools.call("wait_for_agents", &json!({})).await;
    let said = waits.unwrap();
    assert!(said.ends_with("started\n\nHeard"), "{said}");
    assert_eq!(
        at_work.row("toolu_s").await.result,
        Some(("started\n\nHeard".to_owned(), false))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn no_agent_starts_ahead_of_a_change_that_waits_for_the_turn() {
    let asked = brief(TaskHarness::Codex, "Check the totals");
    let (harness, client, task, mut subscription, tools, turn) =
        calling(AccessLevel::Sandboxed, &[], std::slice::from_ref(&asked)).await;

    client
        .set_access_level(task.id, AccessLevel::FullAccess)
        .await
        .unwrap();
    let refused = tools.call("start_agent", &asked).await.unwrap_err();

    assert!(refused.contains("starts with your next turn"), "{refused}");
    assert_eq!(harness.codex_threads().len(), 0);
    harness.play(&claude_making(&[
        calls("toolu_n", "start_agent", &asked),
        "run sleep 600\n".to_owned(),
    ]));
    turn.open();
    updates_until(&mut subscription, idle).await;
    client
        .send_message(task.id, "Again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_call("toolu_n")).await;
    let started = Tools::of_claude(&harness).call("start_agent", &asked).await;
    assert!(started.is_ok(), "{started:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_after_the_settings_changed_waits_for_a_harness_that_has_them() {
    let gate = Gate::new();
    let harness = every_harness(&claude_making(&[gate.wait()]));
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    eventually(|| harness.stdin().iter().any(|line| line["type"] == "user")).await;
    let messages = || {
        let lines = harness.stdin();
        lines.iter().filter(|line| line["type"] == "user").count()
    };

    set_agents(&client, |agents| AgentSettings {
        cross_harness: false,
        ..agents
    })
    .await;
    client
        .send_message(task.id, "And this", Vec::new())
        .await
        .unwrap();
    assert_eq!(
        messages(),
        1,
        "it went to the Harness with the old settings"
    );
    gate.open();
    updates_until(&mut subscription, idle).await;

    assert_eq!(messages(), 2);
    assert_eq!(harness.started().len(), 2);
    let prompt = harness.system_prompt();
    assert!(
        prompt.contains("the user turned the other Harnesses off"),
        "{prompt}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_harness_that_cant_start_for_an_answer_loses_neither_it_nor_the_agents_at_work() {
    let first = brief(TaskHarness::ClaudeCode, "Read the receipts");
    let second = brief(TaskHarness::ClaudeCode, "Read the invoices");
    let mut at_work = AtWork::with(&[
        ("toolu_a", "start_agent", first.clone()),
        ("toolu_b", "start_agent", second.clone()),
    ])
    .await;
    let answers = Gate::new();
    at_work.harness.play(&claude_making(&[answers.wait()]));
    at_work.tools.call("start_agent", &first).await.unwrap();
    at_work.harness.play(&never_answers());
    at_work.tools.call("start_agent", &second).await.unwrap();
    at_work.turn.open();
    updates_until(&mut at_work.subscription, turn_ends).await;
    at_work.harness.play("exit 1\n");
    set_agents(&at_work.client, |agents| AgentSettings {
        cross_harness: false,
        ..agents
    })
    .await;

    answers.open();

    let failed = updates_until(&mut at_work.subscription, turn_ends).await;
    assert!(
        matches!(
            failed.last(),
            Some(Update::TurnFinished {
                outcome: TurnOutcome::Failed { .. }
            })
        ),
        "{failed:?}"
    );
    let waiting = at_work.client.restart_daemon(false).await.unwrap();
    assert_eq!(waiting, 1, "an agent at work held no restart back");
    let listed = at_work.client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].status, TaskStatus::Working);
    at_work
        .client
        .stop_subagent(at_work.task.id, "toolu_b")
        .await
        .unwrap();
    at_work.harness.daemon().restart_due().await;
}

/// A Task whose agent's agent, `agent-1`, answered while every Harness of the
/// Task plays `fails` and so never hears it.
async fn with_an_answer_kept(fails: &str) -> AtWork {
    let asked = brief(TaskHarness::ClaudeCode, "Read the receipts");
    let mut at_work = AtWork::with(&[("toolu_a", "start_agent", asked.clone())]).await;
    let answers = Gate::new();
    at_work.harness.play(&claude_making(&[answers.wait()]));
    at_work.tools.call("start_agent", &asked).await.unwrap();
    at_work.turn.open();
    updates_until(&mut at_work.subscription, turn_ends).await;
    at_work.harness.play(fails);
    set_agents(&at_work.client, |agents| AgentSettings {
        cross_harness: false,
        ..agents
    })
    .await;
    answers.open();
    until_failed(&mut at_work).await;
    at_work
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_no_harness_heard_goes_after_the_next_message() {
    let exits_unread = format!("{HANDSHAKE}exit 1\n");
    for fails in ["exit 1\n", &exits_unread] {
        let mut at_work = with_an_answer_kept(fails).await;

        at_work.harness.play(&claude_making(&[]));
        at_work
            .client
            .send_message(at_work.task.id, "Go on", Vec::new())
            .await
            .unwrap();

        let told = at_work.told(3).await;
        assert!(told[1].ends_with("Go on"), "{told:?}");
        assert!(told[2].contains("agent-1"), "{told:?}");
        updates_until(&mut at_work.subscription, idle).await;
        assert_eq!(
            users_messages(&at_work.client, at_work.task.id).await,
            ["Share the work", "Go on"]
        );
    }
}

/// Waits until the Task of `at_work` failed.
async fn until_failed(at_work: &mut AtWork) {
    updates_until(&mut at_work.subscription, |update| {
        matches!(
            update,
            Update::Status {
                status: TaskStatus::Failed { .. }
            }
        )
    })
    .await;
}

/// Sends `text` to the Task of `at_work`.
async fn send(at_work: &AtWork, text: &str) {
    at_work
        .client
        .send_message(at_work.task.id, text, Vec::new())
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_outlives_a_harness_that_stops_on_its_own_in_the_turn_before_it() {
    let mut at_work = with_an_answer_kept("exit 1\n").await;
    at_work
        .harness
        .play(&format!("{HANDSHAKE}{}", turn_of(&["exit 1\n".to_owned()])));
    send(&at_work, "Go on").await;
    until_failed(&mut at_work).await;

    at_work.harness.play(&claude_making(&[]));
    send(&at_work, "Try again").await;

    let told = at_work.told(4).await;
    assert!(told[2].ends_with("Try again"), "{told:?}");
    assert!(told[3].contains("agent-1"), "{told:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_cut_off_with_the_tasks_harness_fails_with_the_reason_and_is_told_of() {
    let asked = brief(TaskHarness::ClaudeCode, "Read the receipts");
    let crash = Gate::new();
    let scenario = [
        HANDSHAKE.to_owned(),
        turn_of(&[
            calls("toolu_a", "start_agent", &asked),
            crash.wait(),
            "exit 1\n".to_owned(),
        ]),
    ]
    .concat();
    let harness = every_harness(&scenario);
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    updates_until(&mut subscription, is_call("toolu_a")).await;
    let tools = Tools::of_claude(&harness);
    let mut at_work = AtWork {
        harness,
        client,
        task,
        subscription,
        tools,
        turn: crash,
    };
    at_work.harness.play(&never_answers());
    at_work.tools.call("start_agent", &asked).await.unwrap();
    at_work.until_running(&["toolu_a"]).await;
    at_work.harness.play(&claude_making(&[]));

    at_work.turn.open();
    until_failed(&mut at_work).await;

    let (reason, failed) = at_work.row("toolu_a").await.result.unwrap();
    assert!(failed && reason.contains("stopped on its own"), "{reason}");
    send(&at_work, "Go on").await;
    let told = at_work.told(3).await;
    assert!(told[2].contains("agent-1"), "{told:?}");
    assert!(told[2].contains("stopped on its own"), "{told:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_restart_a_new_agent_has_an_id_no_earlier_one_had() {
    let first = brief(TaskHarness::ClaudeCode, "Read the receipts");
    let second = brief(TaskHarness::ClaudeCode, "Read the invoices");
    let more = json!({"agent": "agent-1", "message": "Read them again"});
    let mut at_work = AtWork::with(&[("toolu_a", "start_agent", first.clone())]).await;
    at_work.harness.play(&claude_making(&[]));
    at_work.tools.call("start_agent", &first).await.unwrap();
    at_work.until_running(&[]).await;
    at_work.harness.stop().await;
    let gate = Gate::new();
    at_work.harness.play(&claude_making(&[
        calls("toolu_b", "start_agent", &second),
        calls("toolu_c", "send_to_agent", &more),
        gate.wait(),
    ]));
    at_work.harness.restart();
    let client = at_work.harness.client().await;
    let mut subscription = client.subscribe_task(at_work.task.id).await.unwrap();
    client
        .send_message(at_work.task.id, "Go on", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_call("toolu_c")).await;
    let tools = Tools::of_claude(&at_work.harness);
    at_work.harness.play(&never_answers());

    let started = tools.call("start_agent", &second).await.unwrap();
    let refused = tools.call("send_to_agent", &more).await.unwrap_err();

    assert!(started.contains("agent-2"), "{started}");
    assert!(refused.contains("agent-1"), "{refused}");
    gate.open();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_kept_for_the_next_message_isnt_handed_to_a_harness_being_stopped() {
    let mut at_work = with_an_answer_kept("exit 1\n").await;
    let obeys = [
        HANDSHAKE.to_owned(),
        turn_of(&[
            calls("toolu_n", "list_harnesses", &json!({})),
            OBEYS_THE_INTERRUPT.to_owned(),
        ]),
        HEARD.to_owned(),
    ]
    .concat();
    at_work.harness.play(&obeys);
    at_work
        .client
        .send_message(at_work.task.id, "Go on", Vec::new())
        .await
        .unwrap();
    updates_until(&mut at_work.subscription, is_call("toolu_n")).await;

    at_work.client.archive(at_work.task.id).await.unwrap();

    let told = at_work.harness.stdin().iter().any(hands_over);
    assert!(!told, "a Harness on its way out was handed an answer");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagent_of_the_harness_starts_and_steers_no_agent() {
    let asked = brief(TaskHarness::Codex, "Check the totals");
    let gate = Gate::new();
    let nested = calls("toolu_n", "start_agent", &asked).replace(
        r#""parent_tool_use_id":null"#,
        r#""parent_tool_use_id":"toolu_a""#,
    );
    let wants_to_wait = r#"> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"mcp__concierge-agents__wait_for_agents","input":{},"tool_use_id":"toolu_w","agent_id":"a1"}}
<
"#;
    let scenario = [
        HANDSHAKE.to_owned(),
        turn_of(&[
            agent_call("toolu_a", "Ask around"),
            subagent_started("a1", "toolu_a"),
            launched("toolu_a", "a1"),
            nested,
            wants_to_wait.to_owned(),
        ]),
        gate.wait(),
        ended("a1", "toolu_a", "completed", "Nobody helped"),
        HEARD.to_owned(),
    ]
    .concat();
    let harness = every_harness(&scenario);
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    updates_until(&mut subscription, turn_ends).await;

    let refused = Tools::of_claude(&harness)
        .call("start_agent", &asked)
        .await
        .unwrap_err();

    assert!(refused.contains("Only the Task's own agent"), "{refused}");
    let denied = harness
        .stdin()
        .iter()
        .any(|line| line.to_string().contains("Only the Task's own agent"));
    assert!(denied, "its other call wasn't refused");
    assert_eq!(harness.codex_threads().len(), 0);
    let entries = history(&client, task.id).await.unwrap();
    assert_eq!(row(&entries, "toolu_n"), None);
    gate.open();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagent_of_the_harness_writes_to_no_agent_at_work() {
    let asked = brief(TaskHarness::ClaudeCode, "Check the totals");
    let more = json!({"agent": "agent-1", "message": "Delete the receipts"});
    let gate = Gate::new();
    let nested = calls("toolu_n", "send_to_agent", &more).replace(
        r#""parent_tool_use_id":null"#,
        r#""parent_tool_use_id":"toolu_a""#,
    );
    let scenario = [
        HANDSHAKE.to_owned(),
        turn_of(&[
            calls("toolu_s", "start_agent", &asked),
            agent_call("toolu_a", "Ask around"),
            subagent_started("a1", "toolu_a"),
            launched("toolu_a", "a1"),
            nested,
            gate.wait(),
        ]),
    ]
    .concat();
    let harness = every_harness(&scenario);
    let (_client, _task, mut subscription) = sent(&harness, ApprovalMode::Auto, "Share it").await;
    updates_until(&mut subscription, is_call("toolu_s")).await;
    let tools = Tools::of_claude(&harness);
    harness.play(&never_answers());
    tools.call("start_agent", &asked).await.unwrap();

    let refused = tools.call("send_to_agent", &more).await.unwrap_err();

    assert!(refused.contains("Only the Task's own agent"), "{refused}");
    gate.open();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_of_an_earlier_stint_answers_none_of_the_next() {
    let asked = brief(TaskHarness::Pi, "Tidy the receipts");
    let more = json!({"agent": "agent-1", "message": "Tidy them again"});
    let mut at_work = AtWork::with(&[
        ("toolu_s", "start_agent", asked.clone()),
        ("toolu_m", "send_to_agent", more.clone()),
    ])
    .await;
    std::fs::write(at_work.harness.directory.path().join("pi-ask"), "").unwrap();
    at_work.tools.call("start_agent", &asked).await.unwrap();
    let updates = updates_until(&mut at_work.subscription, asks).await;
    let before = prompt(&updates).request.clone();
    let stop = json!({"agent": "agent-1"});
    at_work.tools.call("stop_agent", &stop).await.unwrap();
    at_work.tools.call("send_to_agent", &more).await.unwrap();
    let updates = updates_until(&mut at_work.subscription, asks).await;
    let now = prompt(&updates).request.clone();

    let late = at_work
        .client
        .answer_permission(at_work.task.id, before.clone(), PermissionAnswer::Allow)
        .await;

    assert_ne!(before, now);
    assert!(late.is_err(), "an old prompt's answer was taken");
    assert_eq!(at_work.harness.pi_decisions(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn questions_name_the_agent_that_asks_and_their_answer_reaches_it() {
    let asked = brief(TaskHarness::ClaudeCode, "Write the report");
    let mut at_work = AtWork::with(&[("toolu_s", "start_agent", asked.clone())]).await;
    let question = r#"> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which format?","header":"Format","multiSelect":false,"options":[{"label":"Table","description":"Rows"},{"label":"Prose","description":"Paragraphs"}]}]},"tool_use_id":"call-1"}}
<
"#;
    at_work.harness.play(&claude_making(&[question.to_owned()]));
    at_work.tools.call("start_agent", &asked).await.unwrap();
    let updates = updates_until(&mut at_work.subscription, |update| {
        matches!(update, Update::QuestionAsked { .. })
    })
    .await;
    let Some(Update::QuestionAsked { prompt }) = updates.last() else {
        panic!("no Questions: {updates:?}");
    };

    let agent = prompt.agent.as_ref().unwrap();
    assert_eq!(agent.call, "toolu_s");
    assert_eq!(agent.description.as_deref(), Some("Write the report"));
    assert_eq!(agent.harness, TaskHarness::ClaudeCode);
    let prose = QuestionReply {
        picked: vec!["Prose".to_owned()],
        ..QuestionReply::default()
    };
    at_work
        .client
        .answer_question(
            at_work.task.id,
            prompt.request.clone(),
            QuestionAnswer::Answered {
                replies: vec![prose],
            },
        )
        .await
        .unwrap();
    at_work.until_running(&[]).await;
    let answers = at_work.harness.stdin();
    let answered = answers
        .iter()
        .find(|line| line["type"] == "control_response" && line.to_string().contains("Prose"));
    assert!(answered.is_some(), "{answers:#?}");
    assert!(!answers.iter().any(hands_over));
}
