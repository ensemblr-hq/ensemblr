//! Ensemblr's daemon against the installed `pi` with a provider set up
//! (phase 6 plan §5.3): `just ensemblr-test-live-pi`. Uses that provider's
//! account, so it is ignored and skips unless `ENSEMBLR_LIVE_PI=1`; CI
//! never runs it. The model is `ENSEMBLR_LIVE_PI_MODEL`, a
//! `<provider>/<id>` Pi offers, which it needs. Pi runs every Permission
//! mode (phase 6 Q1) and can't branch yet (Q6).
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
#[ignore = "spends the user's Pi provider account: just ensemblr-test-live-pi"]
async fn a_pi_session_answers_resumes_asks_and_refuses() {
    if !live::enabled("ENSEMBLR_LIVE_PI") {
        return;
    }
    let model = std::env::var("ENSEMBLR_LIVE_PI_MODEL")
        .expect("ENSEMBLR_LIVE_PI_MODEL names the <provider>/<id> to run");
    live::smoke(&live::Harness {
        id: HarnessId::Pi,
        model: Some(format!("{}/{model}", HarnessId::Pi.word())),
        branches: false,
    })
    .await;
}

#[tokio::test]
#[ignore = "spends the user's Pi provider account: just ensemblr-test-live-pi"]
async fn the_control_tools_reach_the_session_and_answer() {
    if !live::enabled("ENSEMBLR_LIVE_PI") {
        return;
    }
    let model = std::env::var("ENSEMBLR_LIVE_PI_MODEL")
        .expect("ENSEMBLR_LIVE_PI_MODEL names the <provider>/<id> to run");
    live_control::control(
        HarnessId::Pi,
        Some(format!("{}/{model}", HarnessId::Pi.word())),
    )
    .await;
}
