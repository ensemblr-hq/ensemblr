//! What a Concierge Task hears by itself about the roots it started (ADR 0306).
use std::path::Path;

use ensemblr_bridge::ops::{Ack, ConciergeMessage};
use ensemblr_control::Op;
use ensemblr_core::SessionId;
use ensemblr_core::modes::SessionModes;
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_protocol::{QuestionAnswer, Request};
use serde_json::{Value, json};

use super::concierge_steer::{concierge, message_budget, running_root};
use super::{PATIENCE, RATE, SCRIPTS, World, id, world_with_fake};
use crate::control::bridge::{StartedBy, TurnEnd, due};
use crate::control::notifications;
use crate::control::ops::conversation::{reporting, unreported};
use crate::ops;
use crate::state::lock;

/// A turn the provider refuses to bill.
const BROKE: &str = r#"{"step":"failure","kind":"billing","text":"The spend limit was reached.","http_status":402}"#;

/// A Harness that exits in the middle of its turn.
const CRASHES: &str = r#"{"step":"crash","code":7,"stderr":"boom"}"#;

/// A question the user has to answer.
const QUESTION: &str = r#"{"step":"tool","name":"AskUserQuestion","result":"ok","input":{"questions":[{"question":"Which parser?","header":"Parser","multiSelect":false,"options":[{"label":"pest","description":""},{"label":"nom","description":""}]}]},"permission":{"wait_ms":30000000,"on_timeout":"deny"}}"#;

/// The fixture's scripts with a failing one, a crashing one and two that ask
/// the user: `asks` once, `asks_twice` twice.
///
/// # Returns
/// The fake Harness's config.
fn scripted() -> FakeConfig {
    let asks = format!("{QUESTION}\n{}", r#"{"step":"text","literal":"Picked."}"#);
    let asks_twice = format!("{QUESTION}\n{asks}");
    let scripts = SCRIPTS
        .iter()
        .copied()
        .chain([
            ("broke", BROKE),
            ("crashes", CRASHES),
            ("asks", asks.as_str()),
            ("asks_twice", asks_twice.as_str()),
        ])
        .map(|(name, text)| {
            let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
            (name.to_owned(), script)
        })
        .collect();
    FakeConfig {
        rate: RATE,
        ..FakeConfig::new(scripts)
    }
}

/// Opens the fixture with [`scripted`] and a Concierge that listens.
///
/// # Returns
/// The fixture.
async fn listening() -> World {
    let world = world_with_fake(scripted()).await;
    hear(&world);
    world
}

/// A Concierge's poll reached `world`'s daemon just now.
fn hear(world: &World) {
    world.shared.control.bridge.mailbox.heard();
}

/// Starts a root for the Task `task-1` on `model` in `world`, with `extra`
/// arguments.
///
/// # Returns
/// The root and what the call answered.
async fn task_root(world: &World, model: &str, extra: Value) -> (SessionId, Value) {
    let mut args = json!({
        "workspaceId": world.workspace.to_string(),
        "model": model,
        "prompt": "Go",
    });
    for (key, value) in extra.as_object().into_iter().flatten() {
        args[key] = value.clone();
    }
    let opened = world
        .call(&concierge("task-1"), Op::StartConversation, args)
        .await
        .unwrap();
    (id(&opened["agentSessionId"]), opened)
}

/// What Concierge's next poll takes from `world`, each acknowledged; empty
/// when nothing came within the tests' patience.
async fn received(world: &World) -> Vec<ConciergeMessage> {
    let mailbox = &world.shared.control.bridge.mailbox;
    let taken = mailbox.take(PATIENCE).await;
    for message in &taken.messages {
        mailbox.acknowledge(&Ack {
            id: message.id.clone(),
            delivered: true,
            reason: None,
        });
    }
    taken.messages
}

/// The one message Concierge takes next from `world`, which is about
/// `session` and has `reason`.
///
/// # Returns
/// The message's text.
async fn heard_of(world: &World, session: SessionId, reason: &str) -> String {
    let messages = received(world).await;
    let [message] = messages.as_slice() else {
        panic!("expected one `{reason}`, got {messages:?}");
    };
    assert_eq!(
        message.sender.session_id,
        Some(session.to_string()),
        "{messages:?}"
    );
    assert_eq!(message.reason, reason, "{messages:?}");
    assert_eq!(message.task.as_deref(), Some("task-1"));
    assert!(message.task_only && message.automatic, "{messages:?}");
    assert!(
        message
            .message
            .starts_with("Ensemblr wrote this, not the agent.")
    );
    message.message.clone()
}

/// Proves that nothing went to Concierge before now: a second root of the same
/// Task finishes, and its outcome is all `world`'s Concierge takes.
async fn nothing_but_a_sentinel(world: &World) {
    hear(world);
    let (sentinel, _) = task_root(world, "fake/hello", json!({})).await;
    heard_of(world, sentinel, "finished").await;
}

/// Ends the running turn of `session` the way the user's Stop does.
async fn stop(world: &World, session: SessionId) {
    hear(world);
    ops::handle(&world.shared, Request::InterruptSession { session })
        .await
        .unwrap();
}

/// Declines the question `session` shows, once it shows one other than `not`.
///
/// # Returns
/// The request's id.
async fn decline(world: &World, session: SessionId, not: Option<&str>) -> String {
    world
        .until("a new question shows", |_| {
            world
                .detail(session)
                .questions
                .iter()
                .any(|asked| Some(asked.request.as_str()) != not)
        })
        .await;
    let request = world.detail(session).questions[0].request.clone();
    hear(world);
    let answer = Request::AnswerQuestion {
        session,
        request: request.clone(),
        answer: QuestionAnswer::Decline,
    };
    ops::handle(&world.shared, answer).await.unwrap();
    request
}

/// Records `task-1` as the Task behind `root` in `world`, and has the root
/// tell it how far it is, which Concierge takes.
async fn report_progress(world: &World, root: SessionId) {
    let by = StartedBy {
        task: "task-1".to_owned(),
        title: "Title task-1".to_owned(),
    };
    world.shared.control.bridge.started.record(root, by);
    hear(world);
    let origin = world.origin(root);
    let call = world.call(
        &origin,
        Op::MessageConcierge,
        json!({"reason": "progress", "message": "Half way."}),
    );
    let (answer, taken) = tokio::join!(call, received(world));
    assert_eq!(answer.unwrap()["delivered"], "concierge");
    assert_eq!(taken.len(), 1, "{taken:?}");
}

#[tokio::test]
async fn a_finished_turn_without_a_report_tells_the_task() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/hello", json!({})).await;

    let text = heard_of(&world, root, "finished").await;

    assert!(
        text.contains("finished its turn without reporting to you"),
        "{text}"
    );
    assert!(text.ends_with("Hello."), "{text}");
    world.close();
}

