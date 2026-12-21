//! Which probes the timer sends and when (ADR 0241): the repository probe
//! once per Project, the Workspace probe by its tier, and none for a
//! Workspace with no open pull request or no forge, on a paused clock.

use std::time::Duration;

use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::{
    Check, CheckState, MergeStateStatus, Mergeable, PrRef, PrSnapshot, PrState,
};
use ensemblr_core::{BranchName, ProjectId, WorkspaceId};
use tokio::time::Instant;

use super::monitor::{Inner, Scope, Watched};
use super::probe::{Job, plan};
use crate::outbox::ConnectionId;

const NOW_MS: i64 = 1_800_000_000_000;

/// A Workspace id from `n`.
fn workspace(n: u8) -> WorkspaceId {
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
        .parse()
        .unwrap()
}

/// The one Project every test uses.
fn project() -> ProjectId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5e00".parse().unwrap()
}

/// A GitHub repository.
fn repo() -> ForgeRepo {
    ForgeRepo::new(Forge::Github, "github.com", "octocat/demo")
}

/// A Workspace watched with an open pull request whose one check is
/// `check`, on `forge`.
fn watched(state: PrState, check: CheckState, forge: Option<ForgeRepo>) -> Watched {
    let mut watched = Watched {
        scope: Some(Scope {
            project: project(),
            branch: BranchName::new("octocat/x").unwrap(),
            forge,
            upstream: true,
            archived: false,
        }),
        ..Watched::default()
    };
    watched.stored.snapshot = Some(PrSnapshot {
        pr: PrRef {
            number: 7,
            url: "https://github.com/octocat/demo/pull/7".to_owned(),
            head: BranchName::new("octocat/x").unwrap(),
            base: BranchName::new("main").unwrap(),
        },
        state,
        title: "x".to_owned(),
        body: String::new(),
        head: CommitId::from_bytes([1; 20]),
        base_commit: None,
        mergeable: Mergeable::Mergeable,
        merge_state: MergeStateStatus::Clean,
        review_decision: None,
        checks: vec![Check {
            name: "test".to_owned(),
            state: check,
            required: None,
            link: None,
            workflow: None,
        }],
        comments: 0,
        updated_at: 0,
        merge_detail: None,
        approvals: None,
    });
    watched
}

/// An `Inner` that watches `watched` as Workspace 1.
fn inner_with(watched: Watched) -> Inner {
    let inner = Inner::new();
    inner
        .state
        .lock()
        .unwrap()
        .watched
        .insert(workspace(1), watched);
    inner
}

/// Marks Workspace 1's probe finished, as `execute` does.
fn finish(inner: &Inner) {
    let mut state = inner.state.lock().unwrap();
    for watched in state.watched.values_mut() {
        watched.probe.in_flight = false;
    }
    for probe in state.projects.values_mut() {
        probe.in_flight = false;
    }
}

#[tokio::test(start_paused = true)]
async fn a_pending_pull_request_is_probed_by_repository_and_by_checks() {
    let inner = inner_with(watched(PrState::Open, CheckState::Pending, Some(repo())));

    let jobs = plan(&inner, Instant::now(), NOW_MS);

    assert_eq!(jobs.len(), 2);
    assert!(matches!(jobs[0], Job::Repo { project: p, .. } if p == project()));
    assert!(matches!(
        jobs[1],
        Job::Workspace {
            pull: false,
            checks: true,
            awaiting: false,
            number: 7,
            ..
        }
    ));
}

#[tokio::test(start_paused = true)]
async fn a_probe_in_flight_is_not_sent_again_and_the_next_waits_its_interval() {
    let inner = inner_with(watched(PrState::Open, CheckState::Pending, Some(repo())));
    assert_eq!(plan(&inner, Instant::now(), NOW_MS).len(), 2);
    assert_eq!(plan(&inner, Instant::now(), NOW_MS).len(), 0);
    finish(&inner);

    tokio::time::advance(Duration::from_secs(9)).await;
    assert_eq!(plan(&inner, Instant::now(), NOW_MS).len(), 0);

    tokio::time::advance(Duration::from_secs(1)).await;
    let again = plan(&inner, Instant::now(), NOW_MS);
    assert_eq!(again.len(), 1);
    assert!(matches!(again[0], Job::Workspace { checks: true, .. }));

    finish(&inner);
    tokio::time::advance(Duration::from_secs(5)).await;
    let repo_again = plan(&inner, Instant::now(), NOW_MS);
    assert!(repo_again.iter().any(|job| matches!(job, Job::Repo { .. })));
}

