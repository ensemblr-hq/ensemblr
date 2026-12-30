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
use ensemblr_protocol::{NewWorkspace, Request, SourceRequest};

use super::{Closing, LinkedIssueCloser, close_out, merge};
use crate::review::forge::fixture::{NUMBER, World, git};
use crate::review::forge::refresh;
use crate::shared::Shared;

/// Counts its calls, and takes a while, so concurrent callers overlap.
#[derive(Debug, Default)]
struct Counting(AtomicUsize);

impl LinkedIssueCloser for Counting {
    /// Counts the call and returns a closed issue, whatever `_shared` and
    /// `_issue` are.
    fn complete<'a>(&'a self, _shared: &'a Arc<Shared>, _issue: &'a LinkedIssue) -> Closing<'a> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            Ok(IssueCloseOut::Closed)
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
                    unconnected: None,
                    base: LocalBaseSync::FastForwarded,
                    archived: false,
                    ..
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

/// Panics when asked to complete an issue.
#[derive(Debug)]
struct Panicking;

impl LinkedIssueCloser for Panicking {
    /// Panics, whatever `_shared` and `_issue` are.
    fn complete<'a>(&'a self, _shared: &'a Arc<Shared>, _issue: &'a LinkedIssue) -> Closing<'a> {
        Box::pin(async { panic!("the closer broke") })
    }
}

