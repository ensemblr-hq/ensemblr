//! The close-out through a counting port: once under two concurrent merges
//! and a monitor observation, never for a first sight of an old merge, and
//! never archiving for an agent (plan §6 "done when" #2.5).

use std::str::FromStr as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ensemblr_core::config::UserConfig;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::{
    IssueCloseOut, LinkedIssue, LocalBaseSync, MergeMethod, MergeOrigin, MergeOutcome,
};
use ensemblr_core::{BoardColumn, Lifecycle};

use super::{Closing, LinkedIssueCloser, merge};
use crate::review::github::fixture::{NUMBER, World, git};
use crate::review::github::refresh;
use crate::shared::Shared;

/// Counts its calls, and takes a while, so concurrent callers overlap.
#[derive(Debug, Default)]
struct Counting(AtomicUsize);

impl LinkedIssueCloser for Counting {
    fn complete<'a>(&'a self, _shared: &'a Arc<Shared>, _issue: &'a LinkedIssue) -> Closing<'a> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            IssueCloseOut::Closed
        })
    }
}

fn counted(world: &World) -> Arc<Counting> {
    let counting = Arc::new(Counting::default());
    let port: Arc<dyn LinkedIssueCloser> = counting.clone();
    world
        .shared
        .review
        .merge
        .set_closers(Arc::clone(&port), port);
    counting
}

fn head(world: &World) -> CommitId {
    CommitId::from_str(&git(&world.worktree, &["rev-parse", "HEAD"])).unwrap()
}

#[tokio::test]
async fn the_close_out_runs_once_under_two_merges_and_a_monitor_observation() {
    let world = World::new().await;
    let counting = counted(&world);
    let (shared, workspace) = (&world.shared, world.workspace);
    refresh(shared, workspace, false).await.unwrap();
    world.merge_on_github();

    let button = || {
        merge(
            shared,
            workspace,
            MergeMethod::Squash,
            false,
            head(&world),
            MergeOrigin::Button,
        )
    };
    let (one, two, observed) = tokio::join!(button(), button(), async {
        tokio::time::sleep(Duration::from_millis(20)).await;
        refresh(shared, workspace, false).await
    });

    assert_eq!(counting.0.load(Ordering::SeqCst), 1);
    for outcome in [one.unwrap(), two.unwrap()] {
        assert!(
            matches!(
                outcome,
                MergeOutcome::Merged {
                    number: NUMBER,
                    issue: IssueCloseOut::Closed,
                    base: LocalBaseSync::FastForwarded,
                    archived: false,
                }
            ),
            "{outcome:?}"
        );
    }
    assert!(observed.is_ok());
    let records = shared.state.records();
    assert_eq!(
        records.workspaces[&workspace].workspace.column,
        BoardColumn::Done
    );
    drop(records);
    assert_eq!(
        shared
            .review
            .records
            .read(workspace, |state| state.closed_out.len()),
        1
    );
    let log = world.log();
    let merges = log
        .lines()
        .filter(|line| line.starts_with("pr merge 7"))
        .count();
    assert!((1..=2).contains(&merges), "{log}");
    assert!(log.contains("--squash --match-head-commit"), "{log}");
    assert!(!log.contains("--admin"), "{log}");
    let origin_main = git(&world.seed, &["rev-parse", "HEAD"]);
    let root = world.temp.path().join("src/demo");
    assert_eq!(git(&root, &["rev-parse", "refs/heads/main"]), origin_main);
}

#[tokio::test]
async fn a_first_sight_of_a_merged_pull_request_closes_nothing_out() {
    let world = World::new().await;
    let counting = counted(&world);
    world.pull_request(NUMBER, "MERGED");

    refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;

    assert_eq!(counting.0.load(Ordering::SeqCst), 0);
    let closed = world
        .shared
        .review
        .records
        .read(world.workspace, |state| state.closed_out.len());
    assert_eq!(closed, 0);
}

#[tokio::test]
async fn a_branch_that_requires_no_checks_previews_and_merges() {
    let world = World::new().await;
    counted(&world);
    world.write(
        "checks-7.json",
        r#"[{"name":"lint","bucket":"fail","state":"FAILURE","link":"https://ci/2"}]"#,
    );
    world.write("checks-7-required.none", "");
    let (shared, workspace) = (&world.shared, world.workspace);

    let preview = super::preview(shared, workspace).await;
    let merged = merge(
        shared,
        workspace,
        MergeMethod::Squash,
        false,
        head(&world),
        MergeOrigin::Button,
    )
    .await;

    assert!(preview.is_ok(), "{preview:?}");
    assert!(
        matches!(merged, Ok(MergeOutcome::Merged { number: NUMBER, .. })),
        "{merged:?}"
    );
    let log = world.log();
    assert!(log.contains("pr checks 7 --repo"), "{log}");
    assert!(log.contains("--required"), "{log}");
    assert!(!log.contains("--admin"), "{log}");
}

#[tokio::test]
async fn an_agents_merge_never_archives_and_the_users_does_when_the_settings_say() {
    let world = World::new().await;
    counted(&world);
    let mut config = UserConfig::default();
    config.git.archive_after_merge = true;
    world.shared.state.set_user_config(config);
    let (shared, workspace) = (&world.shared, world.workspace);

    let agent = merge(
        shared,
        workspace,
        MergeMethod::Squash,
        false,
        head(&world),
        MergeOrigin::Agent,
    )
    .await
    .unwrap();

    assert!(
        matches!(
            agent,
            MergeOutcome::Merged {
                archived: false,
                ..
            }
        ),
        "{agent:?}"
    );
    let lifecycle = |world: &World| {
        world.shared.state.records().workspaces[&world.workspace]
            .workspace
            .lifecycle
    };
    assert_eq!(lifecycle(&world), Lifecycle::Live);

    let world = World::new().await;
    counted(&world);
    let mut config = UserConfig::default();
    config.git.archive_after_merge = true;
    world.shared.state.set_user_config(config);
    let button = merge(
        &world.shared,
        world.workspace,
        MergeMethod::Squash,
        false,
        head(&world),
        MergeOrigin::Button,
    )
    .await
    .unwrap();
    assert!(
        matches!(button, MergeOutcome::Merged { archived: true, .. }),
        "{button:?}"
    );
    assert_eq!(lifecycle(&world), Lifecycle::Archived);
}
