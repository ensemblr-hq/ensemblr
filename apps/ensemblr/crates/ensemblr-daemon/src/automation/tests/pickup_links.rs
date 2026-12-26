//! A pickup starts nothing by other Issue links than the user approved with it,
//! nor over the limit in effect at that moment (ADR 0275, 0278).

use std::time::Instant;

use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::{IssueLink, LinkTracker};
use ensemblr_linear::fake::FakeLinear;
use ensemblr_protocol::{
    AutomationFailure, AutomationRequest, LeftOutReason, PickedUpState, PickupLinks, RunOutcome,
    StartProblem,
};

use super::fixture::{Fixture, MINUTE, T0, git, name};
use super::pickup::{
    PICKUP, ended, from_issues, pause_at, picking, picking_with, playing, ready, run,
};
use super::pickup_sources::{BUSY, linear_with, on_an_alias, script};
use crate::PATIENCE;
use crate::automation::pickup::active;
use crate::config::Config;
use crate::integrations::linear::tests::sign_in;
use crate::integrations::links::tests::{container, damage, pick};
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

/// Picks `links` for the fixture's Project, or with `None` drops the pick.
async fn picks(fixture: &Fixture, links: Option<&[IssueLink]>) {
    let tracker = LinkTracker::Linear;
    pick(&fixture.shared, fixture.project, tracker, links, 1).await;
}

/// The state of `build`.
async fn state(fixture: &Fixture) -> AutomationState {
    fixture.view("build").await.state
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pickup_runs_only_while_the_pick_in_effect_is_the_approved_one() {
    let (_fake, fixture) = on_linear().await;
    let team = [container("team-a")];
    let both = [container("team-a"), container("team-b")];
    let mut now = T0;
    for links in [Some(&team[..]), Some(&both), Some(&[]), None] {
        picks(&fixture, links).await;

        assert_eq!(state(&fixture).await, AutomationState::LinksChanged);
        now += 10 * MINUTE;
        fixture.tick(now).await;
        let refused = fixture.run_now("build").await.unwrap_err();
        assert!(
            matches!(refused, AutomationFailure::Changed { .. }),
            "{refused:?}"
        );
        assert_eq!(fixture.runs("build"), 0, "{links:?}");

        fixture.enable_declared("build").await;
        assert_eq!(state(&fixture).await, AutomationState::On);
        picks(&fixture, Some(&[container("elsewhere")])).await;
        assert_eq!(state(&fixture).await, AutomationState::LinksChanged);
        picks(&fixture, links).await;
        assert_eq!(state(&fixture).await, AutomationState::On, "{links:?}");
    }

    fixture.tick(now + 10 * MINUTE).await;
    let (run, report) = ended(&fixture).await;
    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started.len(), 1);
}