#[tokio::test]
async fn a_failed_turn_says_why() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/broke", json!({})).await;
    let text = heard_of(&world, root, "failed").await;
    assert!(text.contains("billing"), "{text}");
    assert!(text.contains("The spend limit was reached."), "{text}");

    hear(&world);
    let (crashed, _) = task_root(&world, "fake/crashes", json!({})).await;
    let text = heard_of(&world, crashed, "failed").await;
    assert!(text.contains("crash"), "{text}");
    world.close();
}

#[tokio::test]
async fn a_stopped_turn_says_so() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/long", json!({})).await;
    world
        .until("the turn runs", |shared| {
            super::super::running(shared, root)
        })
        .await;

    stop(&world, root).await;

    let text = heard_of(&world, root, "stopped").await;
    assert!(text.contains("was stopped before it reported"), "{text}");
    world.close();
}

#[tokio::test]
async fn a_turn_that_reported_adds_nothing() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/long", json!({})).await;
    let child = world.child(root, "fake/long").await;
    for sender in [root, child] {
        hear(&world);
        let origin = world.origin(sender);
        let call = world.call(
            &origin,
            Op::MessageConcierge,
            json!({"reason": "progress", "message": "Half way."}),
        );
        let (answer, taken) = tokio::join!(call, received(&world));
        assert_eq!(answer.unwrap()["delivered"], "concierge");
        assert_eq!(taken.len(), 1);
    }
    stop(&world, root).await;
    nothing_but_a_sentinel(&world).await;
    world.close();

    let world = world_with_fake(scripted()).await;
    let (root, _) = task_root(&world, "fake/long", json!({})).await;
    let answer = world
        .call(
            &world.origin(root),
            Op::MessageConcierge,
            json!({"reason": "done", "message": "All green."}),
        )
        .await
        .unwrap();
    assert_eq!(answer["delivered"], "notification");
    stop(&world, root).await;
    nothing_but_a_sentinel(&world).await;
    world.close();
}

