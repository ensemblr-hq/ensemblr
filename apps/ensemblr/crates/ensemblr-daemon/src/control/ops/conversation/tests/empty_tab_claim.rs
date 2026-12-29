//! Atomic ownership of an empty tab until its first message is accepted.

use super::{PATIENCE, call, code, id, world};
use crate::state::lock;
use crate::workspaces::pause::{Pause, PauseAt};
use ensemblr_control::{Code, Op};
use serde_json::json;
use std::sync::Arc;
use tokio::time::timeout;

#[tokio::test]
async fn only_one_start_changes_an_empty_tab() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let origin = world.origin(root);
    let opened = world
        .call(&origin, Op::SpawnChatTab, json!({}))
        .await
        .unwrap();
    let tab = id(&opened["chatTabId"]);
    let pause = Pause {
        at: PauseAt::AfterSendChecks,
        ..Pause::default()
    };
    *lock(&world.shared.creation_pause) = Some(pause.clone());
    let first = tokio::spawn(call(
        Arc::clone(&world.shared),
        origin.clone(),
        Op::StartConversation,
        json!({"chatTabId": tab.to_string(), "title": "First", "prompt": "First", "model": "fake/hello"}),
    ));
    timeout(PATIENCE, pause.reached.notified()).await.unwrap();
    let second = timeout(std::time::Duration::from_secs(2), world.call(&origin, Op::StartConversation,
        json!({"chatTabId": tab.to_string(), "title": "Second", "prompt": "Second", "model": "fake/long", "afkMode": true}))).await;
    pause.resume.notify_one();
    assert!(first.await.unwrap().is_ok());
    let second = second.expect("the contender must be refused without waiting for the owner");
    assert_eq!(code(&second), Some(Code::DeniedScope), "{second:?}");
    assert!(second.unwrap_err().error.contains("Leave out `chatTabId`"));
    assert_eq!(world.record(tab).name.as_deref(), Some("First"));
    assert_eq!(world.record(tab).model.as_deref(), Some("fake/hello"));
    assert!(!world.record(tab).modes.afk);
    world.close();
}

#[tokio::test]
async fn failed_start_releases_tab_for_retry() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let origin = world.origin(root);
    let opened = world
        .call(&origin, Op::SpawnChatTab, json!({}))
        .await
        .unwrap();
    let tab = id(&opened["chatTabId"]);
    let failed = world
        .call(
            &origin,
            Op::StartConversation,
            json!({"chatTabId": tab.to_string(), "prompt": "Failed", "model": "fake/unstartable"}),
        )
        .await;
    assert!(failed.is_err(), "{failed:?}");
    assert!(world.shared.sessions.commands(tab).is_none());
    assert_eq!(
        world.shared.live.hub.session(tab).unwrap().summary().queued,
        0
    );
    assert!(crate::sessions::unused(&world.shared, tab).await.unwrap());
    let retried = world
        .call(
            &origin,
            Op::StartConversation,
            json!({"chatTabId": tab.to_string(), "prompt": "Retry", "model": "fake/hello"}),
        )
        .await
        .unwrap();
    assert_eq!(id(&retried["agentSessionId"]), tab);
    world.close();
}

#[tokio::test]
async fn cancelled_start_releases_tab_for_retry() {
    let world = world().await;
    let root = world.root("fake/hello", None, None).await;
    let origin = world.origin(root);
    let opened = world
        .call(&origin, Op::SpawnChatTab, json!({}))
        .await
        .unwrap();
    let tab = id(&opened["chatTabId"]);
    let pause = Pause {
        at: PauseAt::AfterSendChecks,
        ..Pause::default()
    };
    *lock(&world.shared.creation_pause) = Some(pause.clone());
    let first = tokio::spawn(call(
        Arc::clone(&world.shared),
        origin.clone(),
        Op::StartConversation,
        json!({"chatTabId": tab.to_string(), "prompt": "Cancelled", "model": "fake/hello"}),
    ));
    timeout(PATIENCE, pause.reached.notified()).await.unwrap();
    first.abort();
    assert!(first.await.unwrap_err().is_cancelled());
    assert!(world.shared.sessions.commands(tab).is_none());
    assert_eq!(
        world.shared.live.hub.session(tab).unwrap().summary().queued,
        0
    );
    assert!(crate::sessions::unused(&world.shared, tab).await.unwrap());
    let retried = world
        .call(
            &origin,
            Op::StartConversation,
            json!({"chatTabId": tab.to_string(), "prompt": "Retry", "model": "fake/hello"}),
        )
        .await
        .unwrap();
    assert_eq!(id(&retried["agentSessionId"]), tab);
    world.close();
}
