//! What a Concierge Task may do to the trees it reaches (PS-425, ADR 0253):
//! resume a stopped root and reopen a closed one but not a stopped
//! sub-agent, start a message budget over with each follow-up, and adopt a
//! review whose starter is unknown.

use ensemblr_control::{Code, Op, Origin, OriginKind};
use ensemblr_core::SessionId;
use ensemblr_core::control::Lineage;
use ensemblr_policy::Spelling;
use ensemblr_protocol::{Request, Response};
use serde_json::json;

use super::{World, code, config, id, world};
use crate::control::bridge::StartedBy;
use crate::ops;
use crate::shared::Shared;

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

#[tokio::test]
async fn two_tasks_steering_one_root_leave_one_recorded_task() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let (first, second) = (concierge("task-1"), concierge("task-2"));

    let (one, two) = tokio::join!(
        follow_up(&world, &first, root),
        follow_up(&world, &second, root)
    );

    assert!(one.is_ok() && two.is_ok(), "{one:?} {two:?}");
    let recorded = world
        .shared
        .control
        .bridge
        .started
        .of(root)
        .map(|by| by.task);
    assert!(
        matches!(recorded.as_deref(), Some("task-1" | "task-2")),
        "{recorded:?}"
    );
    world.close();
}
