//! What a Concierge Task may do to the trees it reaches (PS-425, ADR 0253):
//! resume a stopped root and reopen a closed one but not a stopped
//! sub-agent, become the reply target of a root and start its message budget
//! over when the root's Session accepts a follow-up, and adopt a review whose
//! starter is unknown.

use std::pin::pin;
use std::task::{Context, Waker};

use ensemblr_control::guardrails::Spend;
use ensemblr_control::{Code, Op, Origin, OriginKind};
use ensemblr_core::SessionId;
use ensemblr_core::config::control::ControlConfig;
use ensemblr_core::control::Lineage;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::timeline::EntryKind;
use ensemblr_policy::Spelling;
use ensemblr_protocol::{Request, Response};
use serde_json::json;
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

use super::{PATIENCE, World, code, config, id, world};
use crate::control::bridge::{self, StartedBy};
use crate::control::dispatch::spend;
use crate::control::ledger::{self, Ask};
use crate::sessions::Command;
use crate::shared::Shared;
use crate::{ops, sessions};

/// The origin of a Concierge Task token for `task`.
fn concierge(task: &str) -> Origin {
    Origin {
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
        kind: OriginKind::Bridge,
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Mcp,
    }
}

/// The same daemon state reopened, so every Session is stopped.
fn restarted(world: World) -> World {
    let workspace = world.workspace;
    let temp = world.close();
    let shared = Shared::open(config(temp.path())).unwrap();
    World {
        temp,
        shared,
        workspace,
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
async fn prompts(world: &World, session: SessionId) -> Vec<String> {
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
            sleep(std::time::Duration::from_millis(20)).await;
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
fn message_budget(world: &World, session: SessionId) -> Result<(), Option<Code>> {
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

#[tokio::test]
async fn two_tasks_steering_one_root_leave_the_last_brief_naming_the_recorded_task() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let (first, second) = (concierge("task-1"), concierge("task-2"));

    let (one, two) = tokio::join!(
        follow_up(&world, &first, root),
        follow_up(&world, &second, root)
    );

    assert!(one.is_ok() && two.is_ok(), "{one:?} {two:?}");
    let held = prompts_after(&world, root, 2).await;
    let recorded = world.shared.control.bridge.started.of(root).unwrap();
    assert_eq!(
        last_briefed(&held),
        Some(recorded.title),
        "the root reports to the Task its last brief names: {held:?}"
    );
    world.close();
}

#[tokio::test]
async fn a_refused_follow_up_keeps_the_previous_task_and_the_budget() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let started = &world.shared.control.bridge.started;
    follow_up(&world, &concierge("task-1"), root).await.unwrap();
    assert_eq!(started.of(root).map(|by| by.task), Some("task-1".into()));
    spend_message_budget(&world, root);

    world.shared.updates.set_installing_for_test(true);
    let refused = follow_up(&world, &concierge("task-2"), root).await;
    world.shared.updates.set_installing_for_test(false);

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(started.of(root).map(|by| by.task), Some("task-1".into()));
    assert_eq!(
        message_budget(&world, root),
        Err(Some(Code::DeniedQuota)),
        "a refused follow-up starts nothing over"
    );
    follow_up(&world, &concierge("task-2"), root).await.unwrap();
    assert_eq!(started.of(root).map(|by| by.task), Some("task-2".into()));
    assert_eq!(message_budget(&world, root), Ok(()));
    world.close();
}

#[tokio::test]
async fn a_caller_that_goes_away_after_the_enqueue_still_commits_the_route_and_the_reset() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    spend_message_budget(&world, root);
    assert_eq!(message_budget(&world, root), Err(Some(Code::DeniedQuota)));
    let claim = bridge::claim(&concierge("task-1"), Spelling::Mcp).unwrap();
    let commands = world.shared.sessions.commands(root).unwrap();
    let (done, answer) = oneshot::channel();
    drop(answer);
    let enqueued = commands
        .send(Command::Send {
            message: Message::text("Go on."),
            how: SendHow::Steer,
            prompt_id: None,
            armed: None,
            claim: Some(claim),
            done,
        })
        .await;
    assert!(enqueued.is_ok());

    world
        .until("the actor accepted the message", |shared| {
            shared.control.bridge.started.of(root).is_some()
        })
        .await;

    assert_eq!(
        world
            .shared
            .control
            .bridge
            .started
            .of(root)
            .map(|by| by.task),
        Some("task-1".into())
    );
    assert_eq!(message_budget(&world, root), Ok(()));
    world.close();
}

#[tokio::test]
async fn a_caller_that_goes_away_before_the_enqueue_records_nothing() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let claim = bridge::claim(&concierge("task-1"), Spelling::Mcp).unwrap();
    {
        let mut send = pin!(sessions::send_claiming(
            &world.shared,
            root,
            Message::text("Go on."),
            SendHow::Steer,
            claim
        ));
        let held = world.shared.sessions.reopening(root).await;
        let cx = &mut Context::from_waker(Waker::noop());
        assert!(send.as_mut().poll(cx).is_pending());
        drop(held);
    }
    sleep(std::time::Duration::from_millis(100)).await;

    assert_eq!(world.shared.control.bridge.started.of(root), None);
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
    let started = &world.shared.control.bridge.started;

    follow_up(&world, &concierge("task-1"), review)
        .await
        .unwrap();

    assert_eq!(started.of(review), None);
    assert_eq!(started.of(owner), None);
    let held = prompts_after(&world, review, 1).await;
    assert_eq!(last_briefed(&held), None, "{held:?}");
    assert!(held.iter().any(|text| text.contains("Go on.")), "{held:?}");
    world.close();
}

/// The Session of the fixture's Workspace that is not among `known`, if one
/// is recorded.
fn session_beyond(world: &World, known: &[SessionId]) -> Option<SessionId> {
    let records = world.shared.state.records();
    let sessions = &records.workspaces[&world.workspace].workspace.sessions;
    sessions
        .keys()
        .find(|session| !known.contains(session))
        .copied()
}

#[tokio::test]
async fn a_task_that_starts_a_root_is_recorded_before_another_tasks_follow_up_can_commit() {
    let world = world().await;
    let known: Vec<SessionId> = world.shared.state.records().workspaces[&world.workspace]
        .workspace
        .sessions
        .keys()
        .copied()
        .collect();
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
        let reply = follow_up(&world, &concierge("task-2"), new).await;
        (new, reply)
    };

    let (opened, (new, reply)) = tokio::join!(open, racer);

    assert!(opened.is_ok() && reply.is_ok(), "{opened:?} {reply:?}");
    assert_eq!(
        world
            .shared
            .control
            .bridge
            .started
            .of(new)
            .map(|by| by.task),
        Some("task-2".into()),
        "the later follow-up is the reply target, not the starter"
    );
    let held = prompts_after(&world, new, 2).await;
    assert_eq!(last_briefed(&held), Some("Title task-2".into()), "{held:?}");
    world.close();
}
