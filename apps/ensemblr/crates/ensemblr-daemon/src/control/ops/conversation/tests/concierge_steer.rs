//! What a Concierge Task may do to the trees it reaches (PS-425, ADR 0256):
//! resume a stopped root and reopen a closed one but not a stopped
//! sub-agent, become the reply target of a root and start its message budget
//! over when a follow-up reaches the root's Harness, and adopt a review whose
//! starter is unknown.

use std::path::Path;
use std::pin::pin;
use std::task::{Context, Waker};
use std::time::Duration;

use ensemblr_control::guardrails::Spend;
use ensemblr_control::{Code, Op, Origin, OriginKind};
use ensemblr_core::SessionId;
use ensemblr_core::config::UserConfig;
use ensemblr_core::config::control::ControlConfig;
use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::EntryKind;
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_policy::Spelling;
use ensemblr_protocol::{NewSession, Request, Response};
use serde_json::json;
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

use super::{PATIENCE, World, code, fake, id, restarted, world, world_with_fake};
use crate::control::bridge::{self, StartedBy};
use crate::control::dispatch::spend;
use crate::control::ledger::{self, Ask};
use crate::sessions::Command;
use crate::{ops, sessions};

/// The origin of a Concierge Task token for `task`.
pub(super) fn concierge(task: &str) -> Origin {
    Origin {
        memory: ensemblr_control::audience::MemoryUse::Off,
        kind: OriginKind::Concierge {
            task: task.to_owned(),
            title: format!("Title {task}"),
            lease: ensemblr_control::LeaseId::from_bytes([1; 16]),
            projects: Vec::new(),
        },
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Mcp,
    }
}

/// The Bridge token's origin, which starts no Task's review.
fn bridge() -> Origin {
    Origin {
        memory: ensemblr_control::audience::MemoryUse::Off,
        kind: OriginKind::Bridge,
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Mcp,
    }
}

/// A follow-up from `origin` to `target`.
async fn follow_up(world: &World, origin: &Origin, target: SessionId) -> ensemblr_control::Reply {
    world
        .call(
            origin,
            Op::SendFollowUp,
            json!({"agentSessionId": target.to_string(), "prompt": "Go on."}),
        )
        .await
}

#[tokio::test]
async fn a_task_resumes_a_stopped_root_but_not_a_stopped_sub_agent() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/hello").await;
    world.settled(child).await;
    let world = restarted(world);

    let refused = follow_up(&world, &concierge("task-1"), child).await;
    assert_eq!(code(&refused), Some(Code::DeniedScope));
    let resumed = follow_up(&world, &concierge("task-1"), root).await.unwrap();

    assert_eq!(resumed["delivered"], "started", "{resumed}");
    world.close();
}

#[tokio::test]
async fn a_task_reopens_a_closed_root() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let closed = ops::handle(&world.shared, Request::CloseSession { session: root }).await;
    assert!(matches!(closed, Ok(Response::Closed { .. })), "{closed:?}");

    let reopened = follow_up(&world, &concierge("task-1"), root).await.unwrap();

    assert_eq!(reopened["reopened"], true, "{reopened}");
    assert!(!world.record(root).closed);
    world.close();
}

#[tokio::test]
async fn a_review_with_no_recorded_starter_is_adopted_and_another_tasks_is_refused() {
    let world = world().await;
    let config = world.shared.state.user_config();
    world.shared.state.set_user_config(UserConfig {
        shared_memory: false,
        ..config
    });
    let workspace = json!({"workspaceId": world.workspace.to_string()});
    let opened = world
        .call(&bridge(), Op::StartReview, workspace.clone())
        .await
        .unwrap();
    let review = id(&opened["agentSessionId"]);
    let started = &world.shared.control.bridge.started;
    assert_eq!(started.of(review), None);

    let adopted = world
        .call(&concierge("task-1"), Op::StartReview, workspace.clone())
        .await
        .unwrap();
    assert_eq!(adopted["reused"], true, "{adopted}");
    assert_eq!(adopted["agentSessionId"], opened["agentSessionId"]);
    let message = adopted["message"].as_str().unwrap();
    assert!(message.contains("wait_for_agents"), "{message}");
    assert!(message.contains("send_follow_up"), "{message}");
    assert!(message.contains("Merge only when"), "{message}");
    assert_eq!(
        started.of(review),
        Some(StartedBy {
            task: "task-1".to_owned(),
            title: "Title task-1".to_owned()
        })
    );

    let other = world
        .call(&concierge("task-2"), Op::StartReview, workspace)
        .await;
    assert_eq!(code(&other), Some(Code::DeniedScope));
    world.close();
}

