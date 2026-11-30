//! Ensemblr's daemon against the installed, signed-in `codex` (phase 6
//! plan §5.3): `just ensemblr-test-live-codex`. Uses the user's Codex
//! account, so it is ignored and skips unless `ENSEMBLR_LIVE_CODEX=1`; CI
//! never runs it. The model is `ENSEMBLR_LIVE_CODEX_MODEL`, else the one
//! the catalogue marks as Codex's default.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

mod live;
// Phase 12, A: the control layer's half.
#[path = "control_transport/live.rs"]
mod live_control;
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_core::HarnessId;

#[tokio::test]
#[ignore = "spends the user's Codex account: just ensemblr-test-live-codex"]
async fn a_codex_session_answers_resumes_asks_refuses_and_branches() {
    if !live::enabled("ENSEMBLR_LIVE_CODEX") {
        return;
    }
    let model = std::env::var("ENSEMBLR_LIVE_CODEX_MODEL").ok();
    live::smoke(&live::Harness {
        id: HarnessId::Codex,
        model: model.map(|model| format!("{}/{model}", HarnessId::Codex.word())),
        branches: true,
    })
    .await;
}

#[tokio::test]
#[ignore = "spends the user's Codex account: just ensemblr-test-live-codex"]
async fn the_control_tools_reach_the_session_and_answer() {
    if !live::enabled("ENSEMBLR_LIVE_CODEX") {
        return;
    }
    let model = std::env::var("ENSEMBLR_LIVE_CODEX_MODEL").ok();
    live_control::control(
        HarnessId::Codex,
        model.map(|model| format!("{}/{model}", HarnessId::Codex.word())),
    )
    .await;
}

/// Reproduces the single-answer timeout and checks the smoke helper answers both approvals.
#[tokio::test(flavor = "multi_thread")]
async fn a_turn_can_ask_for_a_second_approval() {
    use ensemblr_client::SessionState;
    use ensemblr_core::permission::{ApprovalAnswer, PermissionMode};
    use ensemblr_fake_harness::{FakeConfig, Script};
    use std::{collections::BTreeMap, path::Path, time::Duration};

    let script = Script::parse(Path::new("two-approvals.jsonl"), r#"{"step":"tool","name":"Edit","input":{"file_path":"first.txt","old_string":"a","new_string":"b"},"result":"ok","permission":{"wait_ms":10000,"on_timeout":"deny"}}
{"step":"tool","name":"Edit","input":{"file_path":"second.txt","old_string":"a","new_string":"b"},"result":"ok","permission":{"wait_ms":10000,"on_timeout":"deny"}}"#).unwrap();
    let world = support::sessions::World::new(
        FakeConfig::new(BTreeMap::from([("two-approvals".to_owned(), script)])),
        None,
    )
    .await;
    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let session = world.open("two-approvals", "go").await.id;
    let mut follow = world.follow(session).await;
    follow.until(|view| !view.detail.approvals.is_empty()).await;
    let first = follow
        .view
        .detail
        .approvals
        .first()
        .unwrap()
        .request
        .clone();
    world
        .client
        .answer_approval(session, &first, ApprovalAnswer::Allow)
        .await
        .unwrap();
    follow
        .until(|view| {
            view.detail
                .approvals
                .iter()
                .any(|approval| approval.request != first)
        })
        .await;
    let old_wait = tokio::time::timeout(Duration::from_millis(100), follow.until_idle()).await;
    assert!(old_wait.is_err());
    let current = world.client.subscribe_session(session).await.unwrap();
    assert_eq!(current.view().summary.state, SessionState::AwaitingApproval);
    assert_eq!(
        live::wait_for_turn(
            &world.client,
            current,
            false,
            "second approval",
            live::APPROVAL_LIMIT
        )
        .await,
        1
    );

    let fresh = world.open("two-approvals", "go again").await.id;
    let subscription = world.client.subscribe_session(fresh).await.unwrap();
    assert_eq!(
        live::wait_for_turn(
            &world.client,
            subscription,
            true,
            "two approvals",
            live::APPROVAL_LIMIT
        )
        .await,
        2
    );
    world.shutdown().await;
}