#[tokio::test(start_paused = true)]
async fn a_pull_request_on_screen_with_settled_checks_is_probed_every_five_seconds() {
    let inner = inner_with(watched(PrState::Open, CheckState::Pass, Some(repo())));
    assert!(
        plan(&inner, Instant::now(), NOW_MS)
            .iter()
            .all(|job| !matches!(job, Job::Workspace { .. }))
    );

    inner.set_shown(ConnectionId(1), Some(workspace(1)), true);
    let jobs = plan(&inner, Instant::now(), NOW_MS);
    assert!(jobs.iter().any(|job| matches!(
        job,
        Job::Workspace {
            pull: true,
            checks: true,
            ..
        }
    )));

    finish(&inner);
    tokio::time::advance(Duration::from_secs(4)).await;
    assert!(
        plan(&inner, Instant::now(), NOW_MS)
            .iter()
            .all(|job| !matches!(job, Job::Workspace { .. }))
    );
    tokio::time::advance(Duration::from_secs(1)).await;
    assert!(
        plan(&inner, Instant::now(), NOW_MS)
            .iter()
            .any(|job| matches!(job, Job::Workspace { .. }))
    );
}

#[tokio::test(start_paused = true)]
async fn a_window_that_isnt_active_shows_nothing() {
    let inner = inner_with(watched(PrState::Open, CheckState::Pass, Some(repo())));
    inner.set_shown(ConnectionId(1), Some(workspace(1)), false);

    let jobs = plan(&inner, Instant::now(), NOW_MS);

    assert!(jobs.iter().all(|job| !matches!(job, Job::Workspace { .. })));
}

#[tokio::test(start_paused = true)]
async fn no_forge_and_no_open_pull_request_are_never_probed() {
    for stuck in [
        watched(PrState::Open, CheckState::Pending, None),
        watched(PrState::Merged { at: 1 }, CheckState::Pending, Some(repo())),
        watched(PrState::Closed, CheckState::Pending, Some(repo())),
    ] {
        let inner = inner_with(stuck);
        inner.set_shown(ConnectionId(1), Some(workspace(1)), true);

        let jobs = plan(&inner, Instant::now(), NOW_MS);

        assert!(
            jobs.iter().all(|job| !matches!(job, Job::Workspace { .. })),
            "{jobs:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn two_workspaces_of_one_project_share_one_repository_probe() {
    let inner = inner_with(watched(PrState::Open, CheckState::Pending, Some(repo())));
    inner.state.lock().unwrap().watched.insert(
        workspace(2),
        watched(PrState::Open, CheckState::Pending, Some(repo())),
    );

    let jobs = plan(&inner, Instant::now(), NOW_MS);

    assert_eq!(
        jobs.iter()
            .filter(|job| matches!(job, Job::Repo { .. }))
            .count(),
        1
    );
    assert_eq!(
        jobs.iter()
            .filter(|job| matches!(job, Job::Workspace { .. }))
            .count(),
        2
    );
}

/// A live branch without an upstream is still discoverable through its repository.
#[tokio::test(start_paused = true)]
async fn repository_discovery_does_not_need_an_upstream_or_a_snapshot() {
    let mut watch = watched(PrState::Open, CheckState::Pass, Some(repo()));
    watch.scope.as_mut().unwrap().upstream = false;
    watch.stored.snapshot = None;
    let inner = inner_with(watch);
    assert!(matches!(
        plan(&inner, Instant::now(), NOW_MS).as_slice(),
        [Job::Repo { .. }]
    ));
    finish(&inner);
    inner.with(workspace(1), |watched| {
        watched.scope.as_mut().unwrap().archived = true;
    });
    tokio::time::advance(Duration::from_secs(15)).await;
    assert_eq!(plan(&inner, Instant::now(), NOW_MS), [] as [Job; 0]);
}

/// Watchers observing the same base movement share one set of mergeability retries.
#[tokio::test]
async fn duplicate_base_signals_do_not_add_retry_timers() {
    let world = super::fixture::World::new().await;
    super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    let inner = &world.shared.review.forge.inner;
    inner.stop();
    let project = inner.with(world.workspace, |watch| {
        watch.scope.as_ref().unwrap().project
    });
    super::base_moved(&world.shared, project, "main");
    let before = inner.with(world.workspace, |watch| watch.extras.clone());
    super::base_moved(&world.shared, project, "main");
    inner.with(world.workspace, |watch| assert_eq!(watch.extras, before));
    assert_eq!(
        before
            .values()
            .filter(|extra| **extra == super::monitor::Extra::Base)
            .count(),
        3
    );
}
