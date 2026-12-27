//! The repository a pickup's forge issues come from (ADR 0280): the user is
//! shown the one that will be read, approves it by turning the pickup on, and a
//! run that finds another one starts nothing.

use ensemblr_client::{AutomationList, ClientError};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_protocol::{AutomationFailure, Failure, PickupNotice, PickupRepository, RunOutcome};
use serde_json::json;

use super::rig::{Rig, block, linear_issue, name, report};
use super::{PROMPT, github_issue, on_github, only};
use crate::support::{git, path};

/// The settings that read the issues of a fork's upstream.
const UPSTREAM: &str = "[git]\nshow_upstream_issues = true\n";

/// The automations of `rig`'s Project, as asked for now.
async fn listed(rig: &Rig) -> AutomationList {
    let listed = rig.client.list_automations(rig.project).await;
    listed.unwrap_or_else(|error| panic!("no list: {error}"))
}

/// The repository named `name`, as a list gives it.
fn read(name: &str) -> PickupRepository {
    PickupRepository::Read {
        name: Some(name.to_owned()),
    }
}

/// Gives the clone of `rig` the remote `remote` on GitHub's `repository`, which
/// git still reaches at the fixture's origin.
fn add_remote(rig: &Rig, remote: &str, repository: &str) {
    let url = format!("https://github.com/{repository}.git");
    let rewrite = format!("url.{}.insteadOf", path(&rig.fixture.origin));
    git(&rig.fixture.root, &["config", "--add", &rewrite, &url]);
    git(&rig.fixture.root, &["remote", "add", remote, &url]);
}

/// The state of the first automation of `list` and the notices it shows.
fn stands(list: &AutomationList) -> (AutomationState, Vec<PickupNotice>) {
    let view = &list.automations[0];
    let pickup = view.pickup.as_ref();
    let notices = pickup.map(|pickup| pickup.notices.clone());
    (view.state, notices.unwrap_or_default())
}