#[tokio::test]
async fn a_close_out_that_stops_midway_answers_its_callers() {
    let world = World::new().await;
    let port: Arc<dyn LinkedIssueCloser> = Arc::new(Panicking);
    world
        .shared
        .review
        .merge
        .set_closers(Arc::clone(&port), port);
    let close = || {
        let (shared, workspace) = (&world.shared, world.workspace);
        close_out(
            shared,
            workspace,
            NUMBER,
            String::new(),
            MergeOrigin::Button,
        )
    };

    for _ in 0..2 {
        let answer = tokio::time::timeout(crate::PATIENCE, close()).await;
        assert_eq!(answer.expect("a caller waited for ever"), None);
    }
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

/// Builds a request tool fixture, with carried provenance when `carried`,
/// and a Concierge caller under `squash_only`; returns the world and caller.
async fn merge_tool_world(carried: bool, squash_only: bool) -> (World, ensemblr_control::Origin) {
    use ensemblr_control::{Origin, OriginKind};
    use ensemblr_core::{BranchName, ForkHead, Source};
    let world = World::new().await;
    if squash_only {
        let file = world.gh.join("repo.json");
        let metadata = std::fs::read_to_string(&file).unwrap().replace(
            "\"mergeCommitAllowed\":true",
            "\"mergeCommitAllowed\":false",
        );
        std::fs::write(file, metadata).unwrap();
    }
    git(
        &world.worktree,
        &["commit", "--quiet", "--allow-empty", "-m", "carried"],
    );
    world.pull_request(NUMBER, "OPEN");
    if carried {
        world
            .shared
            .state
            .records_mut()
            .workspaces
            .get_mut(&world.workspace)
            .unwrap()
            .workspace
            .source = Source::PullRequest {
            number: 4,
            title: "Parent".to_owned(),
            url: "https://github.com/parent/demo/pull/4".to_owned(),
            head: BranchName::new("main").unwrap(),
            from: Some(ForkHead {
                repository: Some("parent/demo".to_owned()),
                commit: head(&world),
            }),
        };
    }
    if carried {
        git(
            &world.worktree,
            &["checkout", "--quiet", "--detach", "main"],
        );
    }
    let origin = Origin {
        memory: ensemblr_control::audience::MemoryUse::Off,
        kind: if squash_only {
            let project = world
                .shared
                .state
                .records()
                .workspaces
                .get(&world.workspace)
                .unwrap()
                .workspace
                .project;
            OriginKind::Concierge {
                task: "test".to_owned(),
                title: "Test".to_owned(),
                lease: ensemblr_control::LeaseId::from_bytes([1; 16]),
                projects: vec![project],
            }
        } else {
            OriginKind::Terminal {
                tree: "test".to_owned(),
            }
        },
        workspace: if squash_only {
            None
        } else {
            Some(world.workspace)
        },
        lineage: ensemblr_core::control::Lineage::ROOT,
        has_chat_tab: false,
        spelling: ensemblr_policy::Spelling::Bare,
    };
    (world, origin)
}

/// The agent tool keeps carried ids after a checkout switch, reports queued writes,
/// and retains ordinary squash defaults; unsafe carried methods make no forge write.
#[tokio::test]
async fn the_agent_merge_tool_respects_carried_history_and_ordinary_defaults() {
    use ensemblr_control::args::workspace::{Args, MergeMethod as Asked, MergePullRequest};
    for (carried, squash_only) in [(false, false), (true, false), (true, true)] {
        for method in [
            None,
            Some(Asked::Merge),
            Some(Asked::Squash),
            Some(Asked::Rebase),
        ] {
            let (world, origin) = merge_tool_world(carried, squash_only).await;
            let queued = !carried && matches!(method, Some(Asked::Merge));
            if queued {
                world.write("merge-7.queued", "");
            }
            let outcome = crate::control::ops::workspace::run(
                &world.shared,
                &origin,
                Args::MergePullRequest(MergePullRequest {
                    method,
                    workspace_id: squash_only.then(|| world.workspace.to_string()),
                }),
            )
            .await
            .unwrap();
            let refused =
                carried && (squash_only || matches!(method, Some(Asked::Squash | Asked::Rebase)));
            assert_eq!(
                outcome["outcome"],
                if refused {
                    "failed"
                } else if queued {
                    "queued"
                } else {
                    "merged"
                },
                "carried={carried}, squash_only={squash_only}, method={method:?}: {outcome}\n{}",
                world.log()
            );
            let calls = world.log();
            if refused {
                assert!(!calls.contains("pr merge"), "{calls}");
            } else {
                let expected = match method {
                    Some(Asked::Merge) => "--merge",
                    Some(Asked::Rebase) => "--rebase",
                    _ if carried => "--merge",
                    _ => "--squash",
                };
                assert_eq!(outcome["method"], &expected[2..]);
                assert!(
                    calls.lines().any(|line| line.starts_with("pr merge")
                        && line.contains(expected)
                        && line.contains("--match-head-commit")),
                    "{calls}"
                );
            }
        }
    }
}

/// Merges, on GitHub and so unseen, a branch that adds the automation `audit`
/// to `world`'s repository.
fn merge_an_automation(world: &World) {
    let dir = world.seed.join(".ensemblr");
    std::fs::create_dir_all(&dir).unwrap();
    let block = "[automations.audit]\ncommand = \"just audit\"\nevery = \"24h\"\n";
    std::fs::write(dir.join("settings.toml"), block).unwrap();
    world.merge_on_github();
}

/// Waits until the daemon of `world` knows its repository declares `audit`.
async fn declares_audit(world: &World) {
    declares(world, 1).await;
}

/// Waits until the daemon of `world` has read its repository and found `count`
/// automations.
async fn declares(world: &World, count: usize) {
    let project = world.shared.state.records().workspaces[&world.workspace]
        .workspace
        .project;
    let known = async {
        loop {
            let cached = world.shared.automations.cached(&world.shared, project);
            if cached
                .declared
                .is_some_and(|declared| declared.len() == count)
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(crate::PATIENCE, known).await.unwrap();
}

#[tokio::test]
async fn an_automation_is_known_once_its_pull_request_was_merged() {
    let world = World::new().await;
    merge_an_automation(&world);

    close_out(
        &world.shared,
        world.workspace,
        NUMBER,
        String::new(),
        MergeOrigin::Button,
    )
    .await
    .unwrap();

    declares_audit(&world).await;
}

#[tokio::test]
async fn an_automation_is_known_after_a_merge_that_leaves_the_local_base_alone() {
    let world = World::new().await;
    let mut config = UserConfig::default();
    config.git.update_base_after_merge = false;
    world.shared.state.set_user_config(config);
    merge_an_automation(&world);

    let done = close_out(
        &world.shared,
        world.workspace,
        NUMBER,
        String::new(),
        MergeOrigin::Button,
    )
    .await
    .unwrap();

    assert_eq!(done.base, LocalBaseSync::Disabled);
    declares_audit(&world).await;
}

#[tokio::test]
async fn an_automation_merged_elsewhere_is_known_once_anybody_fetched_the_base() {
    let world = World::watching().await;
    declares(&world, 0).await;
    merge_an_automation(&world);

    git(&world.root(), &["fetch", "--quiet", "origin"]);

    declares_audit(&world).await;
}

#[tokio::test]
async fn an_automation_merged_elsewhere_is_known_once_a_new_workspace_fetched_the_base() {
    let world = World::new().await;
    merge_an_automation(&world);
    let project = world.shared.state.records().workspaces[&world.workspace]
        .workspace
        .project;

    crate::ops::handle(
        &world.shared,
        Request::CreateWorkspace(NewWorkspace {
            id: None,
            project,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        }),
    )
    .await
    .unwrap();

    declares_audit(&world).await;
}