/// The pick is changed in the store alone, as by a daemon that stopped before it
/// told its automations.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_compares_the_pick_itself_and_an_app_that_shows_an_old_one_is_refused() {
    let (_fake, fixture) = on_linear().await;
    let team = [container("team-a")];
    picks(&fixture, Some(&team)).await;
    fixture.enable_declared("build").await;
    let shown = fixture
        .view("build")
        .await
        .action
        .shown(fixture.list().await.links_shown);
    let emptied = |sql: &rusqlite::Transaction<'_>| {
        sql.execute("UPDATE issue_links SET links = '[]'", [])?;
        Ok(())
    };
    fixture.shared.state.store().local(emptied).unwrap();

    fixture.tick(T0 + 10 * MINUTE).await;
    assert_eq!(fixture.runs("build"), 0);
    assert_eq!(state(&fixture).await, AutomationState::LinksChanged);
    let enable = AutomationRequest::Enable {
        project: fixture.project,
        automation: name("build"),
        shown,
    };
    let refused = fixture.request(enable).await.unwrap_err();
    assert!(
        matches!(refused, AutomationFailure::CommandChanged { .. }),
        "{refused:?}"
    );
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

    picks(&fixture, Some(&[])).await;
    std::fs::write(&go, "").unwrap();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Cancelled, "{:?}", run.reason);
    assert_eq!(report.started, []);
    assert_eq!(from_issues(&fixture), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn links_that_change_while_git_is_at_work_leave_no_workspace() {
    let more = [container("team-a"), container("team-b")];
    for links in [&[][..], &more] {
        let (_fake, fixture) = on_linear().await;
        let held = pause_at(&fixture, PauseAt::AfterMake);
        fixture.run_now("build").await.unwrap();
        held.reached.notified().await;

        picks(&fixture, Some(links)).await;
        held.resume.notify_one();
        let (run, report) = ended(&fixture).await;

        assert_eq!(run.outcome, RunOutcome::Cancelled, "{:?}", run.reason);
        assert_eq!(report.started, []);
        assert_eq!(from_issues(&fixture), []);
        let worktrees = git(&fixture.users_checkout(), &["worktree", "list"]);
        assert_eq!(worktrees.lines().count(), 2, "{worktrees}");
    }
}

/// The second pause is past the last check outside the store, where the open has
/// waited for the Workspace's tab order.
#[tokio::test(flavor = "multi_thread")]
async fn links_withdrawn_once_the_workspace_is_recorded_start_no_session() {
    for at in [PauseAt::AfterRecord, PauseAt::BeforeSession] {
        let (_fake, fixture) = on_linear().await;
        let held = pause_at(&fixture, at);
        fixture.run_now("build").await.unwrap();
        held.reached.notified().await;

        picks(&fixture, Some(&[])).await;
        held.resume.notify_one();
        let (run, report) = ended(&fixture).await;

        assert_eq!(run.outcome, RunOutcome::Failed, "{at:?}");
        let reason = "a Workspace was left without its Session";
        assert_eq!(run.reason.as_deref(), Some(reason));
        let why = StartProblem::Interrupted;
        assert_eq!(report.started[0].state, PickedUpState::NotStarted { why });
        let session = report.started[0].session;
        assert!(fixture.shared.state.records().session(session).is_none());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn links_of_the_file_that_changed_since_they_were_shown_are_refused_and_never_stop_a_pickup()
{
    let (_fake, fixture) = on_linear().await;
    let shown = fixture.list().await.links_shown;
    let shown = fixture.view("build").await.action.shown(shown);
    let more = of_team().replace("\"ENG\"", "\"ENG\", \"OPS\"");
    fixture.merge(&more);
    let enable = || AutomationRequest::Enable {
        project: fixture.project,
        automation: name("build"),
        shown: shown.clone(),
    };

    let refused = fixture.request(enable()).await.unwrap_err();

    assert!(
        matches!(refused, AutomationFailure::CommandChanged { .. }),
        "{refused:?}"
    );
    let listed = fixture.list().await;
    let rows = listed.links[0].rows.as_ref().unwrap();
    let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!((listed.links[0].picked, ids), (false, vec!["ENG", "OPS"]));
    assert_eq!(state(&fixture).await, AutomationState::On);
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
async fn a_project_without_a_pickup_lists_the_links_in_effect() {
    let fixture = picking("").await;
    on_an_alias(&fixture);
    let (shared, tracker) = (&fixture.shared, LinkTracker::Linear);
    assert_eq!(fixture.refresh().await.links, []);

    let team = [container("team-a")];
    pick(shared, fixture.project, tracker, Some(&team), 1).await;

    let listed = fixture.list().await;
    assert_eq!(listed.automations, []);
    let [links] = &listed.links[..] else {
        panic!("{:?}", listed.links);
    };
    let rows = links.rows.as_ref().unwrap();
    assert_eq!((links.tracker, links.picked), (tracker, true));
    assert_eq!((rows.len(), rows[0].id.as_str()), (1, "team-a"));

    let origin = crate::projects::origin_key_of(&fixture.users_checkout()).unwrap();
    damage(shared, &origin, tracker);
    let unreadable = PickupLinks {
        tracker,
        picked: true,
        rows: None,
    };
    assert_eq!(fixture.list().await.links, [unreadable]);
    pick(shared, fixture.project, tracker, None, 2).await;
    assert_eq!(fixture.list().await.links, []);
}