#[tokio::test]
async fn a_report_covers_only_its_own_turn() {
    let world = world_with_fake(scripted()).await;
    let (root, _) = task_root(&world, "fake/long", json!({})).await;
    world
        .call(
            &world.origin(root),
            Op::MessageConcierge,
            json!({"reason": "progress", "message": "Half way."}),
        )
        .await
        .unwrap();
    stop(&world, root).await;
    world.settled(root).await;

    hear(&world);
    world
        .call(
            &concierge("task-1"),
            Op::SendFollowUp,
            json!({"agentSessionId": root.to_string(), "prompt": "Go on."}),
        )
        .await
        .unwrap();
    stop(&world, root).await;

    heard_of(&world, root, "stopped").await;
    world.close();
}

#[tokio::test]
async fn a_late_failure_takes_back_no_other_turns_report() {
    let world = listening().await;
    let shared = &world.shared;
    let root: SessionId = "0198a000-0000-7000-8000-000000000001".parse().unwrap();
    let turn = |open| {
        lock(&shared.control.conversations.inner).change_turn(root, open, 0);
    };
    assert_eq!(reporting(shared, root, "task-1"), None, "no turn runs");
    turn(true);
    let first = reporting(shared, root, "task-1").unwrap();
    turn(false);
    turn(true);
    let second = reporting(shared, root, "task-1").unwrap();

    unreported(shared, root, "task-1", first);
    assert_eq!(
        lock(&shared.control.conversations.inner).turns[&root].reported,
        ["task-1"]
    );
    unreported(shared, root, "task-1", second);
    assert_eq!(
        lock(&shared.control.conversations.inner).turns[&root].reported,
        Vec::<String>::new()
    );
    world.close();
}

#[tokio::test]
async fn a_waiting_task_gets_no_extra_message() {
    let world = listening().await;
    let (root, opened) = task_root(&world, "fake/hello", json!({"wait": true})).await;
    assert_eq!(opened["report"], "Hello.", "{opened}");
    hear(&world);
    let sent = world
        .call(
            &concierge("task-1"),
            Op::SendFollowUp,
            json!({"agentSessionId": root.to_string(), "prompt": "Go on.", "wait": true}),
        )
        .await
        .unwrap();
    assert_eq!(sent["result"], "completed", "{sent}");
    nothing_but_a_sentinel(&world).await;

    let long = running_root(&world).await;
    let by = StartedBy {
        task: "task-1".to_owned(),
        title: "Title task-1".to_owned(),
    };
    world.shared.control.bridge.started.record(long, by);
    let targets = json!({"targets": [long.to_string()]});
    let task = concierge("task-1");
    let waiting = world.call(&task, Op::WaitForAgents, targets);
    let interrupted = async {
        world
            .until("the wait is registered", |shared| {
                let inner = lock(&shared.control.conversations.inner);
                inner.prompts.keys().any(|(target, _)| *target == long)
            })
            .await;
        stop(&world, long).await;
    };
    let (answer, ()) = tokio::join!(waiting, interrupted);
    assert_eq!(
        answer.unwrap()["completed"][0]["agentSessionId"],
        long.to_string()
    );
    nothing_but_a_sentinel(&world).await;
    world.close();
}

#[tokio::test]
async fn a_wait_that_gave_up_leaves_the_outcome_to_come() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/long", json!({})).await;
    let targets = json!({"targets": [root.to_string()], "timeoutMs": 1});
    for task in ["task-1", "task-2"] {
        let answer = world
            .call(&concierge(task), Op::WaitForAgents, targets.clone())
            .await
            .unwrap();
        assert_eq!(answer["timedOut"], true, "{answer}");
    }
    let other = json!({"targets": [root.to_string()]});
    let task = concierge("task-2");
    let waiting = world.call(&task, Op::WaitForAgents, other);
    let interrupted = async {
        world
            .until("the wait is registered", |shared| {
                let inner = lock(&shared.control.conversations.inner);
                inner.prompts.keys().any(|(target, _)| *target == root)
            })
            .await;
        stop(&world, root).await;
    };
    let (answer, ()) = tokio::join!(waiting, interrupted);
    answer.unwrap();

    heard_of(&world, root, "stopped").await;
    world.close();
}

#[tokio::test]
async fn a_question_is_told_once() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/asks_twice", json!({})).await;
    let text = heard_of(&world, root, "waiting").await;
    assert!(
        text.contains("waits for the user, who answers in Ensemblr"),
        "{text}"
    );

    let first = decline(&world, root, None).await;
    decline(&world, root, Some(&first)).await;

    heard_of(&world, root, "finished").await;
    world.close();
}

#[tokio::test]
async fn a_report_hides_no_question_from_the_task() {
    let world = listening().await;
    let root = world.root("fake/asks_twice", None, Some("Work.")).await;
    world.until_asked(root, true).await;
    report_progress(&world, root).await;

    let first = decline(&world, root, None).await;
    heard_of(&world, root, "waiting").await;
    decline(&world, root, Some(&first)).await;
    world.settled(root).await;

    nothing_but_a_sentinel(&world).await;
    world.close();
}

