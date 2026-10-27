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
