//! The cheap requests between a pull request's full refreshes, and the timer
//! that sends them (ADR 0241). A repository probe asks for the Project's
//! recently updated pull requests every [`REPO_PROBE`]; a Workspace probe
//! asks about its pull request and its head commit's checks every
//! [`CHECKS_PROBE`] while they run (and every [`SHOWN_PROBE`] on screen).
//! Each is conditional where the forge allows it, so an unchanged answer
//! costs no rate limit. A probe that sees a change pokes the Workspace whose
//! branch it is, which refreshes in full; it never changes a snapshot
//! itself. Each host's budget stretches the intervals and its rate floor
//! pauses them.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};

use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::review::pr::{self, PrState};
use ensemblr_core::{ProjectId, WorkspaceId};
use tokio::time::Instant;

mod gitlab;

use super::github::probe as github;
use super::lanes::Lane;
use super::monitor::{
    CHECKS_PROBE, Inner, PROBE_TICK, ProjectProbe, REPO_PROBE, SHOWN_PROBE, State, Watched,
};
use crate::forge::api::ApiAnswer;
use crate::shared::Shared;
use crate::state::lock;

/// One probe the timer has decided to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Job {
    /// A Project's recently updated pull requests.
    Repo {
        /// The Project.
        project: ProjectId,
        /// Its repository.
        forge: ForgeRepo,
    },
    /// One Workspace's pull request and head commit.
    Workspace {
        /// The Workspace.
        workspace: WorkspaceId,
        /// Its repository.
        forge: ForgeRepo,
        /// Its pull request's number.
        number: u64,
        /// The commit whose checks are asked about.
        sha: String,
        /// The pull request itself is asked about: an active window shows it.
        pull: bool,
        /// Its checks are asked about: they run, or the head is awaited.
        checks: bool,
        /// The head asked about is the one just pushed.
        awaiting: bool,
    },
}

/// What a probe asks the monitor to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Effect {
    /// Refresh this Workspace now.
    Poke(WorkspaceId),
    /// This Project's base branch moved: a pull request merged into it.
    BaseMoved(ProjectId, String),
}

/// The probe timer: every [`PROBE_TICK`], sends the probes that are due.
pub(super) async fn run(shared: Weak<Shared>, inner: Arc<Inner>) {
    let mut ticker = tokio::time::interval(PROBE_TICK);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticker.tick().await;
        let Some(shared) = shared.upgrade() else {
            return;
        };
        let jobs = plan(
            &inner,
            Instant::now(),
            chrono::Utc::now().timestamp_millis(),
        );
        for job in jobs {
            let shared = Arc::clone(&shared);
            shared
                .tasks
                .clone()
                .spawn(async move { execute(&shared, job).await });
        }
    }
}

/// The live Projects whose repository probe is wanted, including branches without an upstream.
///
/// `watched` is the monitor's Workspaces.
fn repos_wanted(watched: &HashMap<WorkspaceId, Watched>) -> Vec<(ProjectId, ForgeRepo)> {
    let mut repos: Vec<(ProjectId, ForgeRepo)> = Vec::new();
    for watched in watched.values() {
        let Some(scope) = &watched.scope else {
            continue;
        };
        let Some(forge) = &scope.forge else {
            continue;
        };
        if !scope.archived && !repos.iter().any(|(project, _)| *project == scope.project) {
            repos.push((scope.project, forge.clone()));
        }
    }
    repos
}

/// The repository probes due at `now` among `repos`, each admitted by its host's budget and marked as running.
///
/// `inner` holds the budgets; `projects` the per-Project probe state.
fn repo_jobs(
    inner: &Inner,
    projects: &mut HashMap<ProjectId, ProjectProbe>,
    repos: Vec<(ProjectId, ForgeRepo)>,
    now: Instant,
) -> Vec<Job> {
    let mut jobs = Vec::new();
    for (project, forge) in repos {
        let probe = projects.entry(project).or_default();
        if probe.in_flight
            || probe
                .at
                .is_some_and(|at| now.saturating_duration_since(at) < REPO_PROBE)
        {
            continue;
        }
        if admit(inner, &forge, now, 1) {
            probe.at = Some(now);
            probe.in_flight = true;
            jobs.push(Job::Repo { project, forge });
        }
    }
    jobs
}

