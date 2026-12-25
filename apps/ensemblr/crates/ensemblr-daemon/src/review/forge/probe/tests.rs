use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::time::Duration;

use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::{CheckState, PrRef, PrSnapshot};
use serde_json::json;

use super::*;
use crate::review::forge::fixture::{NUMBER, World, scope};
use crate::review::forge::monitor::{Awaiting, Known, Scope, WatchProbe};
use crate::review::forge::{queue::Queue, refresh};

/// Seeds `world`'s fake GitLab MR at `head`, with `status`, `etag`, and optional rate-floor headers.
fn timeline(world: &World, head: CommitId, status: &str, etag: &str, limited: bool) {
    let base = world
        .temp
        .path()
        .join("glab/api/GET/projects_42_merge_requests_7");
    let mr = json!({
        "iid": NUMBER, "source_project_id":42, "source_branch": world.branch,
        "target_branch":"main", "sha":head.to_string(), "state":"opened",
        "updated_at":"2026-12-11T00:00:00Z", "draft":false,
        "head_pipeline":{"id":99,"sha":head.to_string(),"status":status},
        "detailed_merge_status": if status == "running" {"ci_still_running"} else {"mergeable"}
    });
    fs::write(base.with_extension("json"), mr.to_string()).unwrap();
    fs::write(base.with_extension("etag"), etag).unwrap();
    fs::write(
        base.with_extension("headers"),
        if limited {
            "RateLimit-Limit: 100\nRateLimit-Remaining: 9\n"
        } else {
            "RateLimit-Limit: 100\nRateLimit-Remaining: 90\n"
        },
    )
    .unwrap();
}

/// A fork merge moves our base but cannot match the Workspace's identically named branch.
#[tokio::test]
async fn github_fork_merges_move_the_base_without_poking_a_workspace() {
    let world = World::new().await;
    let snapshot = refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();
    let inner = &world.shared.review.forge.inner;
    inner.stop();
    let project = world.shared.state.records().workspaces[&world.workspace]
        .workspace
        .project;
    let forge = ForgeRepo::new(Forge::Github, "github.com", "octocat/demo");
    inner.with(world.workspace, |watch| {
        watch.scope = Some(Scope {
            branch: snapshot.pr.head.clone(),
            ..scope(project, Some(forge.clone()))
        });
    });
    lock(&inner.state)
        .projects
        .entry(project)
        .or_default()
        .merged = Some(HashSet::new());
    let path = world.gh.join("api/GET/repos_octocat_demo_pulls.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, json!([{
        "number":99,"state":"closed","merged_at":"2026-12-11T00:00:00Z",
        "head":{"ref":world.branch,"sha":snapshot.head.to_string(),"repo":{"full_name":"fork/demo"}},
        "base":{"ref":"main"}
    }]).to_string()).unwrap();
    let effects = repo_probe(&world.shared, project, &forge).await;
    assert!(
        matches!(effects.as_slice(), [Effect::BaseMoved(id, base)] if *id == project && base == "main")
    );
}

/// Adapts the shared review `world` to cached GitLab facts and returns its current and awaited heads.
async fn prepare(world: &World) -> (CommitId, CommitId) {
    let inner = &world.shared.review.forge.inner;
    inner.stop();
    tokio::task::yield_now().await;
    let snapshot = refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();
    let before = snapshot.head;
    let pushed: CommitId = "2222222222222222222222222222222222222222".parse().unwrap();
    assert_ne!(before, pushed);
    let top = world.temp.path();
    let program = top.join("bin/glab");
    fs::write(
        &program,
        include_str!("../../../../tests/it/support/fake-glab"),
    )
    .unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(top.join("glab/api/GET")).unwrap();
    fs::write(
        top.join("glab/api/GET/projects_42_merge_requests.json"),
        "[]",
    )
    .unwrap();
    fs::write(
        top.join("glab/api/GET/projects_42_merge_requests.etag"),
        "repo",
    )
    .unwrap();
    let forge = ForgeRepo::new(Forge::Gitlab, "git.example.test", "a/b/c");
    let repo = crate::review::forge::gitlab::parse::repo(
        br#"{"id":42,"path_with_namespace":"a/b/c","web_url":"https://git.example.test/a/b/c","merge_method":"merge","squash_option":"default_on"}"#,
        &forge,
    ).unwrap();
    let project = world.shared.state.records().workspaces[&world.workspace]
        .workspace
        .project;
    let checks = snapshot
        .checks
        .iter()
        .map(|check| pr::Check {
            state: CheckState::Pending,
            ..check.clone()
        })
        .collect();
    let snapshot = PrSnapshot {
        pr: PrRef {
            url: format!("{}/-/merge_requests/{NUMBER}", forge.web_url),
            ..snapshot.pr
        },
        checks,
        ..snapshot
    };
    let mut state = lock(&inner.state);
    state.repos.insert(
        project,
        Known {
            repo,
            asked: forge.clone(),
        },
    );
    let project_probe = state.projects.entry(project).or_default();
    project_probe.at = Some(Instant::now());
    project_probe.last_successful = Some(chrono::Utc::now().timestamp());
    let watched = state.watched.get_mut(&world.workspace).unwrap();
    watched.scope = Some(Scope {
        branch: snapshot.pr.head.clone(),
        ..scope(project, Some(forge))
    });
    watched.stored.snapshot = Some(snapshot);
    watched.awaiting = Some(Awaiting {
        pushed,
        at: chrono::Utc::now().timestamp_millis(),
    });
    watched.last_started = None;
    watched.probe = WatchProbe::default();
    state.queue = Queue::new();
    (before, pushed)
}

