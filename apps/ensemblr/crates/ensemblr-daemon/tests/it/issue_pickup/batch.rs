//! A batch block from end to end (ADR 0281): its Session holds its issues
//! until it is done, a block of another marker takes over, and the Backlog
//! goes on showing them.

use ensemblr_core::integrations::TrackerKey;
use ensemblr_protocol::{LeftOutReason, PickedUp, PickupReport};

use super::rig::{self, Rig, block, linear_issue};
use super::{PROMPT, assert_taken, github_issue, on_github};

/// The table of a batch pickup of `marker`, called `name`.
fn batch_block(name: &str, marker: &str) -> String {
    block(name, marker, PROMPT).replace("prompt =", "batch = true\nprompt =")
}

/// The starts of `report`, which must be of `identifiers` and share one
/// Workspace and one Session.
fn one_batch(report: &PickupReport, identifiers: &[&str]) -> PickedUp {
    let started: Vec<&str> = report
        .started
        .iter()
        .map(|picked| picked.issue.identifier.as_str())
        .collect();
    assert_eq!(started, identifiers, "{report:#?}");
    let first = report.started[0].clone();
    for picked in &report.started {
        assert_eq!(picked.workspace, first.workspace);
        assert_eq!(picked.session, first.session);
    }
    first
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_issue_waits_until_the_batchs_session_is_done() {
    let rig = Rig::new("pickup-long", &batch_block("work", "ready")).await;
    on_github(&rig, &[github_issue(1, "ready"), github_issue(2, "ready")]);
    rig.enable(rig.project, "work").await;
    let first = one_batch(&rig.pick("work").await, &["#1", "#2"]);
    rig.running(&first).await;
    on_github(&rig, &[1, 2, 3].map(|number| github_issue(number, "ready")));

    let busy = rig.pick("work").await;

    assert_eq!(busy.started, [], "{busy:#?}");
    assert_taken(&busy, &first);
    let waiting = busy
        .left_out
        .iter()
        .find(|left| left.issue.identifier == "#3");
    assert_eq!(
        waiting.map(|left| &left.reason),
        Some(&LeftOutReason::OverLimit)
    );

    rig.interrupt(&first).await;
    let next = one_batch(&rig.pick("work").await, &["#3"]);
    assert_ne!(next.workspace, first.workspace);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_batch_block_waits_for_the_session_of_its_old_name() {
    let rig = Rig::new("pickup-long", &batch_block("work", "ready")).await;
    on_github(&rig, &[github_issue(1, "ready")]);
    rig.enable(rig.project, "work").await;
    let first = one_batch(&rig.pick("work").await, &["#1"]);
    rig.running(&first).await;
    rig.fixture.write_settings(&batch_block("job", "Ready"));
    rig.fixture.push_main("rename the block");
    rig.enable(rig.project, "job").await;
    on_github(&rig, &[github_issue(1, "ready"), github_issue(2, "ready")]);

    let busy = rig.run_now("job").await;

    assert_eq!(busy.started, [], "{busy:#?}");
    assert_taken(&busy, &first);

    rig.interrupt(&first).await;
    one_batch(&rig.run_now("job").await, &["#2"]);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_idle_batch_hands_its_issues_on_and_keeps_them_from_its_own_block() {
    let settings = batch_block("triage", "Todo")
        + &block("build", "Build", PROMPT)
        + "[linear]\nteams = [\"ENG\"]\n";
    let rig = Rig::new("pickup-long", &settings).await;
    let issues = |marker: &str| vec![linear_issue(1, marker, None), linear_issue(2, marker, None)];
    rig.connect_linear(issues("Todo")).await;
    rig.enable(rig.project, "triage").await;
    rig.enable(rig.project, "build").await;
    let triage = rig.run_now("triage").await;
    let batch = one_batch(&triage, &["ENG-1", "ENG-2"]);
    rig.running(&batch).await;
    rig.linear.seed(rig::organization(issues("Build")));

    let held = rig.run_now("build").await;
    assert_eq!(held.started, [], "{held:#?}");
    for picked in &triage.started {
        assert_taken(&held, picked);
    }

    rig.interrupt(&batch).await;
    rig.linear.seed(rig::organization(issues("Todo")));
    let own = rig.run_now("triage").await;
    assert_eq!(own.started, [], "{own:#?}");
    for picked in &triage.started {
        assert_taken(&own, picked);
    }

    rig.linear.seed(rig::organization(issues("Build")));
    let handed_on = rig.run_now("build").await;
    assert_eq!(handed_on.started.len(), 2, "{handed_on:#?}");
    assert_ne!(
        handed_on.started[0].workspace,
        handed_on.started[1].workspace
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backlog_still_shows_a_batchs_issues() {
    let rig = Rig::new("pickup-done", &batch_block("work", "ready")).await;
    let unassigned = [1, 2].map(|number| {
        let mut issue = github_issue(number, "ready");
        issue["assignees"] = serde_json::json!([]);
        issue
    });
    on_github(&rig, &unassigned);
    rig.enable(rig.project, "work").await;
    one_batch(&rig.pick("work").await, &["#1", "#2"]);

    rig.client.refresh_trackers(true).await.unwrap();

    let feed = rig.client.subscribe_trackers().await.unwrap();
    let mut shown: Vec<_> = feed.issues().iter().map(|issue| &issue.key).collect();
    shown.sort_by_key(|key| format!("{key:?}"));
    let key = |number| TrackerKey::Github {
        repo: "octocat/demo".to_owned(),
        number,
    };
    assert_eq!(shown, [&key(1), &key(2)]);
    rig.shutdown().await;
}