/// The probe of one Workspace's pull request if it is due at `now`, admitted by its host's budget and marked as running.
///
/// `workspace` and `watched` identify the Workspace; `shown` is whether it is on screen; `now_ms` is the Unix time in milliseconds.
fn workspace_job(
    inner: &Inner,
    workspace: WorkspaceId,
    watched: &mut Watched,
    shown: &HashSet<WorkspaceId>,
    now: Instant,
    now_ms: i64,
) -> Option<Job> {
    let (Some(scope), Some(snapshot)) = (&watched.scope, &watched.stored.snapshot) else {
        return None;
    };
    let forge = scope.forge.clone()?;
    if !matches!(snapshot.state, PrState::Open | PrState::Draft)
        || watched.probe.in_flight
        || scope.archived
    {
        return None;
    }
    let pull = shown.contains(&workspace);
    let awaiting = watched.awaiting_head(now_ms);
    let checks = watched.checking(now_ms) || pull;
    let interval = if pull { SHOWN_PROBE } else { CHECKS_PROBE };
    if !(pull || checks)
        || watched
            .probe
            .at
            .is_some_and(|at| now.saturating_duration_since(at) < interval)
    {
        return None;
    }
    let cost = if forge.forge == Forge::Gitlab {
        1
    } else {
        u32::from(pull) + if checks { 2 } else { 0 }
    };
    if !admit(inner, &forge, now, cost) {
        return None;
    }
    let job = Job::Workspace {
        workspace,
        forge,
        number: snapshot.pr.number,
        sha: awaiting.unwrap_or(snapshot.head).to_string(),
        pull,
        checks,
        awaiting: awaiting.is_some(),
    };
    watched.probe.at = Some(now);
    watched.probe.in_flight = true;
    Some(job)
}

/// The probes due at `now` (`now_ms` since the Unix epoch), each admitted by
/// its host's budget and marked as running.
pub(super) fn plan(inner: &Inner, now: Instant, now_ms: i64) -> Vec<Job> {
    let shown = inner.shown_workspaces();
    let mut state = lock(&inner.state);
    let State {
        watched, projects, ..
    } = &mut *state;
    let repos = repos_wanted(watched);
    let mut jobs = repo_jobs(inner, projects, repos, now);
    for (workspace, watched) in watched.iter_mut() {
        jobs.extend(workspace_job(
            inner, *workspace, watched, &shown, now, now_ms,
        ));
    }
    jobs
}

/// Whether `forge`'s host's budget admits `requests` more at `now`.
fn admit(inner: &Inner, forge: &ForgeRepo, now: Instant, requests: u32) -> bool {
    let host = inner.lanes.of(forge.forge, &forge.host);
    lock(&host.budget).admit(now, requests)
}

/// Sends `job`, then applies what it found and frees it to run again.
async fn execute(shared: &Arc<Shared>, job: Job) {
    let inner = &shared.review.forge.inner;
    let effects = match &job {
        Job::Repo { project, forge } => repo_probe(shared, *project, forge).await,
        Job::Workspace { .. } => workspace_probe(shared, &job).await,
    };
    match &job {
        Job::Repo { project, .. } => {
            if let Some(probe) = lock(&inner.state).projects.get_mut(project) {
                probe.in_flight = false;
            }
        }
        Job::Workspace { workspace, .. } => {
            inner.with(*workspace, |watched| watched.probe.in_flight = false);
        }
    }
    for effect in effects {
        match effect {
            Effect::Poke(workspace) => inner.poke(workspace),
            Effect::BaseMoved(project, base) => super::base_moved(shared, project, &base),
        }
    }
}

/// One `api` request of a probe, through a lane of the host and noted by its
/// budget; `None` when the forge couldn't be asked or has no probe yet.
async fn call(
    shared: &Shared,
    forge: &ForgeRepo,
    lane: Lane,
    path: &str,
    etag: Option<&str>,
) -> Option<ApiAnswer> {
    let inner = &shared.review.forge.inner;
    let permit = inner.lanes.lane(forge.forge, &forge.host, lane).await;
    let answer = match forge.forge {
        Forge::Github => crate::gh::api(&shared.config, None, "GET", path, etag).await,
        Forge::Gitlab => {
            crate::glab::api(&shared.config, &forge.host, "GET", path, &[], etag).await
        }
    };
    drop(permit);
    let host = inner.lanes.of(forge.forge, &forge.host);
    match answer {
        Ok(answer) => {
            lock(&host.budget).note(
                &answer.rate,
                answer.rate_limited(),
                Instant::now(),
                chrono::Utc::now().timestamp(),
            );
            Some(answer)
        }
        Err(failure) => {
            tracing::debug!(%failure, path, "a probe failed");
            None
        }
    }
}

