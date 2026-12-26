//! What a pickup starts while the Issue links it was found by, or the limit it
//! had room under, change (ADR 0275, 0278): nothing the state at that moment
//! doesn't cover.

use std::time::Instant;

use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::integrations::{LinkChange, LinkTracker};
use ensemblr_linear::fake::FakeLinear;
use ensemblr_protocol::{
    AutomationRequest, IntegrationsResponse, LeftOutReason, LinkSource, PickedLinks, PickedUpState,
    Response, RunOutcome, StartProblem,
};

use super::fixture::{Fixture, git};
use super::pickup::{
    PICKUP, ended, from_issues, pause_at, picking, picking_with, playing, ready, run,
};
use super::pickup_sources::{BUSY, linear_with, on_an_alias, script};
use crate::PATIENCE;
use crate::automation::pickup::active;
use crate::config::Config;
use crate::integrations::linear::tests::sign_in;
use crate::integrations::links::tests::{container, damage, pick};
use crate::integrations::links::{self, view};
use crate::workspaces::pause::PauseAt;

/// The settings of a repository that takes the issues of Linear's team `ENG`.
fn of_team() -> String {
    format!("{PICKUP}[linear]\nteams = [\"ENG\"]\n")
}

/// A Project of [`of_team`], with one ready issue there, on a daemon signed in
/// to Linear and with `build` on.
async fn on_linear() -> (FakeLinear, Fixture) {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(linear_with(1));
    let endpoints = fake.endpoints();
    let fixture = picking_with(&of_team(), |mut config| {
        config.integrations.linear = Some(endpoints);
        config
    })
    .await;
    sign_in(&fixture.shared, &fake, "org-a").await;
    fixture.enable_declared("build").await;
    (fake, fixture)
}

/// Links the fixture's Project to another team as Settings does, which leaves
/// the file's team out.
async fn link_elsewhere(fixture: &Fixture) {
    let (shared, tracker) = (&fixture.shared, LinkTracker::Linear);
    let added = LinkChange::Add {
        link: container("team-b"),
    };
    links::change(shared, fixture.project, tracker, &added)
        .await
        .unwrap();
}