/// Runs every probe admitted for `world` now, returning the Workspaces their effects scheduled.
async fn tick(world: &World) -> Vec<WorkspaceId> {
    let inner = &world.shared.review.forge.inner;
    let jobs = plan(inner, Instant::now(), chrono::Utc::now().timestamp_millis());
    assert!(!jobs.is_empty(), "the scheduled GitLab probe is admitted");
    for job in jobs {
        execute(&world.shared, job).await;
    }
    lock(&inner.state).queue.pop_due(Instant::now())
}

/// Exercises GitLab's scheduler, conditional REST timeline, awaited head and shared host rate floor.
#[tokio::test]
async fn gitlab_probes_follow_a_pipeline_and_pushed_head_then_pause_for_the_host_budget() {
    let world = World::new().await;
    let (before, pushed) = prepare(&world).await;
    timeline(&world, before, "running", "running", false);
    tokio::time::pause();
    let runnable = tokio::spawn(async {
        loop {
            tokio::task::yield_now().await;
        }
    });
    assert!(
        tick(&world).await.is_empty(),
        "the old head cannot satisfy the awaited push"
    );
    tokio::time::advance(Duration::from_secs(9)).await;
    let inner = &world.shared.review.forge.inner;
    assert_eq!(
        plan(inner, Instant::now(), chrono::Utc::now().timestamp_millis()).len(),
        0
    );
    tokio::time::advance(Duration::from_secs(1)).await;
    assert!(
        tick(&world).await.is_empty(),
        "an unchanged MR answers 304 without a poke"
    );
    timeline(&world, pushed, "success", "success", true);
    tokio::time::advance(Duration::from_secs(10)).await;
    assert_eq!(tick(&world).await, [world.workspace]);
    inner.with(world.workspace, |watched| {
        assert!(!watched.probe.in_flight);
        assert_eq!(
            watched.stored.snapshot.as_ref().unwrap().head,
            before,
            "only the scheduled full refresh changes the snapshot"
        );
    });
    for seconds in [10, 49] {
        tokio::time::advance(Duration::from_secs(seconds)).await;
        assert!(
            plan(inner, Instant::now(), chrono::Utc::now().timestamp_millis()).is_empty(),
            "the GitLab rate floor pauses every due probe"
        );
    }
    timeline(&world, pushed, "success", "success", false);
    tokio::time::advance(Duration::from_secs(1)).await;
    assert!(
        tick(&world).await.is_empty(),
        "after the 60-second pause, a conditional 304 does not duplicate the poke"
    );
    let log = fs::read_to_string(world.temp.path().join("glab/log")).unwrap();
    assert_eq!(
        log.lines()
            .filter(|line| line.ends_with("projects/42/merge_requests/7"))
            .count(),
        4
    );
    assert!(log.contains("If-None-Match: running"));
    assert!(log.contains("If-None-Match: success"));
    assert!(log.contains("updated_after="));
    runnable.abort();
    tokio::time::resume();
}
/// A reused branch remembers each MR, and GitLab's watermark follows server time through empty deltas.
#[tokio::test]
async fn gitlab_delta_probes_keep_server_watermarks_and_per_request_pokes() {
    let world = World::new().await;
    let (head, _) = prepare(&world).await;
    let inner = &world.shared.review.forge.inner;
    let (project, forge) = inner.with(world.workspace, |watch| {
        let forge = watch.repository().unwrap().clone();
        (watch.scope.as_ref().unwrap().project, forge)
    });
    let path = world
        .temp
        .path()
        .join("glab/api/GET/projects_42_merge_requests.json");
    lock(&inner.state)
        .projects
        .get_mut(&project)
        .unwrap()
        .last_successful = None;
    let rows = json!([
        {"iid":7,"source_project_id":42,"source_branch":world.branch,"target_branch":"main","sha":head.to_string(),"state":"opened","updated_at":"2020-01-01T00:00:00Z"},
        {"iid":6,"source_project_id":42,"source_branch":world.branch,"target_branch":"main","sha":head.to_string(),"state":"closed","updated_at":"2019-01-01T00:00:00Z"}
    ]);
    fs::write(&path, rows.to_string()).unwrap();
    assert_eq!(repo_probe(&world.shared, project, &forge).await.len(), 2);
    assert_eq!(
        repo_probe(&world.shared, project, &forge).await,
        [] as [Effect; 0]
    );
    fs::write(&path, "[]").unwrap();
    assert_eq!(
        repo_probe(&world.shared, project, &forge).await,
        [] as [Effect; 0]
    );
    assert_eq!(
        lock(&inner.state).projects[&project].last_successful,
        Some(1_577_836_800)
    );
    let log = fs::read_to_string(world.temp.path().join("glab/log")).unwrap();
    assert!(!log.contains("If-None-Match"));
    assert!(log.contains("2019-12-31T23%3A59%3A00"));
}

