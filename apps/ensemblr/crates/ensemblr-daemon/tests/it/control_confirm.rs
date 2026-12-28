//! Phase 12's confirmations through the socket, on the fake Harness: a
//! control write under Approval required reaches the app's control
//! subscription, the asking Session needs the user meanwhile (its Needs
//! you mark), and the app's answer runs the call or refuses it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::PATIENCE;

use crate::control_conversations::{control, with};
use crate::support::control::tool_results;
use crate::support::sessions::{Follow, World};
use ensemblr_client::{ControlEvent, ControlFeed, SessionState};
use ensemblr_core::permission::PermissionMode;
use ensemblr_fake_harness::FakeConfig;
use ensemblr_protocol::{ConfirmationKind, PendingConfirmation};
use tokio::time::timeout;

/// The fake, making its control calls, with a script `status` that sets
/// the Workspace's status to done.
fn status() -> FakeConfig {
    let step = control(
        "set_workspace_status",
        &serde_json::json!({"status": "done"}),
    );
    with(&[("status", &step)])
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
        let event = timeout(PATIENCE, control.next()).await.unwrap().unwrap();
        assert!(matches!(event, ControlEvent::Confirmations(_)), "{event:?}");
    };
    assert_eq!(confirmation.session, Some(session));
    assert_eq!(confirmation.workspace, Some(world.workspace));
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

#[tokio::test]
async fn an_approved_confirmation_runs_the_call_and_the_session_stops_needing_you() {
    let (world, mut follow, mut control, confirmation) = asked().await;

    world
        .client
        .answer_confirmation(confirmation.id, true)
        .await
        .unwrap();

    follow.until_idle().await;
    let [(answer, failed)] = tool_results(&follow).try_into().unwrap();
    assert!(!failed && answer.contains("done"), "{answer}");
    let event = timeout(PATIENCE, control.next()).await.unwrap().unwrap();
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
    let [(refused, failed)] = tool_results(&follow).try_into().unwrap();
    assert!(failed && refused.contains("denied-permission"), "{refused}");
    world.shutdown().await;
}