/// The Project's repository probe: which Workspaces' pull requests differ
/// from their snapshots, and whether a pull request merged since the last
/// one.
async fn repo_probe(shared: &Shared, project: ProjectId, forge: &ForgeRepo) -> Vec<Effect> {
    let inner = &shared.review.forge.inner;
    let project_id = gitlab::project_id(shared, forge);
    let path = match forge.forge {
        Forge::Github => github::pulls_path(forge),
        Forge::Gitlab => {
            let Some(id) = project_id else {
                return Vec::new();
            };
            let since = lock(&inner.state)
                .projects
                .get(&project)
                .and_then(|probe| probe.last_successful);
            gitlab::pulls_path(id, since)
        }
    };
    let etag = (forge.forge == Forge::Github)
        .then(|| {
            lock(&inner.state)
                .projects
                .get(&project)
                .and_then(|probe| probe.etag.clone())
        })
        .flatten();
    let Some(answer) = call(shared, forge, Lane::Background, &path, etag.as_deref()).await else {
        return Vec::new();
    };
    if answer.status == 304 {
        lock(&inner.state)
            .projects
            .entry(project)
            .or_default()
            .last_successful = Some(chrono::Utc::now().timestamp());
        return Vec::new();
    }
    if !answer.ok() {
        return Vec::new();
    }
    let pulls = match forge.forge {
        Forge::Github => github::pulls(&answer.body, forge),
        Forge::Gitlab => gitlab::pulls(&answer.body, project_id.unwrap_or_default()),
    };
    let Some(pulls) = pulls else {
        return Vec::new();
    };
    let mut state = lock(&inner.state);
    let State {
        watched, projects, ..
    } = &mut *state;
    let probe = projects.entry(project).or_default();
    probe.etag = answer.etag;
    if forge.forge == Forge::Gitlab {
        probe.last_successful = pulls
            .iter()
            .filter_map(|pull| chrono::DateTime::parse_from_rfc3339(&pull.updated_at).ok())
            .map(|time| time.timestamp())
            .chain(probe.last_successful)
            .max();
    }
    let merged: HashSet<u64> = pulls
        .iter()
        .filter(|probed| probed.standing == github::Standing::Merged)
        .map(|probed| probed.number)
        .collect();
    let mut effects = Vec::new();
    if let Some(seen) = &probe.merged {
        let mut moved: Vec<&github::Probed> = pulls
            .iter()
            .filter(|probed| merged.contains(&probed.number) && !seen.contains(&probed.number))
            .collect();
        moved.dedup_by(|one, two| one.base_ref == two.base_ref);
        effects.extend(
            moved
                .into_iter()
                .map(|probed| Effect::BaseMoved(project, probed.base_ref.clone())),
        );
    }
    probe.merged = Some(merged);
    for probed in pulls.iter().filter(|probed| probed.workspace_head) {
        let version = probed.version();
        for (workspace, watched) in watched.iter() {
            let ours = watched.scope.as_ref().is_some_and(|scope| {
                scope.project == project && scope.branch.as_str() == probed.head_ref
            });
            let differs = watched
                .stored
                .snapshot
                .as_ref()
                .is_none_or(|snapshot| !probed.matches(snapshot));
            if ours && differs && probe.poked.get(&(*workspace, probed.number)) != Some(&version) {
                probe
                    .poked
                    .insert((*workspace, probed.number), version.clone());
                effects.push(Effect::Poke(*workspace));
            }
        }
    }
    effects
}

/// One Workspace's probe: its pull request while an active window shows it,
/// and its head commit's checks while they run.
async fn workspace_probe(shared: &Shared, job: &Job) -> Vec<Effect> {
    let Job::Workspace {
        workspace,
        forge,
        number,
        sha,
        pull,
        checks,
        awaiting,
    } = job
    else {
        return Vec::new();
    };
    if forge.forge == Forge::Gitlab {
        return if gitlab::workspace_probe(shared, *workspace, forge, *number, sha, *awaiting, *pull)
            .await
        {
            vec![Effect::Poke(*workspace)]
        } else {
            Vec::new()
        };
    }
    let mut poke = false;
    if *pull && pull_probe(shared, *workspace, forge, *number).await {
        shared.review.forge.inner.poke(*workspace);
    }
    if *checks {
        poke |= checks_probe(shared, *workspace, forge, sha, *awaiting).await;
    }
    if poke {
        vec![Effect::Poke(*workspace)]
    } else {
        Vec::new()
    }
}

/// Asks about `workspace`'s pull request, conditionally; whether it differs
/// from the snapshot and wasn't poked for already.
async fn pull_probe(
    shared: &Shared,
    workspace: WorkspaceId,
    forge: &ForgeRepo,
    number: u64,
) -> bool {
    let inner = &shared.review.forge.inner;
    let path = github::pull_path(forge, number);
    let etag = inner.with(workspace, |watched| watched.probe.etags.get(&path).cloned());
    let Some(answer) = call(shared, forge, Lane::Interactive, &path, etag.as_deref()).await else {
        return false;
    };
    if !answer.ok() {
        return false;
    }
    let Some(probed) = github::pull(&answer.body) else {
        return false;
    };
    inner.with(workspace, |watched| {
        if let Some(etag) = answer.etag.clone() {
            watched.probe.etags.insert(path, etag);
        }
        let changed_known = etag.is_some() && answer.etag.as_ref() != etag.as_ref();
        let version = format!(
            "pull:{}:{}",
            answer.etag.as_deref().unwrap_or_default(),
            probed.version()
        );
        let differs = watched
            .stored
            .snapshot
            .as_ref()
            .is_none_or(|snapshot| !probed.matches(snapshot));
        let fresh = watched.probe.pull_poked.as_deref() != Some(&version);
        let wanted = differs || changed_known;
        if wanted && fresh {
            watched.probe.pull_poked = Some(version);
        }
        wanted && fresh
    })
}

