//! A triage block hands an issue to a build block, end to end (ADR 0283): the
//! build block starts before its interval, and triage's Workspace is then
//! archived.

use std::time::{Duration, Instant};

use super::rig::{self, Rig, block, linear_issue};
use super::{only, report};
use crate::support::PATIENCE;

#[tokio::test(flavor = "multi_thread")]
async fn a_hand_over_starts_the_next_block_early_and_archives_the_first_workspace() {
    let settings = (block("triage", "Todo", "Triage this")
        + &block("build", "Build", "Build this"))
        .replace("every = \"1m\"", "every = \"15m\"")
        + "[linear]\nteams = [\"ENG\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    rig.connect_linear(vec![linear_issue(1, "Todo", None)])
        .await;
    rig.enable(rig.project, "triage").await;
    rig.enable(rig.project, "build").await;
    assert_eq!(rig.run_now("build").await.started, []);
    rig.advance(1_000);
    let triage = only(&rig.run_now("triage").await).clone();
    rig.finished(&triage).await;
    rig.linear
        .seed(rig::organization(vec![linear_issue(1, "Build", None)]));

    let build = report(rig.ticked_run("build").await);
    let build = only(&build).clone();
    assert_ne!(build.workspace, triage.workspace);
    rig.finished(&build).await;

    let deadline = Instant::now() + PATIENCE;
    loop {
        rig.tick_soon().await;
        let live = rig.workspaces(rig.project).await;
        if live.iter().all(|summary| summary.id != triage.workspace) {
            assert!(live.iter().any(|summary| summary.id == build.workspace));
            break;
        }
        assert!(
            Instant::now() < deadline,
            "it was never archived: {live:#?}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    rig.shutdown().await;
}