/// Lowers this Environment's limit to one Session.
async fn lower_the_limit(fixture: &Fixture) {
    let limit = PickupLimit::new(1);
    fixture
        .request(AutomationRequest::SetLimit { limit })
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn links_that_change_while_issues_are_looked_for_start_nothing() {
    let (_fake, fixture) = on_linear().await;
    let bin = fixture.temp.path().join("bin");
    let (asked, go) = (bin.join("asked"), bin.join("go"));
    std::fs::rename(bin.join("gh"), bin.join("real-gh")).unwrap();
    let body = format!(
        "if [ \"$1 $2\" = 'issue list' ]; then touch '{}'; while [ ! -e '{}' ]; do sleep 0.05; done; fi\nexec '{}' \"$@\"",
        asked.display(),
        go.display(),
        bin.join("real-gh").display()
    );
    script(&bin.join("gh"), &body);
    fixture.run_now("build").await.unwrap();
    let deadline = Instant::now() + PATIENCE;
    while !asked.exists() {
        assert!(Instant::now() < deadline, "the forge was never asked");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    pick(
        &fixture.shared,
        fixture.project,
        LinkTracker::Linear,
        Some(&[]),
        1,
    )
    .await;
    std::fs::write(&go, "").unwrap();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Cancelled, "{:?}", run.reason);
    let reason = "where the repository takes issues from changed during the run";
    assert_eq!(run.reason.as_deref(), Some(reason));
    assert_eq!(report.started, []);
    assert_eq!(from_issues(&fixture), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn links_that_change_while_git_is_at_work_leave_no_workspace() {
    let (_fake, fixture) = on_linear().await;
    let held = pause_at(&fixture, PauseAt::AfterMake);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    link_elsewhere(&fixture).await;
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Cancelled, "{:?}", run.reason);
    assert_eq!(report.started, []);
    assert_eq!(from_issues(&fixture), []);
    let worktrees = git(&fixture.users_checkout(), &["worktree", "list"]);
    assert_eq!(worktrees.lines().count(), 2, "{worktrees}");
}

#[tokio::test(flavor = "multi_thread")]
async fn links_that_change_once_the_workspace_is_recorded_start_no_session() {
    let (_fake, fixture) = on_linear().await;
    let held = pause_at(&fixture, PauseAt::AfterRecord);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    link_elsewhere(&fixture).await;
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Failed);
    let reason = run.reason.unwrap();
    assert!(reason.contains("without its Session"), "{reason}");
    assert!(reason.contains("changed during the run"), "{reason}");
    let why = StartProblem::Interrupted;
    assert_eq!(report.started[0].state, PickedUpState::NotStarted { why });
    assert_eq!(active(&fixture.shared, fixture.project), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_limit_lowered_during_a_start_counts_for_it() {
    for at in [PauseAt::AfterMake, PauseAt::AfterRecord] {
        let fixture = picking_with(PICKUP, |config| Config {
            fake: Some(playing(BUSY)),
            ..config
        })
        .await;
        ready(&fixture, &[(1, "One")]);
        run(&fixture).await;
        assert_eq!(active(&fixture.shared, fixture.project).len(), 1);
        ready(&fixture, &[(1, "One"), (2, "Two")]);
        let held = pause_at(&fixture, at);
        fixture.run_now("build").await.unwrap();
        held.reached.notified().await;

        lower_the_limit(&fixture).await;
        held.resume.notify_one();
        let (run, report) = ended(&fixture).await;

        assert_eq!(active(&fixture.shared, fixture.project).len(), 1, "{at:?}");
        if at == PauseAt::AfterMake {
            assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
            assert_eq!(report.started, []);
            let left = report
                .left_out
                .iter()
                .find(|left| left.issue.identifier == "#2");
            assert_eq!(left.unwrap().reason, LeftOutReason::OverLimit);
            assert_eq!(from_issues(&fixture).len(), 1);
        } else {
            let reason = run.reason.unwrap();
            assert!(reason.contains("the limit was lowered"), "{reason}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_without_a_pickup_lists_the_links_picked_for_it() {
    let fixture = picking("").await;
    on_an_alias(&fixture);
    let (shared, tracker) = (&fixture.shared, LinkTracker::Linear);
    assert_eq!(fixture.refresh().await.picked, []);

    let team = [container("team-a")];
    pick(shared, fixture.project, tracker, Some(&team), 1).await;

    let listed = fixture.list().await;
    assert_eq!(listed.automations, []);
    let links = Some(team.to_vec());
    assert_eq!(listed.picked, [PickedLinks { tracker, links }]);

    let origin = crate::projects::origin_key_of(&fixture.users_checkout()).unwrap();
    damage(shared, &origin, tracker);
    let links = None;
    assert_eq!(
        fixture.list().await.picked,
        [PickedLinks { tracker, links }]
    );
    pick(shared, fixture.project, tracker, None, 2).await;
    assert_eq!(fixture.list().await.picked, []);
}

/// Where the Linear links of the fixture's Project come from, as Settings says.
async fn source(fixture: &Fixture) -> LinkSource {
    let answer = view::answer(&fixture.shared, fixture.project).await;
    let Ok(Response::Integrations(IntegrationsResponse::IssueLinks { info })) = answer else {
        panic!("no links: {answer:?}");
    };
    info.linear.source
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_over_a_list_only_the_base_branch_has_can_be_dropped() {
    let fixture = picking(&of_team()).await;
    let file = fixture.users_checkout().join(".ensemblr/settings.toml");
    std::fs::write(file, PICKUP).unwrap();
    pick(
        &fixture.shared,
        fixture.project,
        LinkTracker::Linear,
        Some(&[]),
        1,
    )
    .await;
    assert_eq!(source(&fixture).await, LinkSource::Picked);

    fixture.refresh().await;

    assert_eq!(source(&fixture).await, LinkSource::PickedOverFile);
}