/// A changed detail `ETag` catches base and mergeability changes even when the ordinary revision matches.
#[tokio::test]
async fn github_detail_etags_poke_once_independently_of_check_revisions() {
    let world = World::new().await;
    let snapshot = refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();
    let forge = ForgeRepo::new(Forge::Github, "github.com", "octocat/demo");
    let inner = &world.shared.review.forge.inner;
    inner.stop();
    let path = github::pull_path(&forge, NUMBER);
    let base = world.gh.join("api/GET/repos_octocat_demo_pulls_7");
    fs::create_dir_all(base.parent().unwrap()).unwrap();
    let body = json!({"number":NUMBER,"state":"open","draft":false,"updated_at":chrono::DateTime::from_timestamp_millis(snapshot.updated_at).unwrap().to_rfc3339(),"head":{"ref":world.branch,"sha":snapshot.head.to_string()},"base":{"ref":"main","sha":"new-base"},"mergeable":false});
    fs::write(base.with_extension("json"), body.to_string()).unwrap();
    fs::write(base.with_extension("etag"), "new").unwrap();
    inner.with(world.workspace, |watch| {
        watch.probe.etags.insert(path, "old".to_owned());
    });
    assert!(pull_probe(&world.shared, world.workspace, &forge, NUMBER).await);
    inner.with(world.workspace, |watch| {
        watch.probe.poked = Some("checks:changed".to_owned());
    });
    assert!(!pull_probe(&world.shared, world.workspace, &forge, NUMBER).await);
}

/// A push between detail and dependent reads cannot attach the new head's checks to the old snapshot.
#[tokio::test]
async fn gitlab_dependent_reads_pin_the_snapshot_head_without_an_extra_thread_detail_read() {
    let world = World::new().await;
    let (before, pushed) = prepare(&world).await;
    let inner = &world.shared.review.forge.inner;
    let snapshot = inner.with(world.workspace, |watch| {
        watch.stored.snapshot.clone().unwrap()
    });
    let repo = lock(&inner.state)
        .repos
        .values()
        .map(|known| known.repo.clone())
        .next()
        .unwrap();
    timeline(&world, pushed, "success", "new-head", false);
    let result = super::super::fetch::pr_checks(
        &world.shared.config,
        &world.worktree,
        &repo,
        NUMBER,
        false,
        before,
    )
    .await;
    assert!(
        matches!(result, Err(ensemblr_protocol::Failure::Review(ensemblr_protocol::ReviewFailure::HeadMoved { expected, actual })) if expected == before && actual == pushed)
    );
    let base = world.temp.path().join("glab");
    fs::write(
        base.join("api/GET/projects_42_merge_requests_7_discussions.json"),
        "[]",
    )
    .unwrap();
    fs::write(base.join("log"), "").unwrap();
    assert_eq!(
        super::super::fetch::threads(&world.shared.config, &repo, &snapshot)
            .await
            .unwrap(),
        [] as [pr::ForgeThread; 0]
    );
    let log = fs::read_to_string(base.join("log")).unwrap();
    assert_eq!(log.lines().count(), 1);
    assert!(log.contains("merge_requests/7/discussions"));
}
