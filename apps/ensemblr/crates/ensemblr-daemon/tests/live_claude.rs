//! Ensemblr's daemon against the installed, signed-in `claude` (phase 6
//! plan §5.3): `just ensemblr-test-live-claude`. Uses the real API on the
//! user's account, so it is ignored and skips unless
//! `ENSEMBLR_LIVE_CLAUDE=1`; CI never runs it. The model is
//! `ENSEMBLR_LIVE_CLAUDE_MODEL`, `haiku` by default.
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
#[ignore = "spends the user's Claude account: just ensemblr-test-live-claude"]
async fn a_claude_code_session_answers_resumes_asks_refuses_and_branches() {
    if !live::enabled("ENSEMBLR_LIVE_CLAUDE") {
        return;
    }
    let model = std::env::var("ENSEMBLR_LIVE_CLAUDE_MODEL").unwrap_or_else(|_| "haiku".to_owned());
    live::smoke(&live::Harness {
        id: HarnessId::ClaudeCode,
        model: Some(format!("{}/{model}", HarnessId::ClaudeCode.word())),
        branches: true,
    })
    .await;
}

#[tokio::test]
#[ignore = "spends the user's Claude account: just ensemblr-test-live-claude"]
async fn the_control_tools_reach_the_session_and_answer() {
    if !live::enabled("ENSEMBLR_LIVE_CLAUDE") {
        return;
    }
    let model = std::env::var("ENSEMBLR_LIVE_CLAUDE_MODEL").unwrap_or_else(|_| "haiku".to_owned());
    live_control::control(
        HarnessId::ClaudeCode,
        Some(format!("{}/{model}", HarnessId::ClaudeCode.word())),
    )
    .await;
}
