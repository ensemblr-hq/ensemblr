//! A name that matches nothing is said so, not taken for nothing to do
//! (ADR 0280): a ready marker no searched tracker has, and a link no connected
//! account knows.

use ensemblr_core::integrations::IssueSource;
use ensemblr_linear::fake::Failure as LinearFailure;
use ensemblr_protocol::{PickupNotice, SecretValue};

use super::rig::{Rig, block, linear_issue};
use super::{PROMPT, github_issue, kaneo, on_github, only};

/// The settings lines that turn the forge off.
const NO_FORGE: &str = "[git]\nforge = \"none\"\n";

/// The notice that none of `trackers` has the marker `marker`.
fn unknown(marker: &str, trackers: &[IssueSource]) -> PickupNotice {
    PickupNotice::UnknownMarker {
        marker: marker.to_owned(),
        trackers: trackers.to_vec(),
    }
}

/// The notice that no account knows what `tracker`'s link `name` names.
fn unlinked(tracker: IssueSource, name: &str) -> PickupNotice {
    PickupNotice::UnknownLink {
        tracker,
        name: name.to_owned(),
    }
}

/// The notices the first automation of `rig`'s Project shows now.
async fn shown(rig: &Rig) -> Vec<PickupNotice> {
    let listed = rig.client.list_automations(rig.project).await;
    let listed = listed.unwrap_or_else(|error| panic!("no list: {error}"));
    let pickup = listed.automations.into_iter().next();
    let pickup = pickup.and_then(|view| view.pickup);
    pickup
        .unwrap_or_else(|| panic!("no pickup is listed"))
        .notices
}

#[tokio::test(flavor = "multi_thread")]
async fn a_marker_no_github_label_has_is_named_until_one_does() {
    let rig = Rig::new("pickup-done", &block("work", "redy", PROMPT)).await;
    rig.labels(&["ready"]);
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    let expected = unknown("redy", &[IssueSource::Github]);
    assert_eq!(
        report.notices,
        std::slice::from_ref(&expected),
        "{report:#?}"
    );
    assert_eq!(shown(&rig).await, [expected]);

    rig.labels(&["ready", "Redy "]);
    let found = rig.pick("work").await;
    assert_eq!(found.notices, [], "{found:#?}");
    assert_eq!(shown(&rig).await, []);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_marker_no_gitlab_label_has_is_named() {
    let rig = Rig::gitlab("pickup-done", &block("work", "redy", PROMPT)).await;
    let project = r#"{"id":5,"issues_enabled":true,"path_with_namespace":"group/repo"}"#;
    rig.fixture.gitlab_get("projects/group%2Frepo", project);
    rig.fixture
        .gitlab_get("projects/5/labels", r#"[{"name":"redy-later"}]"#);
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    let expected = unknown("redy", &[IssueSource::Gitlab]);
    assert_eq!(report.notices, [expected], "{report:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_marker_no_linear_status_has_is_named() {
    let settings = block("work", "Redy", PROMPT) + "[linear]\nteams = [\"ENG\"]\n" + NO_FORGE;
    let rig = Rig::new("pickup-done", &settings).await;
    rig.connect_linear(vec![linear_issue(1, "Ready", None)])
        .await;
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    let expected = unknown("Redy", &[IssueSource::Linear]);
    assert_eq!(report.notices, [expected], "{report:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_marker_no_kaneo_column_has_is_named() {
    let settings = block("work", "Redy", PROMPT) + "[kaneo]\nprojects = [\"project\"]\n" + NO_FORGE;
    let rig = Rig::new("pickup-done", &settings).await;
    let fake = kaneo().await;
    rig.client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            SecretValue::new("fixture-value".into()),
        )
        .await
        .unwrap_or_else(|error| panic!("couldn't connect Kaneo: {error}"));
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    let expected = unknown("Redy", &[IssueSource::Kaneo]);
    assert_eq!(report.notices, [expected], "{report:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_status_that_is_no_label_gives_no_notice() {
    let settings = block("work", "todo", PROMPT) + "[linear]\nteams = [\"ENG\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    rig.connect_linear(Vec::new()).await;
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert_eq!(report.notices, [], "{report:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tracker_that_cannot_be_read_leaves_the_marker_unsaid() {
    let settings = block("work", "redy", PROMPT) + "[linear]\nteams = [\"ENG\"]\n";
    let rig = Rig::new("pickup-done", &settings).await;
    rig.connect_linear(Vec::new()).await;
    rig.enable(rig.project, "work").await;
    rig.linear.fail("org-a", LinearFailure::Http500);

    let report = rig.pick("work").await;

    assert!(
        matches!(report.notices[..], [PickupNotice::Unread { .. }]),
        "{report:#?}"
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn linear_links_no_account_knows_are_named_and_the_rest_are_read() {
    let settings = block("work", "Ready", PROMPT)
        + "[linear]\nteams = [\"ENG\", \"NOPE\"]\nprojects = [\"Alpha\", \"Gone\"]\n"
        + NO_FORGE;
    let rig = Rig::new("pickup-done", &settings).await;
    rig.connect_linear(vec![linear_issue(1, "Ready", Some("Alpha"))])
        .await;
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert_eq!(only(&report).issue.identifier, "ENG-1");
    let expected = [
        unlinked(IssueSource::Linear, "Gone"),
        unlinked(IssueSource::Linear, "NOPE"),
    ];
    assert_eq!(report.notices, expected, "{report:#?}");
    assert_eq!(shown(&rig).await, expected);
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn kaneo_links_no_account_knows_are_named_and_the_rest_are_read() {
    let settings =
        block("work", "Ready", PROMPT) + "[kaneo]\nprojects = [\"project\", \"GONE\"]\n" + NO_FORGE;
    let rig = Rig::new("pickup-done", &settings).await;
    let fake = kaneo().await;
    rig.client
        .kaneo_connect(
            fake.endpoints.web.clone(),
            None,
            SecretValue::new("fixture-value".into()),
        )
        .await
        .unwrap_or_else(|error| panic!("couldn't connect Kaneo: {error}"));
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    assert_eq!(only(&report).issue.identifier, "KAN-1");
    let expected = unlinked(IssueSource::Kaneo, "GONE");
    assert_eq!(report.notices, [expected], "{report:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_ready_issue_proves_the_marker_without_asking_for_it() {
    let rig = Rig::new("pickup-done", &block("work", "ready", PROMPT)).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.enable(rig.project, "work").await;

    let report = rig.pick("work").await;

    only(&report);
    assert_eq!(report.notices, [], "{report:#?}");
    let log = std::fs::read_to_string(rig.fixture.gh.join("log"))
        .unwrap_or_else(|error| panic!("no gh log: {error}"));
    assert!(!log.contains("label list"), "{log}");
    rig.shutdown().await;
}