#[tokio::test]
async fn a_task_that_opens_a_review_is_told_to_wait_steer_and_not_to_commit() {
    let world = world().await;
    let workspace = json!({"workspaceId": world.workspace.to_string()});

    let opened = world
        .call(&concierge("task-1"), Op::StartReview, workspace)
        .await
        .unwrap();

    let message = opened["message"].as_str().unwrap();
    assert!(message.contains("wait_for_agents"), "{message}");
    assert!(message.contains("send_follow_up"), "{message}");
    assert!(!message.contains("hold off writing"), "{message}");
    world.close();
}

#[tokio::test]
async fn a_task_cannot_reopen_a_review_a_session_owns() {
    let world = world().await;
    let owner = world.root("fake/hello", None, None).await;
    let opened = world
        .call(&world.origin(owner), Op::StartReview, json!({}))
        .await
        .unwrap();
    let review = id(&opened["agentSessionId"]);
    let closed = ops::handle(&world.shared, Request::CloseSession { session: review }).await;
    assert!(matches!(closed, Ok(Response::Closed { .. })), "{closed:?}");

    let refused = follow_up(&world, &concierge("task-1"), review).await;

    assert_eq!(code(&refused), Some(Code::NotFound));
    assert!(world.record(review).closed);
    world.close();
}

#[tokio::test]
async fn a_follow_up_to_a_sub_agent_records_no_task_and_one_to_the_root_does() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/hello").await;
    world.settled(child).await;
    let started = &world.shared.control.bridge.started;

    follow_up(&world, &concierge("task-1"), child)
        .await
        .unwrap();
    assert_eq!(
        started.of(root),
        None,
        "a sub-agent's follow-up is a plain message"
    );

    follow_up(&world, &concierge("task-1"), root).await.unwrap();
    assert_eq!(
        started.of(root).map(|by| by.task),
        Some("task-1".to_owned())
    );
    world.close();
}

