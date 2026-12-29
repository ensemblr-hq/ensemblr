//! Exact accepted-prompt waits on the real Session actor.
use super::concierge_steer::{concierge, queued_prompt};
use super::{PATIENCE, fake, world_with_fake};
use crate::{ops, sessions};
use ensemblr_control::Op;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_protocol::Request;
use serde_json::json;
use std::path::Path;
use std::pin::pin;
use std::task::{Context, Waker};
use tokio::time::timeout;
#[tokio::test]
async fn take_edit_and_clear_wake_removed_prompt() {
    for removal in ["edit", "take", "clear"] {
        removed_prompt(removal).await;
    }
}

/// Removes a queued follow-up using `removal`, asserting its caller receives an explicit interruption.
async fn removed_prompt(removal: &str) {
    let world = world_with_fake(FakeConfig {
        steers: false,
        ..fake()
    })
    .await;
    let root = world.root("fake/long", None, Some("Work.")).await;
    let feed = world.shared.live.hub.session(root).unwrap();
    timeout(PATIENCE, async {
        while feed.summary().last_line != "Working." {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("first turn reaches the Harness");
    {
        let origin = concierge("waiting-task");
        let mut waiting = pin!(world.call(
            &origin,
            Op::SendFollowUp,
            json!({"agentSessionId": root.to_string(), "prompt": "Waiting", "wait": true})
        ));
        wait_pending(&mut waiting, "the queued message", || {
            !feed.detail().queue.is_empty()
        })
        .await;
        let prompt = queued_prompt(&world, root);
        let request = removal_request(removal, root, prompt);
        ops::handle(&world.shared, request).await.unwrap();
        let result = timeout(PATIENCE, waiting).await.unwrap().unwrap();
        assert_eq!(result["result"], "interrupted", "{removal}: {result}");
        assert_eq!(result["delivered"], "queued");
        assert_eq!(
            result["note"],
            "Your message was removed from the queue before it was sent."
        );
        assert!(result.get("report").is_none());
        if removal != "clear" {
            assert!(super::super::turn_open(&world.shared, root));
        }
    }
    world.close();
}

/// Drives `waiting` until `ready` holds for the barrier `what`. Panics when
/// `waiting` answers first, or after the fixture's cap.
async fn wait_pending(
    waiting: &mut std::pin::Pin<&mut impl Future<Output = ensemblr_control::Reply>>,
    what: &str,
    ready: impl Fn() -> bool,
) {
    let result = timeout(PATIENCE, async {
        while !ready() {
            tokio::select! {
                result = waiting.as_mut() => panic!("a predecessor released the wait: {result:?}"),
                () = tokio::task::yield_now() => {}
            }
        }
        if let std::task::Poll::Ready(reply) = waiting
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            panic!("a predecessor released the wait at {what}: {reply:?}");
        }
    })
    .await;
    assert!(result.is_ok(), "never reached {what}");
}

/// Builds five turns whose distinct reports are followed by explicit approval barriers.
async fn gated_world() -> super::World {
    let mut lines = Vec::new();
    for (number, text) in ["First", "Second", "Third", "Own report", "Successor"]
        .into_iter()
        .enumerate()
    {
        lines.push(json!({"step": "text", "literal": text}).to_string());
        lines.push(json!({"step":"tool", "name":"Write", "input":{"file_path":format!("gate-{number}.txt"), "content":"gate"}, "result":"ok", "permission":{"wait_ms":30_000_000,"on_timeout":"deny"}}).to_string());
        lines.push(json!({"step":"end"}).to_string());
    }
    let script = Script::parse(Path::new("exact.jsonl"), &lines.join("\n")).unwrap();
    let world = world_with_fake(FakeConfig {
        steers: false,
        ..FakeConfig::new([("exact".into(), script)].into())
    })
    .await;
    ops::handle(
        &world.shared,
        Request::SetPermissionMode {
            workspace: world.workspace,
            mode: Some(ensemblr_core::permission::PermissionMode::ApprovalRequired),
        },
    )
    .await
    .unwrap();
    world
}

/// Allows `session`'s current approval in `world`, returning its stable request id.
async fn allow_gate(world: &super::World, session: ensemblr_core::SessionId) -> String {
    let feed = world.shared.live.hub.session(session).unwrap();
    let request = feed.detail().approvals[0].request.clone();
    ops::handle(
        &world.shared,
        Request::AnswerApproval {
            session,
            request: request.clone(),
            answer: ensemblr_core::permission::ApprovalAnswer::Allow,
        },
    )
    .await
    .unwrap();
    request
}

#[tokio::test]
async fn wait_skips_two_predecessors_and_a_fast_successor() {
    let world = gated_world().await;
    let root = queued_predecessors(&world).await;
    let feed = world.shared.live.hub.session(root).unwrap();
    {
        let origin = concierge("waiting-task");
        let mut waiting = pin!(world.call(
            &origin,
            Op::SendFollowUp,
            json!({"agentSessionId":root.to_string(),"prompt":"Own prompt","wait":true})
        ));
        wait_pending(&mut waiting, "three queued prompts", || {
            feed.detail().queue.len() == 3
        })
        .await;
        for expected in ["Second", "Third", "Own report"] {
            let previous = allow_gate(&world, root).await;
            wait_pending(&mut waiting, expected, || {
                feed.summary().last_line == expected
                    && feed
                        .detail()
                        .approvals
                        .iter()
                        .any(|approval| approval.request != previous)
            })
            .await;
        }
        finish_successor(&world, root).await;
        let result = waiting.await.unwrap();
        assert_eq!(result["result"], "completed", "{result}");
        assert_eq!(result["report"], "Own report", "{result}");
    }
    world.close();
}

#[tokio::test]
async fn a_predecessor_signal_stays_available_after_acceptance() {
    let journal = ensemblr_fake_harness::FakeJournal::default();
    let world = world_with_fake(FakeConfig {
        journal: Some(journal.clone()),
        ..fake()
    })
    .await;
    let parent = world.root("fake/hello", None, None).await;
    let child = world.child(parent, "fake/long").await;
    let feed = world.shared.live.hub.session(child).unwrap();
    timeout(PATIENCE, async {
        while feed.summary().last_line != "Working." {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    world
        .call(
            &world.origin(child),
            Op::NotifyOrchestrator,
            json!({"reason": "blocked", "message": "Earlier signal"}),
        )
        .await
        .unwrap();
    {
        let origin = world.origin(parent);
        let mut waiting = pin!(world.call(
            &origin,
            Op::SendFollowUp,
            json!({"agentSessionId": child.to_string(), "prompt": "Continue", "wait": true})
        ));
        wait_pending(&mut waiting, "the Harness takes the steer", || journal.calls().iter().any(|call|
            matches!(call, ensemblr_fake_harness::FakeCall::Steer { session, .. } if session.uuid() == child.uuid()))).await;
        actor_barrier(&world, child).await;
        super::super::steered(&world.shared, parent);
        let result = waiting.await.unwrap();
        assert_eq!(result["result"], "interrupted", "{result}");
        let answer = world
            .call(
                &world.origin(parent),
                Op::WaitForAgents,
                json!({"targets": [child.to_string()], "timeoutMs": 0}),
            )
            .await
            .unwrap();
        assert_eq!(
            answer["completed"][0]["signal"]["message"],
            "Earlier signal"
        );
    }
    world.close();
}

/// Builds the protocol operation that removes `prompt` from `root` using `removal`.
fn removal_request(
    removal: &str,
    root: ensemblr_core::SessionId,
    prompt: ensemblr_core::message::PromptId,
) -> Request {
    match removal {
        "take" => Request::TakeQueued {
            session: root,
            prompt_id: prompt,
            take: ensemblr_core::message::TakeId::from_uuid(uuid::Uuid::now_v7()),
        },
        "clear" => Request::CloseSession { session: root },
        _ => Request::EditQueue {
            session: root,
            queue: Vec::new(),
            prompt_ids: Vec::new(),
            base: vec![prompt],
        },
    }
}

/// Opens the first gated turn in `world` and queues two predecessors, returning its Session.
async fn queued_predecessors(world: &super::World) -> ensemblr_core::SessionId {
    let root = world.root("fake/exact", None, Some("Initial prompt")).await;
    let feed = world.shared.live.hub.session(root).unwrap();
    timeout(PATIENCE, async {
        while feed.detail().approvals.is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    for text in ["Second prompt", "Third prompt"] {
        sessions::send_agent(
            &world.shared,
            root,
            Message::text(text),
            SendHow::Queue,
            None,
        )
        .await
        .unwrap();
    }
    root
}

/// Releases `root`'s held own turn in `world` and finishes a queued successor before its caller polls.
async fn finish_successor(world: &super::World, root: ensemblr_core::SessionId) {
    let feed = world.shared.live.hub.session(root).unwrap();
    sessions::send_agent(
        &world.shared,
        root,
        Message::text("Later prompt"),
        SendHow::Queue,
        None,
    )
    .await
    .unwrap();
    let previous = allow_gate(world, root).await;
    timeout(PATIENCE, async {
        while !feed
            .detail()
            .approvals
            .iter()
            .any(|approval| approval.request != previous)
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(feed.summary().last_line, "Successor");
    allow_gate(world, root).await;
    timeout(PATIENCE, async {
        while super::super::turn_open(&world.shared, root) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

/// Waits for `session` in `world` to finish its preceding send command before returning.
async fn actor_barrier(world: &super::World, session: ensemblr_core::SessionId) {
    let (done, ready) = tokio::sync::oneshot::channel();
    world
        .shared
        .sessions
        .commands(session)
        .unwrap()
        .send(sessions::Command::Brief {
            text: String::new(),
            done,
        })
        .await
        .unwrap();
    ready.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_closed_turn_snapshot_is_bound_owned_and_fresh() {
    let world = super::world().await;
    let session = ensemblr_core::SessionId::from_uuid(uuid::Uuid::now_v7());
    let waiting = super::super::wait::register(&world.shared, session, &concierge("waiting-task"));
    super::super::turn(&world.shared, session, true);
    let predecessor = super::super::turn_closed(&world.shared, session, 11, 40).unwrap();
    assert_eq!(predecessor.tasks, [] as [String; 0]);
    super::super::turn(&world.shared, session, true);
    super::super::accepted(&world.shared, session, Some(waiting.prompt_id()), 12);
    let closed = super::super::turn_closed(&world.shared, session, 12, 72).unwrap();
    drop(waiting);
    assert_eq!((closed.turn, closed.before), (12, 73));
    assert_eq!(closed.tasks, ["waiting-task"]);
    assert!(super::super::turn_closed(&world.shared, session, 12, 72).is_none());
    world.close();
}
