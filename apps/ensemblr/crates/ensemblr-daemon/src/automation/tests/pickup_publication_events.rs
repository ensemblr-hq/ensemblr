//! Publication changes through daemon configuration and scheduling events.

use ensemblr_core::fleet::automations::TakesFrom;
use ensemblr_protocol::FleetRequest;

use super::fixture::{Fixture, T0, one};
use super::pickup::{PICKUP, picking, ready, run};
use crate::automation::pickup::takes;
use crate::fleet::{requests, runner};

/// Returns the local Machine's published repository domains in `fixture`.
pub(super) fn published(
    fixture: &Fixture,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<TakesFrom>> {
    let me = fixture.shared.fleet.secret().unwrap().public();
    fixture
        .shared
        .fleet
        .list()
        .takes
        .get(&me)
        .map(|(_, rows)| rows.clone())
        .unwrap_or_default()
}

/// Verifies standalone admission and capture ignore an unreadable origin.
#[tokio::test]
async fn standalone_admission_ignores_an_unreadable_origin() {
    let fixture = Fixture::with_git(&one("true"), false).await;
    super::fixture::git(
        &fixture.users_checkout(),
        &[
            "remote",
            "set-url",
            "origin",
            "https://git.example/story/library?invalid=1",
        ],
    );
    assert!(crate::projects::automation_origin_of(&fixture.users_checkout()).is_err());
    assert_eq!(
        runner::allowed_project(&fixture.shared, fixture.project),
        Ok(())
    );
    assert_eq!(
        runner::repository(&fixture.shared, fixture.project),
        Ok(None)
    );
    super::fixture::git(
        &fixture.users_checkout(),
        &[
            "remote",
            "set-url",
            "origin",
            "https://git.example/story/library.git",
        ],
    );
    assert_eq!(
        runner::repository(&fixture.shared, fixture.project),
        Ok(Some("git.example/story/library".into()))
    );
    super::fixture::git(
        &fixture.users_checkout(),
        &[
            "remote",
            "set-url",
            "origin",
            "https://git.example/story/library?invalid=1",
        ],
    );
    assert_eq!(
        runner::repository(&fixture.shared, fixture.project),
        Ok(Some("git.example/story/library".into()))
    );
}

/// Verifies a failed tracker resolution retains the last published domains.
#[tokio::test]
async fn unread_tracker_preserves_the_previous_publication() {
    let fixture = picking(&format!("{PICKUP}[git]\nshow_upstream_issues = true\n")).await;
    requests::handle(&fixture.shared, FleetRequest::Join)
        .await
        .unwrap();
    fixture.enable_declared("build").await;
    takes::refresh(&fixture.shared, fixture.project)
        .await
        .unwrap();
    let before = published(&fixture);
    assert!(!before.is_empty());
    std::fs::remove_file(fixture.temp.path().join("bin/gh")).unwrap();
    assert!(
        !takes::refresh(&fixture.shared, fixture.project)
            .await
            .unwrap()
    );
    assert_eq!(published(&fixture), before);
}

/// Verifies invalidation withdraws idle pickup domains without another enabled automation.
#[tokio::test]
async fn invalidated_approvals_release_idle_domains() {
    let fixture = picking(PICKUP).await;
    requests::handle(&fixture.shared, FleetRequest::Join)
        .await
        .unwrap();
    fixture.enable_declared("build").await;
    takes::refresh(&fixture.shared, fixture.project)
        .await
        .unwrap();
    assert!(!published(&fixture).is_empty());
    fixture.merge(&PICKUP.replace("/build", "/changed"));
    fixture.refresh().await;
    assert!(published(&fixture).is_empty());
}

/// Verifies two ticks before a pickup is due never search tracker issues.
#[tokio::test]
async fn two_idle_ticks_make_no_tracker_issue_calls() {
    let fixture = picking(&PICKUP.replace("1m", "24h")).await;
    requests::handle(&fixture.shared, FleetRequest::Join)
        .await
        .unwrap();
    fixture.enable_declared("build").await;
    let me = fixture.shared.fleet.secret().unwrap().public();
    fixture
        .request(ensemblr_protocol::AutomationRequest::SelectMachine {
            repositories: Vec::new(),
            key: Some(me),
            shown: None,
        })
        .await
        .unwrap();
    runner::up_for(&fixture.shared, std::time::Duration::from_secs(31));
    runner::ask(&fixture.shared).await;
    fixture.run_now("build").await.unwrap();
    fixture.wait_ended("build").await;
    takes::refresh(&fixture.shared, fixture.project)
        .await
        .unwrap();
    let log = fixture.temp.path().join("gh/log");
    std::fs::write(&log, "").unwrap();
    fixture.tick(T0 + 30_000).await;
    fixture.tick(T0 + 60_000).await;
    let calls = std::fs::read_to_string(log).unwrap();
    assert!(
        !calls
            .lines()
            .any(|line| line.starts_with("issue list ") || line.starts_with("issue view ")),
        "{calls}"
    );
}

/// Verifies a restart with an unavailable clone still publishes saved live pickup work.
#[tokio::test]
async fn restart_with_an_unreadable_clone_publishes_saved_work() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(42, "Ready")]);
    let (_, report) = run(&fixture).await;
    assert_eq!(report.started.len(), 1);
    requests::handle(&fixture.shared, FleetRequest::Join)
        .await
        .unwrap();
    takes::refresh(&fixture.shared, fixture.project)
        .await
        .unwrap();
    fixture
        .request(ensemblr_protocol::AutomationRequest::Disable {
            project: fixture.project,
            automation: super::fixture::name("build"),
        })
        .await
        .unwrap();
    takes::refresh(&fixture.shared, fixture.project)
        .await
        .unwrap();
    let repository = runner::repository(&fixture.shared, fixture.project)
        .unwrap()
        .unwrap_or_default();
    let config = fixture.shared.config.clone();
    let me = fixture.shared.fleet.secret().unwrap().public();
    fixture.shared.close();
    std::fs::rename(
        fixture.users_checkout(),
        fixture.temp.path().join("unavailable-clone"),
    )
    .unwrap();
    let restarted = crate::shared::Shared::open(config).unwrap();
    let mut list = restarted.fleet.list();
    takes::augment(&restarted, &mut list).unwrap();
    assert!(
        list.takes[&me]
            .1
            .get(&repository)
            .is_some_and(|sources| sources.contains(&TakesFrom::Forge {
                repository: "github.com/o/r".into()
            }))
    );
    restarted.close();
}
