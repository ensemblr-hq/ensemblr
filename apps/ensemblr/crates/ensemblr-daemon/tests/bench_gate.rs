//! The bench's gate can fail (phase 5 spec, step 6): with the fake's slow
//! mode, every event of every Session waits 5 ms behind one lock in the
//! daemon's hot path, events back up, and a short run of the bench must
//! miss the update latency budget. Only the miss is checked; passing is
//! `just bench`'s job, on a quiet machine.
#![cfg(target_os = "linux")]

use ensemblr_bench::{Budget, Options, Scenario};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_bench_misses_the_latency_budget_when_the_daemon_is_slow() {
    let temp = tempfile::tempdir().unwrap();

    let report = ensemblr_bench::run(Options {
        daemon: env!("CARGO_BIN_EXE_ensemblr-daemon").into(),
        scripts: concat!(env!("CARGO_MANIFEST_DIR"), "/../../bench/scripts").into(),
        scenario: Scenario::GATE,
        slow: true,
        // The root a miss keeps goes with the test.
        root: Some(temp.path().to_owned()),
        out: temp.path().join("report"),
        ..Options::default()
    })
    .await
    .unwrap();

    let misses = report.misses();
    assert!(
        misses
            .iter()
            .any(|miss| miss.budget == Budget::UpdateLatencyP99),
        "{misses:?}\n{}",
        report.markdown()
    );
    assert!(temp.path().join("report/report.json").is_file());
}
