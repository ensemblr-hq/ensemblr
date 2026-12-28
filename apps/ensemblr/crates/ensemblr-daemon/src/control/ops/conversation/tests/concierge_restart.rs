//! Reply targets and delivered briefs across daemon restarts.
use super::concierge_steer::{concierge, prompts};
use super::{id, restarted, world};
use crate::control::bridge::{self, StartedBy};
use crate::ops;
use ensemblr_control::Op;
use ensemblr_protocol::Request;
use serde_json::json;

#[tokio::test]
async fn a_restart_keeps_the_reply_target() {
    let world = world().await;
    let version = world
        .shared
        .state
        .store()
        .read(|sql| Ok(sql.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))?))
        .unwrap();
    let opened = world.call(&concierge("task-1"), Op::StartConversation,
        json!({"workspaceId": world.workspace.to_string(), "model": "fake/hello", "prompt": "Go", "wait": true})).await.unwrap();
    let root = id(&opened["agentSessionId"]);
    let world = restarted(world);
    assert_eq!(
        world.shared.control.bridge.started.of(root),
        Some(StartedBy {
            task: "task-1".to_owned(),
            title: "Title task-1".to_owned(),
        })
    );
    let reopened_version = world
        .shared
        .state
        .store()
        .read(|sql| Ok(sql.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))?))
        .unwrap();
    assert_eq!(version, reopened_version);
    world.close();
}

#[tokio::test]
async fn a_tasks_review_is_told_who_opened_it() {
    let world = world().await;
    let opened = world
        .call(
            &concierge("task-1"),
            Op::StartReview,
            json!({"workspaceId": world.workspace.to_string()}),
        )
        .await
        .unwrap();
    let review = id(&opened["agentSessionId"]);
    let messages = prompts(&world, review).await;
    assert!(
        messages[0].contains("The Concierge Task \"Title task-1\" started you."),
        "{messages:?}"
    );
    assert!(messages[0].contains("message_concierge"), "{messages:?}");
    world.close();
}

#[tokio::test]
async fn a_sub_agent_keeps_message_concierge_after_a_restart() {
    let world = world().await;
    let opened = world.call(&concierge("task-1"), Op::StartConversation,
        json!({"workspaceId": world.workspace.to_string(), "model": "fake/hello", "prompt": "Go", "wait": true})).await.unwrap();
    let root = id(&opened["agentSessionId"]);
    let child = world.child(root, "fake/hello").await;
    let world = restarted(world);
    let origin = world.origin(child);
    let audience = ensemblr_control::Audience {
        concierge_tree: bridge::task_of(&world.shared, &origin).is_some(),
        ..ensemblr_control::policy::audience(&origin)
    };
    assert!(ensemblr_control::policy::listed(
        &audience,
        Op::MessageConcierge
    ));
    assert_eq!(
        bridge::task_of(&world.shared, &origin).unwrap().task,
        "task-1"
    );
    world.close();
}

#[tokio::test]
async fn a_briefed_root_is_not_briefed_again_after_a_restart() {
    let world = world().await;
    let opened = world.call(&concierge("task-1"), Op::StartConversation,
        json!({"workspaceId": world.workspace.to_string(), "model": "fake/hello", "prompt": "Go", "wait": true})).await.unwrap();
    let root = id(&opened["agentSessionId"]);
    let world = restarted(world);
    world
        .call(
            &concierge("task-1"),
            Op::SendFollowUp,
            json!({"agentSessionId": root.to_string(), "prompt": "Again", "wait": true}),
        )
        .await
        .unwrap();
    let messages = prompts(&world, root).await;
    assert_eq!(messages.last().unwrap(), "Again");
    world.close();
}

#[tokio::test]
async fn a_sessions_review_is_not_told_a_concierge_task_opened_it() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let opened = world
        .call(&world.origin(root), Op::StartReview, json!({}))
        .await
        .unwrap();
    let review = id(&opened["agentSessionId"]);
    let messages = prompts(&world, review).await;
    assert!(!messages[0].contains("The Concierge Task"), "{messages:?}");
    world.close();
}

#[tokio::test]
async fn deleting_a_workspace_deletes_its_reply_targets() {
    let world = world().await;
    let opened = world.call(&concierge("task-1"), Op::StartConversation,
        json!({"workspaceId": world.workspace.to_string(), "model": "fake/hello", "prompt": "Go", "wait": true})).await.unwrap();
    let root = id(&opened["agentSessionId"]);
    ops::handle(
        &world.shared,
        Request::DeleteWorkspace {
            workspace: world.workspace,
        },
    )
    .await
    .unwrap();
    assert_eq!(world.shared.control.bridge.started.of(root), None);
    let saved = world
        .shared
        .state
        .store()
        .read(|sql| crate::store::local_setting(sql, &format!("concierge_reply/{root}")))
        .unwrap();
    assert_eq!(saved, None);
    world.close();
}