/// What turning `work` on with what `list` shows answers.
async fn enable(rig: &Rig, list: &AutomationList) -> Result<(), Failure> {
    let shown = list.shown_of(&list.automations[0].action);
    let enabled = rig
        .client
        .enable_automation(rig.project, name("work"), shown)
        .await;
    match enabled {
        Ok(_) => Ok(()),
        Err(ClientError::Daemon(failure)) => Err(failure),
        Err(other) => panic!("{other}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_repository_shown_is_the_one_the_upstream_remote_is_on() {
    let rig = Rig::new("pickup-done", &(block("work", "ready", PROMPT) + UPSTREAM)).await;
    add_remote(&rig, "upstream", "up/stream");
    rig.enable(rig.project, "work").await;

    assert_eq!(
        listed(&rig).await.repository,
        Some(read("github.com/up/stream"))
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_repository_shown_is_the_one_gh_was_told() {
    let rig = Rig::new("pickup-done", &(block("work", "ready", PROMPT) + UPSTREAM)).await;
    std::fs::write(rig.fixture.gh.join("default-repo"), "other/chosen\n")
        .unwrap_or_else(|error| panic!("couldn't choose: {error}"));
    rig.enable(rig.project, "work").await;

    assert_eq!(
        listed(&rig).await.repository,
        Some(read("github.com/other/chosen"))
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_repository_shown_follows_the_remote_the_settings_name() {
    let settings = block("work", "ready", PROMPT) + "[git]\nremote_origin = \"mirror\"\n";
    let rig = Rig::new("pickup-done", &settings).await;
    add_remote(&rig, "mirror", "mirror/demo");
    let list = rig.client.refresh_automations(rig.project).await;
    let list = list.unwrap_or_else(|error| panic!("no list: {error}"));

    assert_eq!(list.repository, Some(read("github.com/mirror/demo")));
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_remote_changed_after_the_approval_starts_nothing_until_turned_on_again() {
    let settings = block("work", "ready", PROMPT) + "[linear]\nteams = [\"ENG\"]\n" + UPSTREAM;
    let rig = Rig::new("pickup-done", &settings).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.connect_linear(vec![linear_issue(1, "ready", None)])
        .await;
    rig.enable(rig.project, "work").await;
    add_remote(&rig, "upstream", "up/stream");

    let run = rig.tick(&[(rig.project, "work")]).await.remove(0);

    let moved = PickupNotice::RepositoryChanged {
        approved: Some("github.com/octocat/demo".to_owned()),
        now: Some("github.com/up/stream".to_owned()),
    };
    assert_eq!(run.outcome, RunOutcome::Cancelled, "{run:#?}");
    let first = report(run);
    assert_eq!(first.started, []);
    assert_eq!(first.notices, std::slice::from_ref(&moved));
    assert_eq!(rig.workspaces(rig.project).await, []);
    let off = (AutomationState::RepositoryChanged, vec![moved]);
    assert_eq!(stands(&listed(&rig).await), off);

    git(&rig.fixture.root, &["remote", "remove", "upstream"]);
    assert_eq!(stands(&listed(&rig).await), off);
    let refused = rig
        .client
        .run_automation_now(rig.project, name("work"))
        .await;
    assert!(refused.is_err(), "{refused:?}");

    rig.enable(rig.project, "work").await;
    let again = rig.pick("work").await;
    assert_eq!(again.started.len(), 2, "{again:#?}");
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_changed_since_it_was_shown_is_refused() {
    let rig = Rig::new("pickup-done", &(block("work", "ready", PROMPT) + UPSTREAM)).await;
    let list = rig.client.refresh_automations(rig.project).await;
    let list = list.unwrap_or_else(|error| panic!("no list: {error}"));
    add_remote(&rig, "upstream", "up/stream");

    let refused = enable(&rig, &list).await;

    assert_eq!(
        refused,
        Err(Failure::Automation(AutomationFailure::CommandChanged {
            automation: name("work")
        }))
    );
    let list = listed(&rig).await;
    assert_eq!(list.automations[0].state, AutomationState::Off);
    assert_eq!(list.repository, Some(read("github.com/up/stream")));
    assert_eq!(enable(&rig, &list).await, Ok(()));
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gitlab_forks_upstream_is_shown_by_its_path() {
    let settings = block("work", "ready", PROMPT) + UPSTREAM;
    let rig = Rig::gitlab("pickup-done", &settings).await;
    let fork = json!({"id": 5, "issues_enabled": true, "path_with_namespace": "group/repo",
        "forked_from_project": {"id": 7}});
    let parent = json!({"id": 7, "issues_enabled": true, "path_with_namespace": "main/repo"});
    rig.fixture
        .gitlab_get("projects/group%2Frepo", &fork.to_string());
    rig.fixture.gitlab_get("projects/7", &parent.to_string());
    rig.enable(rig.project, "work").await;

    assert_eq!(
        listed(&rig).await.repository,
        Some(read("gitlab.com/main/repo"))
    );
    rig.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_that_cannot_be_told_leaves_the_approval_alone() {
    let rig = Rig::new("pickup-done", &(block("work", "ready", PROMPT) + UPSTREAM)).await;
    on_github(&rig, &[github_issue(42, "ready")]);
    rig.enable(rig.project, "work").await;
    let failing = rig.fixture.gh.join("default-repo.fail");
    std::fs::write(&failing, "HTTP 502")
        .unwrap_or_else(|error| panic!("couldn't break gh: {error}"));

    let run = rig.tick(&[(rig.project, "work")]).await.remove(0);

    assert_eq!(run.outcome, RunOutcome::Failed, "{run:#?}");
    assert!(matches!(
        report(run).notices[..],
        [PickupNotice::Unread { .. }]
    ),);
    let list = listed(&rig).await;
    assert_eq!(list.automations[0].state, AutomationState::Failing);
    assert!(
        matches!(list.repository, Some(PickupRepository::Unknown { .. })),
        "{list:#?}"
    );
    let refused = enable(&rig, &list).await;
    assert!(
        matches!(
            refused,
            Err(Failure::Automation(
                AutomationFailure::RepositoryUnknown { .. }
            ))
        ),
        "{refused:?}"
    );

    std::fs::remove_file(failing).unwrap_or_else(|error| panic!("couldn't heal gh: {error}"));
    only(&rig.pick("work").await);
    rig.shutdown().await;
}
