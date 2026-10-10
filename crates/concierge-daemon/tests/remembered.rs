//! A new Task starts with the Access level and Approval mode the user last
//! switched a Task to (ADR 0032), driven through `concierge-client` with
//! the fake `claude` from phase 2. Nothing here starts a `claude` below
//! Full access, so the sandbox is a stand-in that never runs.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{ClientError, FailureKind};
use concierge_core::{AccessLevel, ApprovalMode};
use support::{Fake, HANDSHAKE, Harness};

/// A daemon with a sandbox, so every level can be chosen.
fn harness() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn with_nothing_remembered_a_new_task_starts_at_full_access_and_ask() {
    let harness = harness();
    let client = harness.client().await;

    let task = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(task.access, AccessLevel::FullAccess);
    assert_eq!(task.approval_mode, ApprovalMode::Ask);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_task_starts_with_the_access_level_and_approval_mode_the_user_last_chose() {
    let harness = harness();
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();

    client
        .set_access_level(first.id, AccessLevel::HomeAccess)
        .await
        .unwrap();
    client
        .set_approval_mode(first.id, ApprovalMode::Auto)
        .await
        .unwrap();
    let next = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(next.access, AccessLevel::HomeAccess);
    assert_eq!(next.approval_mode, ApprovalMode::Auto);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_remembered_access_level_and_approval_mode_survive_a_daemon_restart() {
    let mut harness = harness();
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_access_level(first.id, AccessLevel::FolderAccess)
        .await
        .unwrap();
    client
        .set_approval_mode(first.id, ApprovalMode::Auto)
        .await
        .unwrap();
    drop(client);

    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let next = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(next.access, AccessLevel::FolderAccess);
    assert_eq!(next.approval_mode, ApprovalMode::Auto);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_created_with_explicit_values_keeps_them_and_they_are_not_remembered() {
    let harness = harness();
    let client = harness.client().await;

    let explicit = client
        .create_task_at(AccessLevel::Sandboxed, ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap();
    let next = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(explicit.access, AccessLevel::Sandboxed);
    assert_eq!(explicit.approval_mode, ApprovalMode::Auto);
    assert_eq!(next.access, AccessLevel::FullAccess);
    assert_eq!(next.approval_mode, ApprovalMode::Ask);
}

#[tokio::test(flavor = "multi_thread")]
async fn explicit_values_win_over_the_remembered_ones() {
    let harness = harness();
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_access_level(first.id, AccessLevel::HomeAccess)
        .await
        .unwrap();
    client
        .set_approval_mode(first.id, ApprovalMode::Auto)
        .await
        .unwrap();

    let explicit = client.create_task(ApprovalMode::Ask).await.unwrap();
    let only_mode = client
        .create_task_holding(
            None,
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap();

    assert_eq!(explicit.access, AccessLevel::FullAccess);
    assert_eq!(explicit.approval_mode, ApprovalMode::Ask);
    assert_eq!(only_mode.access, AccessLevel::HomeAccess);
    assert_eq!(only_mode.approval_mode, ApprovalMode::Ask);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_the_task_refuses_is_not_remembered() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();

    let refused = client
        .set_access_level(first.id, AccessLevel::HomeAccess)
        .await;
    let next = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert!(refused.is_err());
    assert_eq!(next.access, AccessLevel::FullAccess);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_remembered_level_this_machine_cannot_sandbox_is_refused_rather_than_widened() {
    let mut harness = harness();
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_access_level(first.id, AccessLevel::HomeAccess)
        .await
        .unwrap();
    drop(client);

    harness.stop().await;
    harness.sandbox = false;
    harness.restart();
    let client = harness.client().await;
    let error = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure)
            if failure.kind == FailureKind::SandboxUnavailable),
        "{error:?}"
    );
    let tasks = client.list_tasks(true).await.unwrap();
    assert_eq!(tasks.len(), 1, "{tasks:?}");
}
