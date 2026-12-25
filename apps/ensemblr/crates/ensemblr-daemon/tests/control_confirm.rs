//! Phase 12's confirmations through the socket, on the fake Harness: a
//! control write under Approval required reaches the app's control
//! subscription, the asking Session needs the user meanwhile (its Needs
//! you mark), and the app's answer runs the call or refuses it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_client::{ControlEvent, ControlFeed, SessionState};
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::timeline::EntryKind;
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_protocol::{ConfirmationKind, PendingConfirmation};
use support::sessions::{Follow, World, fake};
use tokio::time::timeout;

/// The fake, making its control calls, with a script `status` that sets
/// the Workspace's status to done.
fn status() -> FakeConfig {
    let step = serde_json::json!({
        "step": "tool",
        "name": "mcp__ensemblr__ensemblr_set_workspace_status",
        "input": {"status": "done"},
        "result": "scripted",
        "permission": {"wait_ms": 30_000_000, "on_timeout": "deny"},
    })
    .to_string();
    let mut config = fake(1000.0);
    config.control_calls = true;
    let script = Script::parse(Path::new("status.jsonl"), &step).unwrap();
    Arc::make_mut(&mut config.scripts).insert("status".to_owned(), script);
    config
}

/// A daemon in Approval required, its Session asking to set the status,
/// and the confirmation it raised, as the app sees it.
async fn asked() -> (World, Follow, ControlFeed, PendingConfirmation) {
    let world = World::new(status(), None).await;
    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let mut control = world.client.subscribe_control().await.unwrap();
    let session = world.open("status", "Mark it done.").await.id;
    let mut follow = world.follow(session).await;
    let confirmation = loop {
        if let Some(waiting) = control.pending().first() {
            break waiting.clone();
        }
        let event = timeout(Duration::from_secs(20), control.next())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(event, ControlEvent::Confirmations(_)), "{event:?}");
    };
    assert_eq!(confirmation.session, Some(session));
    assert_eq!(confirmation.workspace, world.workspace);
    assert_eq!(
        confirmation.kind,
        ConfirmationKind::ControlWrite {
            op: "setWorkspaceStatus".to_owned()
        }
    );
    follow
        .until(|view| view.summary.state == SessionState::AwaitingApproval)
        .await;
    (world, follow, control, confirmation)
}

/// The outputs of `follow`'s tool results, in order.
fn results(follow: &Follow) -> Vec<(String, bool)> {
    follow
        .kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            EntryKind::ToolResult {
                output, is_error, ..
            } => Some((output.clone(), *is_error)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn an_approved_confirmation_runs_the_call_and_the_session_stops_needing_you() {
    let (world, mut follow, mut control, confirmation) = asked().await;

    world
        .client
        .answer_confirmation(confirmation.id, true)
        .await
        .unwrap();

    follow.until_idle().await;
    let [(answer, failed)] = results(&follow).try_into().unwrap();
    assert!(!failed && answer.contains("done"), "{answer}");
    let event = timeout(Duration::from_secs(20), control.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(event, ControlEvent::Confirmations(Vec::new()));
    assert!(
        world
            .client
            .answer_confirmation(confirmation.id, true)
            .await
            .is_err(),
        "an answered confirmation is gone"
    );
    world.shutdown().await;
}

#[tokio::test]
async fn a_declined_confirmation_refuses_the_call() {
    let (world, mut follow, _control, confirmation) = asked().await;

    world
        .client
        .answer_confirmation(confirmation.id, false)
        .await
        .unwrap();

    follow.until_idle().await;
    let [(refused, failed)] = results(&follow).try_into().unwrap();
    assert!(failed && refused.contains("denied-permission"), "{refused}");
    world.shutdown().await;
}