#[tokio::test]
async fn a_report_hides_no_plan_review_from_the_task() {
    let world = listening().await;
    let plan = SessionModes {
        plan: true,
        ..SessionModes::default()
    };
    let root = world.root("fake/asks", Some(plan), Some("Plan.")).await;
    world.until_asked(root, true).await;
    world
        .call(
            &world.origin(root),
            Op::ExitPlanMode,
            json!({"title": "Parser", "plan": "Ship it."}),
        )
        .await
        .unwrap();
    report_progress(&world, root).await;

    decline(&world, root, None).await;

    heard_of(&world, root, "waiting").await;
    world.close();
}

#[tokio::test]
async fn a_plan_that_waits_for_review_is_told_as_waiting() {
    let world = listening().await;
    let plan = SessionModes {
        plan: true,
        ..SessionModes::default()
    };
    let root = world.root("fake/asks", Some(plan), Some("Plan.")).await;
    world.until_asked(root, true).await;
    world
        .call(
            &world.origin(root),
            Op::ExitPlanMode,
            json!({"title": "Parser", "plan": "Ship it."}),
        )
        .await
        .unwrap();
    let by = StartedBy {
        task: "task-1".to_owned(),
        title: "Title task-1".to_owned(),
    };
    world.shared.control.bridge.started.record(root, by);

    decline(&world, root, None).await;

    heard_of(&world, root, "waiting").await;
    world.close();
}

#[tokio::test]
async fn a_sub_agents_end_says_nothing() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/long", json!({})).await;
    let child = world.child(root, "fake/hello").await;
    world.settled(child).await;

    stop(&world, root).await;

    heard_of(&world, root, "stopped").await;
    world.close();
}

#[tokio::test]
async fn a_root_no_task_knows_says_nothing() {
    let world = listening().await;
    let root = world.root("fake/hello", None, Some("Work.")).await;
    world.settled(root).await;

    nothing_but_a_sentinel(&world).await;
    world.close();
}

#[tokio::test]
async fn an_outcome_nobody_takes_is_no_notification() {
    let world = world_with_fake(scripted()).await;
    let (root, _) = task_root(&world, "fake/hello", json!({})).await;
    world.settled(root).await;
    hear(&world);
    let (refused, _) = task_root(&world, "fake/hello", json!({})).await;
    refuse_until(&world, refused).await;

    assert_eq!(notifications::unread(&world.shared).unwrap(), Vec::new());
    world.close();
}

/// Has Concierge refuse every message it takes from `world` until it has
/// refused the one about `session`.
///
/// The first root's outcome is posted from a task of its own, so it can reach
/// the mailbox after the test's `hear` and come ahead of `session`'s.
async fn refuse_until(world: &World, session: SessionId) {
    let mailbox = &world.shared.control.bridge.mailbox;
    let wanted = Some(session.to_string());
    loop {
        let taken = mailbox.take(PATIENCE).await;
        assert!(!taken.messages.is_empty(), "nothing about {session}");
        for message in &taken.messages {
            assert!(mailbox.acknowledge(&Ack {
                id: message.id.clone(),
                delivered: false,
                reason: Some("That Task is archived.".to_owned()),
            }));
        }
        if taken
            .messages
            .iter()
            .any(|message| message.sender.session_id == wanted)
        {
            return;
        }
    }
}

#[tokio::test]
async fn an_outcome_spends_no_budget() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/hello", json!({})).await;

    heard_of(&world, root, "finished").await;

    assert_eq!(message_budget(&world, root), Ok(()));
    world.close();
}

#[tokio::test]
async fn a_daemon_stop_sends_nothing() {
    let world = listening().await;
    let (root, _) = task_root(&world, "fake/long", json!({})).await;
    world
        .until("the turn runs", |shared| {
            super::super::running(shared, root)
        })
        .await;
    let closed = super::super::ClosedTurn {
        turn: 1,
        before: 1,
        tasks: Vec::new(),
        reported: Vec::new(),
        asked: false,
    };
    assert!(due(&world.shared, root, &closed, TurnEnd::Stopped).is_some());
    world.shared.updates.stop();
    assert!(due(&world.shared, root, &closed, TurnEnd::Stopped).is_none());

    hear(&world);
    ops::stopping(&world.shared);

    assert_eq!(world.shared.control.bridge.mailbox.pending(), 0);
    world.close();
}