/// Asks about the checks of commit `sha`, conditionally; whether they
/// changed since the last probe, finished while the snapshot says they run,
/// or (with `awaiting`) appeared for the pushed head.
async fn checks_probe(
    shared: &Shared,
    workspace: WorkspaceId,
    forge: &ForgeRepo,
    sha: &str,
    awaiting: bool,
) -> bool {
    let inner = &shared.review.forge.inner;
    let suites_path = github::suites_path(forge, sha);
    let status_path = github::status_path(forge, sha);
    let (suites_etag, status_etag) = inner.with(workspace, |watched| {
        (
            watched.probe.etags.get(&suites_path).cloned(),
            watched.probe.etags.get(&status_path).cloned(),
        )
    });
    let suites = call(
        shared,
        forge,
        Lane::Background,
        &suites_path,
        suites_etag.as_deref(),
    )
    .await;
    let status = call(
        shared,
        forge,
        Lane::Background,
        &status_path,
        status_etag.as_deref(),
    )
    .await;
    let read = |answer: &Option<ApiAnswer>, parse: fn(&[u8]) -> Option<github::Checks>| {
        answer
            .as_ref()
            .filter(|answer| answer.ok())
            .and_then(|answer| parse(&answer.body))
    };
    let (suites_read, status_read) = (read(&suites, github::suites), read(&status, github::status));
    let changed_known = [(&suites, &suites_etag), (&status, &status_etag)]
        .iter()
        .any(|(answer, before)| answer.as_ref().is_some_and(ApiAnswer::ok) && before.is_some());
    let pending = suites_read.is_some_and(|read| read.pending)
        || status_read.is_some_and(|read| read.pending);
    let appeared = suites_read.is_some_and(|read| read.suites > 0);
    inner.with(workspace, |watched| {
        for (path, answer) in [(suites_path, &suites), (status_path, &status)] {
            if let Some(etag) = answer
                .as_ref()
                .filter(|answer| answer.ok())
                .and_then(|answer| answer.etag.clone())
            {
                watched.probe.etags.insert(path, etag);
            }
        }
        let tag = |answer: &Option<ApiAnswer>| {
            answer
                .as_ref()
                .and_then(|answer| answer.etag.clone())
                .unwrap_or_default()
        };
        let version = format!(
            "checks:{sha}:{}:{}:{pending}:{appeared}",
            tag(&suites),
            tag(&status)
        );
        let snapshot_running = watched.stored.snapshot.as_ref().is_some_and(|snapshot| {
            snapshot
                .checks
                .iter()
                .any(|check| check.state == pr::CheckState::Pending)
        });
        let wanted = if awaiting {
            appeared
        } else if changed_known {
            true
        } else {
            snapshot_running && !pending && (suites_read.is_some() || status_read.is_some())
        };
        let fresh = watched.probe.poked.as_deref() != Some(&version);
        if wanted && fresh {
            watched.probe.poked = Some(version);
        }
        wanted && fresh
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::time::Duration;

    use ensemblr_core::review::CommitId;
    use ensemblr_core::review::pr::{CheckState, PrRef, PrSnapshot};
    use serde_json::json;

    use super::*;
    use crate::review::forge::fixture::{NUMBER, World};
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
                project,
                branch: snapshot.pr.head.clone(),
                forge: Some(forge.clone()),
                upstream: true,
                archived: false,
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
            include_str!("../../../tests/it/support/fake-glab"),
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
            Known::Forge {
                repo,
                asked: Some(forge.clone()),
                source: None,
            },
        );
        let project_probe = state.projects.entry(project).or_default();
        project_probe.at = Some(Instant::now());
        project_probe.last_successful = Some(chrono::Utc::now().timestamp());
        let watched = state.watched.get_mut(&world.workspace).unwrap();
        watched.scope = Some(Scope {
            project,
            branch: snapshot.pr.head.clone(),
            forge: Some(forge),
            upstream: true,
            archived: false,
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
            let scope = watch.scope.as_ref().unwrap();
            (scope.project, scope.forge.clone().unwrap())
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
            .map(|known| match known {
                Known::Forge { repo, .. } => repo.clone(),
            })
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
}