/// The text of every prompt in `session`'s timeline, oldest first.
pub(super) async fn prompts(world: &World, session: SessionId) -> Vec<String> {
    let read = Request::ReadTimeline {
        session,
        before: None,
        after: None,
        limit: 200,
    };
    let Ok(Response::Timeline { page }) = sessions::handle(&world.shared, read).await else {
        panic!("no timeline for {session}");
    };
    page.entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::UserPrompt { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// Until `session`'s timeline holds `count` prompts: all of them.
async fn prompts_after(world: &World, session: SessionId, count: usize) -> Vec<String> {
    let waited = timeout(PATIENCE, async {
        loop {
            let held = prompts(world, session).await;
            if held.len() >= count {
                return held;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    waited.unwrap_or_else(|_| panic!("never {count} prompts"))
}

/// The title the last steering brief among `prompts` names, if one does.
fn last_briefed(prompts: &[String]) -> Option<String> {
    prompts.iter().rev().find_map(|text| {
        let (_, rest) = text.split_once("The Concierge Task \"")?;
        let (title, tail) = rest.split_once('"')?;
        tail.starts_with(" is steering you now")
            .then(|| title.to_owned())
    })
}

/// Reserves one `message_concierge` for `session` under a lifetime cap of
/// one: `Ok` while the session's budget is unspent.
fn reserve_message(
    world: &World,
    session: SessionId,
) -> Result<ledger::Reservation, ensemblr_control::Envelope> {
    let key = session.to_string();
    let limits = ControlConfig {
        concierge_messages_per_session: 1,
        ..ControlConfig::default()
    };
    let ask = Ask {
        spend: Spend::ConciergeMessage,
        key: &key,
        depth: 0,
        observed: &|| 0,
        spelling: Spelling::Mcp,
    };
    ledger::reserve(&world.shared, ask, &limits, spend::now())
}

/// Whether `session`'s `message_concierge` budget is unspent: its next
/// reservation is made and given back, or the code that refused it.
pub(super) fn message_budget(world: &World, session: SessionId) -> Result<(), Option<Code>> {
    match reserve_message(world, session) {
        Ok(reservation) => {
            ledger::refund(&world.shared, reservation);
            Ok(())
        }
        Err(envelope) => Err(Some(envelope.code)),
    }
}

/// Spends `session`'s whole `message_concierge` budget.
fn spend_message_budget(world: &World, session: SessionId) {
    let reservation = reserve_message(world, session).unwrap();
    ledger::settle(&world.shared, reservation);
}

/// Sends `task`'s "Second." to `root` under Queue, as a follow-up the Harness
/// can't take into its turn goes.
async fn queue_steer(world: &World, task: &str, root: SessionId) {
    let claim = bridge::claim(&concierge(task), Spelling::Mcp);
    let message = Message::text("Second.");
    let sent = sessions::send_agent(&world.shared, root, message, SendHow::Queue, claim).await;
    let queued = matches!(
        sent,
        Ok(Response::Sent {
            disposition: Disposition::Queue
        })
    );
    assert!(queued, "{sent:?}");
}

/// The Task that is `root`'s reply target, if one is.
fn route(world: &World, root: SessionId) -> Option<String> {
    let started = &world.shared.control.bridge.started;
    started.of(root).map(|by| by.task)
}

/// A root whose first turn runs for as long as a test does.
pub(super) async fn running_root(world: &World) -> SessionId {
    let root = world.root("fake/long", None, Some("Work.")).await;
    world
        .until("the turn runs", |shared| {
            super::super::running(shared, root)
        })
        .await;
    root
}

#[tokio::test]
async fn a_queued_steer_commits_when_the_queue_delivers_it() {
    let world = world().await;
    let root = running_root(&world).await;

    queue_steer(&world, "task-2", root).await;
    assert_eq!(route(&world, root), None, "queued, not delivered");
    let steered = follow_up(&world, &concierge("task-1"), root).await.unwrap();
    assert_eq!(steered["delivered"], "steered", "{steered}");
    assert_eq!(route(&world, root), Some("task-1".into()));
    let held = prompts_after(&world, root, 2).await;
    assert_eq!(last_briefed(&held), Some("Title task-1".into()), "{held:?}");
    spend_message_budget(&world, root);
    ops::handle(&world.shared, Request::InterruptSession { session: root })
        .await
        .unwrap();
    world
        .until("the turn stopped", |shared| {
            !super::super::running(shared, root)
        })
        .await;
    ops::handle(&world.shared, Request::ResumeQueue { session: root })
        .await
        .unwrap();

    world
        .until("the queued row's Task is the reply target", |shared| {
            let started = &shared.control.bridge.started;
            started.of(root).is_some_and(|by| by.task == "task-2")
        })
        .await;
    let held = prompts_after(&world, root, 3).await;
    assert_eq!(last_briefed(&held), Some("Title task-2".into()), "{held:?}");
    assert!(held[2].ends_with("Second."), "{held:?}");
    assert_eq!(message_budget(&world, root), Ok(()));
    world.close();
}

/// The prompt id of `session`'s first queued message.
pub(super) fn queued_prompt(world: &World, session: SessionId) -> PromptId {
    let feed = world.shared.live.hub.session(session).unwrap();
    feed.detail().queue[0].prompt_id.unwrap()
}

/// Sends the user's own "Mine." to `session` as `prompt_id`, and answers what
/// became of it.
async fn send_plain(world: &World, session: SessionId, prompt_id: PromptId) -> Disposition {
    let commands = world.shared.sessions.commands(session).unwrap();
    let (done, answer) = oneshot::channel();
    let sent = commands
        .send(Command::Send {
            message: Message::text("Mine."),
            how: SendHow::Steer,
            prompt_id: Some(prompt_id),
            armed: None,
            claim: None,
            done,
        })
        .await;
    assert!(sent.is_ok());
    answer.await.unwrap().unwrap()
}

#[tokio::test]
async fn a_plain_send_with_a_queued_rows_prompt_id_takes_no_claim() {
    let world = world().await;
    let root = running_root(&world).await;
    let other = running_root(&world).await;
    queue_steer(&world, "task-2", root).await;
    let prompt = queued_prompt(&world, root);

    assert_eq!(send_plain(&world, other, prompt).await, Disposition::Steer);
    assert_eq!(route(&world, other), None);
    let held = prompts_after(&world, other, 2).await;
    assert_eq!(last_briefed(&held), None, "{held:?}");

    assert_eq!(send_plain(&world, root, prompt).await, Disposition::Queue);
    assert_eq!(route(&world, root), None);
    let feed = world.shared.live.hub.session(root).unwrap();
    assert_eq!(feed.detail().queue.len(), 1);
    ops::handle(
        &world.shared,
        Request::SendQueued {
            session: root,
            prompt_id: prompt,
        },
    )
    .await
    .unwrap();
    assert_eq!(route(&world, root), Some("task-2".into()));
    let held = prompts_after(&world, root, 2).await;
    assert_eq!(last_briefed(&held), Some("Title task-2".into()), "{held:?}");
    world.close();
}

#[tokio::test]
async fn a_start_dropped_during_the_harness_start_leaves_no_reply_target() {
    let slow = FakeConfig {
        start_delay: Some(Duration::from_secs(1)),
        ..fake()
    };
    let world = world_with_fake(slow).await;
    let known = sessions_of(&world);
    let args = json!({
        "prompt": "Work on it.",
        "model": "fake/hello",
        "workspaceId": world.workspace.to_string(),
    });
    let opening = concierge("task-1");

    let new = {
        let mut open = pin!(world.call(&opening, Op::StartConversation, args));
        loop {
            let waited = timeout(Duration::from_millis(10), open.as_mut()).await;
            assert!(waited.is_err(), "still starting: {waited:?}");
            if let Some(new) = session_beyond(&world, &known) {
                assert_eq!(route(&world, new), Some("task-1".into()));
                break new;
            }
        }
    };

    assert_eq!(route(&world, new), None);
    world.close();
}

#[tokio::test]
async fn a_queued_steer_the_user_removes_commits_nothing() {
    let world = world().await;
    let root = running_root(&world).await;
    spend_message_budget(&world, root);
    queue_steer(&world, "task-2", root).await;
    let prompt = queued_prompt(&world, root);

    let removed = Request::EditQueue {
        session: root,
        queue: Vec::new(),
        prompt_ids: Vec::new(),
        base: vec![prompt],
    };
    ops::handle(&world.shared, removed).await.unwrap();

    let started = &world.shared.control.bridge.started;
    assert_eq!(started.release(root, prompt), None, "the claim went too");
    assert_eq!(route(&world, root), None);
    assert_eq!(message_budget(&world, root), Err(Some(Code::DeniedQuota)));
    follow_up(&world, &concierge("task-2"), root).await.unwrap();
    let held = prompts_after(&world, root, 2).await;
    assert_eq!(last_briefed(&held), Some("Title task-2".into()), "{held:?}");
    world.close();
}

/// The fixture's fake with a `broken` script, whose new Sessions fail to
/// start and whose resumed ones answer.
fn with_broken_start() -> FakeConfig {
    let text = concat!(
        r#"{"step":"script","name":"broken","version":1,"start_failure":"#,
        r#"{"cause":"unready","exit":9,"stderr":"Start fixture"}}"#,
        "\n",
        r#"{"step":"text","literal":"Hello."}"#,
    );
    let script = Script::parse(Path::new("broken.jsonl"), text).unwrap();
    let mut scripts = (*fake().scripts).clone();
    scripts.insert("broken".to_owned(), script);
    FakeConfig {
        scripts: scripts.into(),
        ..fake()
    }
}

/// Task-1's `start_conversation` on the `broken` script, a peer when `peer`:
/// the tab its failed start leaves.
async fn failed_start(world: &World, peer: bool) -> SessionId {
    let known = sessions_of(world);
    let args = json!({
        "prompt": "Work on it.",
        "model": "fake/broken",
        "peer": peer,
        "title": "Failed",
        "workspaceId": world.workspace.to_string(),
    });
    let failed = world
        .call(&concierge("task-1"), Op::StartConversation, args)
        .await;
    assert!(failed.is_err(), "{failed:?}");
    session_beyond(world, &known).unwrap()
}

#[tokio::test]
async fn a_failed_start_leaves_the_same_tasks_follow_up_to_brief_the_root() {
    let world = world_with_fake(with_broken_start()).await;
    let root = failed_start(&world, false).await;
    assert_eq!(route(&world, root), None);

    follow_up(&world, &concierge("task-1"), root).await.unwrap();

    assert_eq!(route(&world, root), Some("task-1".into()));
    let held = prompts_after(&world, root, 1).await;
    assert_eq!(last_briefed(&held), Some("Title task-1".into()), "{held:?}");
    world.close();
}

#[tokio::test]
async fn another_tasks_tab_is_refused_before_anything_about_it_changes() {
    let world = world_with_fake(with_broken_start()).await;
    let tab = failed_start(&world, true).await;
    let holder = StartedBy {
        task: "task-1".to_owned(),
        title: "Title task-1".to_owned(),
    };
    assert!(world.shared.control.bridge.started.adopt(tab, &holder));
    let args = json!({
        "prompt": "Mine now.",
        "chatTabId": tab.to_string(),
        "title": "Theirs",
        "workspaceId": world.workspace.to_string(),
    });

    let refused = world
        .call(&concierge("task-2"), Op::StartConversation, args)
        .await;

    assert_eq!(code(&refused), Some(Code::DeniedScope), "{refused:?}");
    assert_ne!(world.record(tab).name.as_deref(), Some("Theirs"));
    world.close();
}

#[tokio::test]
async fn a_started_root_is_not_briefed_again_by_the_task_that_started_it() {
    let world = world().await;
    let args = json!({
        "prompt": "Work on it.",
        "model": "fake/hello",
        "workspaceId": world.workspace.to_string(),
        "wait": true,
    });
    let opened = world
        .call(&concierge("task-1"), Op::StartConversation, args)
        .await
        .unwrap();
    let root = id(&opened["agentSessionId"]);

    follow_up(&world, &concierge("task-1"), root).await.unwrap();

    let held = prompts_after(&world, root, 2).await;
    assert!(held[0].contains("\"Title task-1\" started you"), "{held:?}");
    assert_eq!(held[1], "Go on.");
    world.close();
}

#[tokio::test]
async fn a_waiting_follow_up_that_lost_the_start_race_waits_for_the_running_turn() {
    let world = world().await;
    let root = world.root("fake/long", None, None).await;
    let world = restarted(world);
    let (one, two) = (concierge("task-1"), concierge("task-2"));
    let args = json!({"agentSessionId": root.to_string(), "prompt": "And me.", "wait": true});
    {
        let held = world.shared.sessions.reopening(root).await;
        let mut first = pin!(follow_up(&world, &one, root));
        let mut second = pin!(world.call(&two, Op::SendFollowUp, args));
        let cx = &mut Context::from_waker(Waker::noop());
        assert!(first.as_mut().poll(cx).is_pending());
        assert!(second.as_mut().poll(cx).is_pending());
        drop(held);

        first.await.unwrap();
        let early = timeout(Duration::from_secs(2), second).await;

        assert!(early.is_err(), "the turn still runs: {early:?}");
    }
    world.close();
}

#[tokio::test]
async fn a_refused_follow_up_keeps_the_previous_task_and_the_budget() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let child = world.child(root, "fake/hello").await;
    world.settled(child).await;
    follow_up(&world, &concierge("task-1"), root).await.unwrap();
    assert_eq!(route(&world, root), Some("task-1".into()));
    spend_message_budget(&world, root);
    let second = concierge("task-2");

    let refused = {
        let held = world.shared.sessions.reopening(root).await;
        let mut pending = pin!(follow_up(&world, &second, root));
        let cx = &mut Context::from_waker(Waker::noop());
        assert!(pending.as_mut().poll(cx).is_pending());
        let seen = bridge::task_of(&world.shared, &world.origin(child));
        assert_eq!(
            seen.map(|by| by.task),
            Some("task-1".into()),
            "while pending"
        );
        world.shared.updates.set_installing_for_test(true);
        drop(held);
        pending.await
    };
    world.shared.updates.set_installing_for_test(false);

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(route(&world, root), Some("task-1".into()));
    assert_eq!(
        message_budget(&world, root),
        Err(Some(Code::DeniedQuota)),
        "a refused follow-up starts nothing over"
    );
    follow_up(&world, &second, root).await.unwrap();
    assert_eq!(route(&world, root), Some("task-2".into()));
    assert_eq!(message_budget(&world, root), Ok(()));
    world.close();
}

#[tokio::test]
async fn a_caller_that_goes_away_after_the_enqueue_still_commits_the_route_and_the_reset() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    spend_message_budget(&world, root);
    assert_eq!(message_budget(&world, root), Err(Some(Code::DeniedQuota)));
    let claim = bridge::claim(&concierge("task-1"), Spelling::Mcp);
    let commands = world.shared.sessions.commands(root).unwrap();
    let (done, answer) = oneshot::channel();
    drop(answer);
    let enqueued = commands
        .send(Command::Send {
            message: Message::text("Go on."),
            how: SendHow::Steer,
            prompt_id: None,
            armed: None,
            claim,
            done,
        })
        .await;
    assert!(enqueued.is_ok());

    world
        .until("the actor delivered the message", |shared| {
            shared.control.bridge.started.of(root).is_some()
        })
        .await;

    assert_eq!(route(&world, root), Some("task-1".into()));
    world
        .until("the budget started over", |_| {
            message_budget(&world, root).is_ok()
        })
        .await;
    world.close();
}

#[tokio::test]
async fn a_caller_that_goes_away_before_the_enqueue_records_nothing() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let origin = concierge("task-1");
    {
        let held = world.shared.sessions.reopening(root).await;
        let mut send = pin!(follow_up(&world, &origin, root));
        let cx = &mut Context::from_waker(Waker::noop());
        assert!(send.as_mut().poll(cx).is_pending());
        drop(held);
    }
    sleep(Duration::from_millis(100)).await;

    assert_eq!(route(&world, root), None);
    world.close();
}

#[tokio::test]
async fn a_live_review_a_session_owns_keeps_its_route_and_hears_no_brief_from_a_task() {
    let world = world().await;
    let owner = world.root("fake/hello", None, None).await;
    let opened = world
        .call(&world.origin(owner), Op::StartReview, json!({}))
        .await
        .unwrap();
    let review = id(&opened["agentSessionId"]);

    follow_up(&world, &concierge("task-1"), review)
        .await
        .unwrap();

    assert_eq!(route(&world, review), None);
    assert_eq!(route(&world, owner), None);
    let waited = timeout(PATIENCE, async {
        loop {
            let held = prompts(&world, review).await;
            if held.iter().any(|text| text.contains("Go on.")) {
                return held;
            }
            sleep(Duration::from_millis(20)).await;
        }
    });
    let held = waited.await.expect("the follow-up arrives");
    assert_eq!(last_briefed(&held), None, "{held:?}");
    world.close();
}

/// Every Session the fixture's Workspace records.
fn sessions_of(world: &World) -> Vec<SessionId> {
    world.shared.state.records().workspaces[&world.workspace]
        .workspace
        .sessions
        .keys()
        .copied()
        .collect()
}

/// The Session of the fixture's Workspace that is not among `known`, if one
/// is recorded.
fn session_beyond(world: &World, known: &[SessionId]) -> Option<SessionId> {
    sessions_of(world)
        .into_iter()
        .find(|session| !known.contains(session))
}

#[tokio::test]
async fn a_task_that_starts_a_root_is_recorded_before_another_tasks_follow_up_can_commit() {
    let slow = FakeConfig {
        start_delay: Some(Duration::from_secs(1)),
        ..fake()
    };
    let world = world_with_fake(slow).await;
    let known = sessions_of(&world);
    let args = json!({
        "prompt": "Work on it.",
        "model": "fake/hello",
        "workspaceId": world.workspace.to_string(),
    });
    let opening = concierge("task-1");
    let open = world.call(&opening, Op::StartConversation, args);
    let racer = async {
        let new = timeout(PATIENCE, async {
            loop {
                if let Some(new) = session_beyond(&world, &known) {
                    return new;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(route(&world, new), Some("task-1".into()), "while it starts");
        let reply = follow_up(&world, &concierge("task-2"), new).await;
        (new, reply)
    };

    let (opened, (new, reply)) = tokio::join!(open, racer);

    assert!(opened.is_ok() && reply.is_ok(), "{opened:?} {reply:?}");
    assert_eq!(
        route(&world, new),
        Some("task-2".into()),
        "the later follow-up is the reply target, not the starter"
    );
    let held = prompts_after(&world, new, 2).await;
    assert_eq!(last_briefed(&held), Some("Title task-2".into()), "{held:?}");
    world.close();
}

#[tokio::test]
async fn a_task_leaves_the_users_own_review_alone_while_memory_is_shared() {
    let world = world().await;
    let config = world.shared.state.user_config();
    world.shared.state.set_user_config(UserConfig {
        shared_memory: true,
        ..config
    });
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace: world.workspace,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };
    let review = Lineage {
        spawn: Some(SpawnKind::Review),
        ..Lineage::ROOT
    };
    let started = sessions::start_on(&world.shared, new, None, review).await;
    let Ok(Response::SessionStarted { summary }) = started else {
        panic!("{started:?}");
    };

    let opened = world
        .call(
            &concierge("task-1"),
            Op::StartReview,
            json!({"workspaceId": world.workspace.to_string()}),
        )
        .await
        .unwrap();

    assert_eq!(opened["reused"], false, "{opened}");
    assert_ne!(id(&opened["agentSessionId"]), summary.id);
    world.close();
}
