//! One refresh of a Workspace's pull request: the pull request, its checks,
//! the threads and the deployment while they are wanted, then what follows
//! from it: the link and state events (only on a change), the pill on the
//! hub, the Checks feed, the close-out of a merge the log recorded open, and
//! the next deadline. Each CLI call holds one lane of its host for as long
//! as it runs, and the calls after the pull request's own run side by side.

use std::future::Future;
use std::sync::Arc;

use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting};
use ensemblr_core::review::ReviewEvent;
use ensemblr_core::review::merge::MergeOrigin;
use ensemblr_core::review::pr::{self, Carried, ForgeThread, Mergeable, PrSnapshot};
use ensemblr_core::{ProjectId, WorkspaceId, layers};
use ensemblr_protocol::{ChecksWant, Failure, RefreshFailure, RefreshProblem, ReviewFailure};
use tokio::time::Instant;

use super::facts::{self, Facts};
use super::lanes::Lane;
use super::monitor::{
    Awaiting, ConfigStamp, Extra, Known, Negative, RemoteCache, RemoteRef, Scope, Watched,
};
use super::store::{self, Repo};
use super::{fetch, view};
use crate::review::feeds::Topic;
use crate::review::{merge, records};
use crate::shared::Shared;
use crate::state::lock;

/// Delay before retrying a head race, limiting repeated pushes to one full read per ten seconds.
const HEAD_MOVED_RETRY: std::time::Duration = std::time::Duration::from_secs(10);

/// What one refresh read from the forge.
#[derive(Debug, Default)]
struct Fetched {
    snapshot: Option<PrSnapshot>,
    threads: Option<Result<Vec<ForgeThread>, Failure>>,
    /// The deployment was asked about.
    deployment_read: bool,
    deployment: Option<String>,
}

/// Asks the forge about `workspace`'s pull request now, for the user, and
/// acts on what it says; with `required`, marks the checks branch protection
/// requires (the merge preview's). The pull request, if the branch has one.
///
/// # Errors
///
/// What the forge CLI failed with, also kept as the Checks tab's refresh
/// failure; [`Failure::AlreadyArchived`] for an archived Workspace.
pub(in crate::review) async fn refresh(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    required: bool,
) -> Result<Option<PrSnapshot>, Failure> {
    refresh_in(shared, workspace, required, Lane::Interactive).await
}

/// [`refresh`], its calls taking `lane` of their host.
///
/// # Errors
///
/// As [`refresh`].
pub(in crate::review) async fn refresh_in(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    required: bool,
    lane: Lane,
) -> Result<Option<PrSnapshot>, Failure> {
    let inner = &shared.review.forge.inner;
    let held = inner.refresh_lock(workspace);
    let _held = held.lock().await;
    let facts = facts::live(shared, workspace)?;
    load(shared, workspace);
    inner.with(workspace, |watched| {
        watched.last_started = Some(Instant::now());
    });
    let fetched = Box::pin(fetch_all(shared, &facts, required, lane)).await;
    let upstream = view::tracking_tip(&facts).await;
    inner.with(workspace, |watched| {
        if watched.remote_ref == RemoteRef::Unread {
            watched.remote_ref = RemoteRef::Read(upstream);
        }
    });
    note_scope(shared, &facts, upstream.is_some()).await;
    let outcome = match fetched {
        Ok(fetched) => {
            inner.with(workspace, |watched| watched.negative = None);
            Ok(apply(shared, &facts, fetched).await)
        }
        Err(failure) => {
            failed(shared, &facts, &failure).await;
            Err(failure)
        }
    };
    schedule_next(shared, &facts, upstream.is_some());
    outcome
}

/// Reads `workspace`'s stored row the first time it is needed.
pub(in crate::review) fn load(shared: &Shared, workspace: WorkspaceId) {
    let inner = &shared.review.forge.inner;
    if inner.with(workspace, |watched| watched.loaded) {
        return;
    }
    let stored = store::load(shared, workspace);
    inner.with(workspace, |watched| {
        if !watched.loaded {
            watched.stored = stored;
            watched.loaded = true;
        }
    });
}

/// Keeps what the probes need to know of `facts`' Workspace: its Project,
/// its branch, its repository as its remote's address says and whether it
/// has an upstream. Only a successful remote read is remembered; a failed
/// one leaves the last verified address in place.
pub(in crate::review) async fn note_scope(shared: &Shared, facts: &Facts, upstream: bool) {
    let stamp = config_stamp(facts).await;
    let read = crate::git::cli::remote_url(&shared.config, &facts.root, &facts.remote).await;
    let remote = read.as_ref().ok().cloned().flatten();
    let forge = remote
        .as_deref()
        .and_then(|url| crate::forge::classify_url(shared, url, setting(facts)));
    shared.review.forge.inner.with(facts.workspace, |watched| {
        if read.is_ok() {
            watched.remote_cache = Some(RemoteCache {
                name: facts.remote.clone(),
                config: stamp,
                url: remote.clone(),
            });
        }
        watched.remote_url = remote;
        watched.scope = Some(Scope {
            project: facts.project,
            branch: facts.branch.clone(),
            forge,
            upstream,
            archived: facts.archived,
        });
    });
}

/// The repository `facts`' remote's address names, if its host has a forge
/// under the `git.forge` setting (ADR 0239); no request is sent.
pub(in crate::review) async fn forge_of(shared: &Shared, facts: &Facts) -> Option<ForgeRepo> {
    let url = remote_of(shared, facts).await?;
    crate::forge::classify_url(shared, &url, setting(facts))
}

/// `facts`' selected remote's raw address in `shared`, if it has one that
/// git can read.
pub(in crate::review) async fn remote_of(shared: &Shared, facts: &Facts) -> Option<String> {
    crate::git::cli::remote_url(&shared.config, &facts.root, &facts.remote)
        .await
        .ok()
        .flatten()
}

/// `facts`' `git.forge` setting.
fn setting(facts: &Facts) -> ForgeSetting {
    layers::forge(&facts.layers.layers()).0
}

/// Resolves the repository for `facts` in the daemon's `shared` state.
///
/// A remote on a forge host overrides stale stored metadata. In memory, the
/// repository the remote names identifies the lookup even when the forge
/// redirects it.
///
/// # Errors
///
/// Returns the forge CLI failure or a cached `NotGithub` for the checkout
/// fallback.
pub(in crate::review) async fn repo(shared: &Shared, facts: &Facts) -> Result<Repo, Failure> {
    let asked = forge_of(shared, facts).await;
    repo_for(shared, facts, asked.as_ref()).await
}

/// Whether `one` and `two` name the same repository, whatever the case of
/// its path.
pub(super) fn same_repo(one: &ForgeRepo, two: &ForgeRepo) -> bool {
    one.forge == two.forge
        && one.host.eq_ignore_ascii_case(&two.host)
        && one.path.eq_ignore_ascii_case(&two.path)
}

/// Resolves the repository for `facts` in `shared` from the repository its
/// remote names (`asked`), or, with none and the setting on `auto`, from the
/// checkout's default, which `gh` decides.
///
/// # Errors
///
/// Returns the forge CLI failure or a cached `NotGithub` for the checkout
/// fallback.
pub(super) async fn repo_for(
    shared: &Shared,
    facts: &Facts,
    asked: Option<&ForgeRepo>,
) -> Result<Repo, Failure> {
    if asked.is_none() && setting(facts) != ForgeSetting::Auto {
        return Err(Failure::Review(ReviewFailure::NotGithub));
    }
    let matches_stored = |repo: &Repo| match asked {
        Some(asked) => same_repo(&repo.forge, asked),
        None => repo.forge.forge == Forge::Github,
    };
    let same_request = |before: Option<&ForgeRepo>| match (before, asked) {
        (Some(before), Some(asked)) => same_repo(before, asked),
        (None, None) => true,
        _ => false,
    };
    let inner = &shared.review.forge.inner;
    let source = match asked {
        Some(_) => None,
        None => remote_of(shared, facts).await,
    };
    if asked.is_none()
        && inner.with(facts.workspace, |watched| {
            watched.negative.as_ref().is_some_and(|negative| {
                negative.setting == setting(facts) && negative.remote == source
            })
        })
    {
        return Err(Failure::Review(ReviewFailure::NotGithub));
    }
    let known = lock(&inner.state).repos.get(&facts.project).cloned();
    if let Some(Known::Forge {
        repo,
        asked: before,
        source: before_source,
    }) = &known
        && same_request(before.as_ref())
        && (asked.is_some() || (matches_stored(repo) && *before_source == source))
    {
        return Ok(repo.clone());
    }
    let stored = if asked.is_none() {
        None
    } else {
        store::repo(shared, facts.project).filter(matches_stored)
    };
    let repo = if let Some(repo) = stored {
        repo
    } else {
        let repo = view_repo(shared, facts, asked).await?;
        store::put_repo(shared, facts.project, &repo, facts::now());
        repo
    };
    lock(&inner.state).repos.insert(
        facts.project,
        Known::Forge {
            repo: repo.clone(),
            asked: asked.cloned(),
            source,
        },
    );
    Ok(repo)
}

/// Reads the repository's facts from the forge: the repository `asked`
/// names, or the checkout's own default on GitHub when the remote names none
/// and the setting is `auto`.
async fn view_repo(
    shared: &Shared,
    facts: &Facts,
    asked: Option<&ForgeRepo>,
) -> Result<Repo, Failure> {
    match asked {
        Some(forge) => fetch::repo_view(&shared.config, &facts.root, forge).await,
        None if setting(facts) == ForgeSetting::Auto => {
            super::github::fetch::repo_view(&shared.config, &facts.root, None).await
        }
        None => Err(Failure::Review(ReviewFailure::NotGithub)),
    }
}

/// Runs `call` holding a `lane` of `repo`'s host.
async fn held<T>(shared: &Shared, repo: &Repo, lane: Lane, call: impl Future<Output = T>) -> T {
    let _permit = shared
        .review
        .forge
        .inner
        .lanes
        .lane(repo.forge.forge, &repo.forge.host, lane)
        .await;
    call.await
}

/// Saves newly observed GitLab endpoint capabilities for `repo` in `shared` and `facts`' project.
fn save_capabilities(shared: &Shared, facts: &Facts, repo: &Repo) {
    if repo.forge.forge != Forge::Gitlab {
        return;
    }
    let capabilities = super::gitlab::fetch::capabilities(&shared.config, repo);
    if capabilities == repo.capabilities {
        return;
    }
    let updated = Repo {
        capabilities,
        ..repo.clone()
    };
    store::put_repo(shared, facts.project, &updated, facts::now());
    let mut state = lock(&shared.review.forge.inner.state);
    if let Some(Known::Forge {
        repo: known,
        asked,
        source,
    }) = state.repos.get(&facts.project)
        && known.forge == repo.forge
    {
        let (asked, source) = (asked.clone(), source.clone());
        state.repos.insert(
            facts.project,
            Known::Forge {
                repo: updated,
                asked,
                source,
            },
        );
    }
}

/// Fetches the pull request for `facts` using `shared`, reads required checks
/// when `required` is set, and the threads and the deployment when a
/// follower of the Checks feed wants them. Every call after the pull request
/// itself runs beside the others.
///
/// # Errors
///
/// Returns repository, pull request, or check lookup failures.
async fn fetch_all(
    shared: &Shared,
    facts: &Facts,
    required: bool,
    lane: Lane,
) -> Result<Fetched, Failure> {
    let config = &shared.config;
    let repo = repo(shared, facts).await?;
    let snapshot = held(
        shared,
        &repo,
        lane,
        fetch::pr_view(config, &facts.worktree, &repo, &facts.branch),
    )
    .await;
    save_capabilities(shared, facts, &repo);
    let Some(mut snapshot) = snapshot? else {
        return Ok(Fetched::default());
    };
    let number = snapshot.pr.number;
    let (want, commented) = refresh_wants(shared, facts, &snapshot);
    let (checks, required_names, threads, deployment) = tokio::join!(
        held(
            shared,
            &repo,
            lane,
            fetch::pr_checks(config, &facts.worktree, &repo, number, false, snapshot.head)
        ),
        async {
            if required {
                Some(
                    held(
                        shared,
                        &repo,
                        lane,
                        fetch::pr_checks(
                            config,
                            &facts.worktree,
                            &repo,
                            number,
                            true,
                            snapshot.head,
                        ),
                    )
                    .await,
                )
            } else {
                None
            }
        },
        async {
            if want.threads || commented {
                Some(
                    held(
                        shared,
                        &repo,
                        lane,
                        fetch::threads(config, &repo, &snapshot),
                    )
                    .await,
                )
            } else {
                None
            }
        },
        async {
            if want.deployment {
                Some(
                    held(
                        shared,
                        &repo,
                        lane,
                        fetch::deployment(config, &repo, snapshot.head),
                    )
                    .await,
                )
            } else {
                None
            }
        },
    );
    save_capabilities(shared, facts, &repo);
    snapshot.checks = checks?;
    if let Some(names) = required_names {
        let names: Vec<String> = names?.into_iter().map(|check| check.name).collect();
        for check in &mut snapshot.checks {
            check.required = Some(names.contains(&check.name));
        }
    }
    let deployment_read = deployment.is_some();
    let deployment = deployment.and_then(|read| {
        read.unwrap_or_else(|failure| {
            tracing::debug!(%failure, "couldn't read the deployment preview");
            None
        })
    });
    Ok(Fetched {
        snapshot: Some(snapshot),
        threads,
        deployment_read,
        deployment,
    })
}

/// Returns the Checks feed's requested surfaces and whether `snapshot` needs a thread refresh.
/// Uses the followers and stored thread metadata in `shared` for `facts`' Workspace.
fn refresh_wants(shared: &Shared, facts: &Facts, snapshot: &PrSnapshot) -> (ChecksWant, bool) {
    let inner = &shared.review.forge.inner;
    let followers = shared
        .review
        .feeds
        .followers(&Topic::Checks(facts.workspace));
    let want = inner.want(facts.workspace, &followers);
    let commented = inner.with(facts.workspace, |watched| {
        let stored = &watched.stored;
        stored.threads_at.is_none()
            || stored
                .snapshot
                .as_ref()
                .map(|old| (&old.pr.url, old.comments))
                != Some((&snapshot.pr.url, snapshot.comments))
    });
    (want, commented)
}

/// Applies `fetched` to `facts` in `shared` and returns the fetched pull request.
async fn apply(shared: &Arc<Shared>, facts: &Facts, fetched: Fetched) -> Option<PrSnapshot> {
    let workspace = facts.workspace;
    let now = facts::now();
    let Fetched {
        mut snapshot,
        threads,
        deployment_read,
        deployment,
    } = fetched;
    let (stored, threads_changed) = shared.review.forge.inner.with(workspace, |watched| {
        if watched.stored.snapshot.as_ref().map(|old| &old.pr.url)
            != snapshot.as_ref().map(|new| &new.pr.url)
        {
            watched.stored.checks_seen_at = None;
            watched.awaiting = None;
        }
        if let Some(snapshot) = &mut snapshot {
            let seen = snapshot.mergeable;
            if watched
                .stored
                .snapshot
                .as_ref()
                .is_some_and(|old| old.pr.url != snapshot.pr.url)
            {
                watched.carried = None;
                watched.deployment = None;
            }
            snapshot.mergeable = pr::carry_mergeable(watched.carried.as_ref(), snapshot, now);
            if seen != Mergeable::Unknown {
                watched.carried = Some(Carried {
                    head: snapshot.head,
                    mergeable: seen,
                    at: now,
                });
            }
            if !snapshot.checks.is_empty() {
                watched.stored.checks_seen_at = Some(now);
            }
            watched.extras.retain(|_, extra| *extra != Extra::Push);
            if watched
                .awaiting
                .is_some_and(|Awaiting { pushed, .. }| pushed == snapshot.head)
            {
                watched.awaiting = None;
            }
        }
        if snapshot.is_none() {
            watched.deployment = None;
        }
        watched.stored.snapshot.clone_from(&snapshot);
        watched.stored.fetched_at = Some(now);
        watched.stored.failure = None;
        watched.failures = 0;
        watched.retry_after = None;
        let mut threads_changed = false;
        match threads {
            Some(Ok(threads)) => {
                threads_changed = watched.stored.threads != threads;
                watched.stored.threads = threads;
                watched.stored.threads_at = Some(now);
                watched.threads_failure = None;
            }
            Some(Err(failure)) => watched.threads_failure = Some(refresh_failure(&failure, now)),
            None => {}
        }
        if deployment_read {
            watched.deployment = deployment;
        }
        (watched.stored.clone(), threads_changed)
    });
    store::save(shared, workspace, &stored);
    if let Some(snapshot) = &snapshot {
        record(shared, workspace, snapshot);
    }
    put(shared, workspace, threads_changed).await;
    snapshot
}

/// Records `snapshot` for `workspace` in `shared` and closes out a merge that
/// the log recorded open.
fn record(shared: &Arc<Shared>, workspace: WorkspaceId, snapshot: &PrSnapshot) {
    let (linked, mut recorded) = shared.review.records.read(workspace, |state| {
        state.pr.as_ref().map_or((false, None), |record| {
            (
                record.pr.url.eq_ignore_ascii_case(&snapshot.pr.url),
                record.state.clone(),
            )
        })
    });
    let number = snapshot.pr.number;
    let write = |event| {
        if let Err(failure) = records::record(shared, workspace, event, |_| Ok(())) {
            tracing::warn!(%workspace, %failure, "couldn't record the pull request");
        }
    };
    if !linked {
        write(ReviewEvent::PullRequestLinked {
            pr: snapshot.pr.clone(),
        });
        recorded = None;
    }
    if recorded.as_ref() == Some(&snapshot.state) {
        return;
    }
    let due = pr::close_out_due(recorded.as_ref(), &snapshot.state);
    write(ReviewEvent::PullRequestStateChanged {
        number,
        state: snapshot.state.clone(),
    });
    if due {
        let shared = Arc::clone(shared);
        tokio::spawn(async move {
            merge::close_out(&shared, workspace, number, MergeOrigin::Observed).await;
        });
    }
}

/// The pill on the hub, the Checks tab to its followers, and the review to
/// its own when the forge's threads changed.
pub(in crate::review) async fn put(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    threads_changed: bool,
) {
    let (pill, number) = shared.review.forge.inner.with(workspace, |watched| {
        let now = facts::now();
        (
            pr::pill(
                watched.stored.snapshot.as_ref(),
                watched.checking(now),
                watched.awaiting_head(now).is_some(),
            ),
            watched
                .stored
                .snapshot
                .as_ref()
                .map(|snapshot| snapshot.pr.number),
        )
    });
    shared.live.hub.put_pr(workspace, pill, number);
    view::put_checks(shared, workspace).await;
    if threads_changed {
        crate::review::comments::put(shared, workspace).await;
    }
}

/// The Checks tab's words for `failure`, since `now`.
fn refresh_failure(failure: &Failure, now: i64) -> RefreshFailure {
    let problem = match failure {
        Failure::GhUnavailable => RefreshProblem::GhUnavailable,
        Failure::Review(ReviewFailure::GhNotAuthenticated) => RefreshProblem::GhNotAuthenticated,
        Failure::Review(ReviewFailure::GhRateLimited { retry_after_s }) => {
            RefreshProblem::GhRateLimited {
                retry_after_s: *retry_after_s,
            }
        }
        Failure::GlabUnavailable | Failure::Review(ReviewFailure::GlabUnavailable) => {
            RefreshProblem::GlabUnavailable
        }
        Failure::Review(ReviewFailure::GlabNotAuthenticated { host }) => {
            RefreshProblem::GlabNotAuthenticated { host: host.clone() }
        }
        Failure::Review(ReviewFailure::GlabRateLimited { retry_after_s }) => {
            RefreshProblem::GlabRateLimited {
                retry_after_s: *retry_after_s,
            }
        }
        Failure::Review(ReviewFailure::GlabFailed { .. }) | Failure::GlabFailed { .. } => {
            RefreshProblem::GlabFailed
        }
        _ => RefreshProblem::GhFailed,
    };
    RefreshFailure {
        problem,
        since: now,
    }
}

/// Applies `failure` to the Workspace described by `facts` in `shared`.
/// Keeps the last good snapshot on refresh failures, retries head races,
/// and clears cached review data when the repository has no forge.
async fn failed(shared: &Arc<Shared>, facts: &Facts, failure: &Failure) {
    let workspace = facts.workspace;
    if matches!(failure, Failure::Review(ReviewFailure::HeadMoved { .. })) {
        shared
            .review
            .forge
            .inner
            .schedule(workspace, Instant::now() + HEAD_MOVED_RETRY);
        return;
    }
    if matches!(failure, Failure::Review(ReviewFailure::NotGithub)) {
        let remote = remote_of(shared, facts).await;
        let negative = Negative {
            setting: setting(facts),
            remote: remote.clone(),
        };
        let stored = shared.review.forge.inner.with(workspace, |watched| {
            watched.remote_url = remote;
            watched.negative = Some(negative);
            watched.stored = store::Stored::default();
            watched.deployment = None;
            watched.awaiting = None;
            watched.carried = None;
            watched.stored.clone()
        });
        store::save(shared, workspace, &stored);
        put(shared, workspace, true).await;
        return;
    }
    let now = facts::now();
    let stored = shared.review.forge.inner.with(workspace, |watched| {
        let since = watched
            .stored
            .failure
            .as_ref()
            .map_or(now, |failure| failure.since);
        watched.stored.failure = Some(RefreshFailure {
            since,
            ..refresh_failure(failure, now)
        });
        watched.failures = watched.failures.saturating_add(1);
        watched.retry_after = match failure {
            Failure::Review(
                ReviewFailure::GhRateLimited {
                    retry_after_s: Some(seconds),
                }
                | ReviewFailure::GlabRateLimited {
                    retry_after_s: Some(seconds),
                },
            ) => Some(std::time::Duration::from_secs(u64::from(*seconds))),
            _ => None,
        };
        watched.stored.clone()
    });
    store::save(shared, workspace, &stored);
    put(shared, workspace, false).await;
}

/// Drops `project`'s cached repository answer in `shared`, and the negative
/// lookup state and remembered remote address of each of its Workspaces, so
/// the next lookup asks again.
pub(in crate::review) fn forget_repo(shared: &Shared, project: ProjectId) {
    let mut state = lock(&shared.review.forge.inner.state);
    state.repos.remove(&project);
    for watched in state.watched.values_mut() {
        if watched
            .scope
            .as_ref()
            .is_none_or(|scope| scope.project == project)
        {
            watched.remote_cache = None;
        }
        if watched
            .scope
            .as_ref()
            .is_some_and(|scope| scope.project == project)
        {
            watched.negative = None;
        }
    }
}

/// The stamp of the git `config` shared by `facts`' worktree, found through
/// the repository's own common directory (a worktree's `.git` is a file), as
/// a second guard beside the watcher; `None` when it can't be read or pulls
/// in other files (`include`, `includeIf`), or doesn't hold the selected
/// remote's own section (so its address may come from a global config), whose
/// changes it can't see; nothing is remembered against it then.
async fn config_stamp(facts: &Facts) -> Option<ConfigStamp> {
    let (worktree, remote) = (facts.worktree.clone(), facts.remote.clone());
    tokio::task::spawn_blocking(move || {
        let repo = crate::git::read::open(&worktree).ok()?;
        let path = repo.common_dir().join("config");
        let meta = std::fs::metadata(&path).ok()?;
        let text = std::fs::read_to_string(&path).ok()?;
        let lower = text.to_ascii_lowercase();
        let section = format!("[remote \"{remote}\"]");
        let local_url = text
            .lines()
            .skip_while(|line| line.trim() != section)
            .skip(1)
            .take_while(|line| !line.trim_start().starts_with('['))
            .any(|line| {
                line.trim_start()
                    .split_once('=')
                    .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("url"))
            });
        if lower.contains("[include") || !local_url {
            return None;
        }
        Some((meta.modified().ok()?, meta.len()))
    })
    .await
    .ok()
    .flatten()
}

/// Drops `workspace`'s remembered remote address in `shared`, because its
/// refs or configuration may have changed under the watcher.
pub(in crate::review) fn forget_remote(shared: &Shared, workspace: WorkspaceId) {
    shared
        .review
        .forge
        .inner
        .with(workspace, |watched| watched.remote_cache = None);
}

/// `facts`' selected remote's raw address in `shared`, from the address
/// remembered for its name when there is one, else read from git and
/// remembered. A read failure is returned and remembers nothing.
///
/// # Errors
///
/// The git failure when the remote can't be read.
pub(super) async fn remembered_remote(
    shared: &Shared,
    facts: &Facts,
) -> Result<Option<String>, Failure> {
    let stamp = config_stamp(facts).await;
    let hit = shared.review.forge.inner.with(facts.workspace, |watched| {
        watched
            .remote_cache
            .as_ref()
            .filter(|cache| cache.name == facts.remote && stamp.is_some() && cache.config == stamp)
            .map(|cache| cache.url.clone())
    });
    if let Some(url) = hit {
        return Ok(url);
    }
    let url = crate::git::cli::remote_url(&shared.config, &facts.root, &facts.remote).await?;
    shared.review.forge.inner.with(facts.workspace, |watched| {
        watched.remote_cache = Some(RemoteCache {
            name: facts.remote.clone(),
            config: stamp,
            url: url.clone(),
        });
    });
    Ok(url)
}

/// Whether `watched`, the Workspace of `facts`, found no forge under the
/// settings and remote it has now. One Workspace's opt-out never suspends
/// another's refreshes.
fn suspended(watched: &Watched, facts: &Facts) -> bool {
    let Some(negative) = &watched.negative else {
        return false;
    };
    negative.setting == setting(facts) && negative.remote == watched.remote_url
}

/// Whether `facts`' Workspace has a tier: the monitor refreshes it on a
/// timer.
pub(super) fn has_tier(shared: &Shared, facts: &Facts, upstream: bool) -> bool {
    let inner = &shared.review.forge.inner;
    inner.with(facts.workspace, |watched| {
        let forge = !suspended(watched, facts);
        let tier = watched.tier_facts((forge, upstream, facts.archived), facts::now());
        pr::tier(&tier).is_some()
    })
}

/// Puts `facts`' Workspace back in the queue for when its tier, backoff or
/// extras say.
pub(super) fn schedule_next(shared: &Shared, facts: &Facts, upstream: bool) {
    let inner = &shared.review.forge.inner;
    let now = Instant::now();
    let next = {
        let mut state = lock(&inner.state);
        let state = &mut *state;
        let watched = state.watched.entry(facts.workspace).or_default();
        watched.extras.retain(|at, _| *at > now);
        let forge = !suspended(watched, facts);
        let tier = watched.tier_facts((forge, upstream, facts.archived), facts::now());
        watched.next(&tier, &state.queue, now)
    };
    if let Some(next) = next {
        inner.schedule(facts.workspace, next);
    }
}

#[cfg(test)]
mod tests {
    use super::{Negative, Scope, Watched, facts, lock, repo, store};
    use crate::review::forge::fixture::{World, git};
    use ensemblr_core::forge::ForgeSetting;

    /// A new pull request drops the old deployment, check grace and awaited head.
    #[tokio::test]
    async fn a_new_pull_request_number_drops_the_old_deployment() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        let mut snapshot = super::refresh(&world.shared, world.workspace, false)
            .await
            .unwrap()
            .unwrap();
        let inner = &world.shared.review.forge.inner;
        inner.with(world.workspace, |watched| {
            watched.deployment = Some("https://old.example.test".to_owned());
            watched.stored.checks_seen_at = Some(1);
            watched.awaiting = Some(super::Awaiting {
                pushed: snapshot.head,
                at: 1,
            });
        });
        let same = super::Fetched {
            snapshot: Some(snapshot.clone()),
            ..Default::default()
        };
        super::apply(&world.shared, &facts, same).await;
        assert!(
            inner
                .with(world.workspace, |watched| watched.deployment.clone())
                .is_some()
        );
        snapshot.pr.number += 1;
        snapshot.pr.url = ensemblr_core::forge::change_url(
            &ensemblr_core::forge::ForgeRepo::new(
                ensemblr_core::forge::Forge::Github,
                "github.com",
                "octocat/demo",
            ),
            snapshot.pr.number,
        );
        snapshot.checks.clear();
        inner.with(world.workspace, |watched| {
            watched.awaiting = Some(super::Awaiting {
                pushed: snapshot.head,
                at: 1,
            });
        });
        let next = super::Fetched {
            snapshot: Some(snapshot),
            ..Default::default()
        };
        super::apply(&world.shared, &facts, next).await;
        assert_eq!(
            inner.with(world.workspace, |watched| watched.deployment.clone()),
            None
        );
        assert!(inner.with(
            world.workspace,
            |watched| watched.stored.checks_seen_at.is_none() && watched.awaiting.is_none()
        ));
        inner.with(world.workspace, |watched| {
            watched.stored.checks_seen_at = Some(1);
        });
        super::apply(&world.shared, &facts, super::Fetched::default()).await;
        assert!(inner.with(
            world.workspace,
            |watched| watched.stored.checks_seen_at.is_none() && watched.awaiting.is_none()
        ));
    }

    /// A head race preserves the good snapshot and schedules a complete refresh without a CLI failure.
    #[tokio::test]
    async fn a_moved_gitlab_head_retries_without_a_github_failure() {
        let world = World::new().await;
        let snapshot = super::refresh(&world.shared, world.workspace, false)
            .await
            .unwrap()
            .unwrap();
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        let inner = &world.shared.review.forge.inner;
        inner.stop();
        lock(&inner.state).queue = super::super::queue::Queue::new();
        let failure =
            ensemblr_protocol::Failure::Review(ensemblr_protocol::ReviewFailure::HeadMoved {
                expected: snapshot.head,
                actual: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".parse().unwrap(),
            });
        super::failed(&world.shared, &facts, &failure).await;
        super::schedule_next(&world.shared, &facts, true);
        inner.with(world.workspace, |watch| {
            assert_eq!(watch.stored.snapshot.as_ref(), Some(&snapshot));
            assert!(watch.stored.failure.is_none());
            assert_eq!(watch.failures, 0);
        });
        let due = lock(&inner.state).queue.next().unwrap();
        assert!(due > tokio::time::Instant::now() + std::time::Duration::from_secs(5));
        assert!(due <= tokio::time::Instant::now() + super::HEAD_MOVED_RETRY);
    }

    /// An opt-out hides cached metadata immediately and clears its snapshot on refresh.
    #[tokio::test]
    async fn opting_out_hides_and_clears_a_cached_review() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                "origin",
                "https://github.com/octocat/demo.git",
            ],
        );
        super::refresh(&world.shared, world.workspace, false)
            .await
            .unwrap();
        let before = super::view::checks_view(&world.shared, world.workspace).await;
        assert_eq!(before.forge, Some(ensemblr_core::forge::Forge::Github));
        assert!(before.pr.is_some());
        crate::projects::set_personal(
            &world.shared,
            facts.project,
            ensemblr_core::layers::PersonalSetting::Forge(Some(ForgeSetting::None)),
        )
        .unwrap();
        let view = super::view::checks_view(&world.shared, world.workspace).await;
        assert!(view.forge.is_none());
        assert!(view.pr.is_none());
        assert!(view.merge_policy.is_none());
        assert!(view.failure.is_none());
        assert!(
            super::refresh(&world.shared, world.workspace, false)
                .await
                .is_err()
        );
        world
            .shared
            .review
            .forge
            .inner
            .with(world.workspace, |watch| {
                assert!(watch.stored.snapshot.is_none());
                assert!(watch.stored.failure.is_none());
            });
        assert!(
            store::load(&world.shared, world.workspace)
                .snapshot
                .is_none()
        );
    }

    /// Switches the Workspace's remote to a fork after caching the upstream.
    #[tokio::test]
    async fn a_fork_remote_replaces_the_cached_and_stored_upstream() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        let upstream = repo(&world.shared, &facts).await.unwrap();
        assert_eq!(upstream.slug(), "octocat/demo");
        assert_eq!(store::repo(&world.shared, facts.project), Some(upstream));

        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "git@github.com:contributor/demo.git",
            ],
        );
        world.write(
            "repo.json",
            r#"{"nameWithOwner":"contributor/demo","url":"https://github.com/contributor/demo","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}"#,
        );
        world.write("log", "");

        let fork = repo(&world.shared, &facts).await.unwrap();
        assert_eq!(fork.slug(), "contributor/demo");
        assert_eq!(store::repo(&world.shared, facts.project), Some(fork));
        assert!(
            world
                .log()
                .starts_with("repo view github.com/contributor/demo --json ")
        );
    }

    /// Reuses the canonical repository returned for the remote's old name.
    #[tokio::test]
    async fn a_renamed_repository_is_fetched_once_for_its_old_remote_slug() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "https://github.com/old/name.git",
            ],
        );
        world.write(
            "repo.json",
            r#"{"nameWithOwner":"new/name","url":"https://github.com/new/name","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}"#,
        );
        world.write("log", "");

        assert_eq!(
            repo(&world.shared, &facts).await.unwrap().slug(),
            "new/name"
        );
        assert_eq!(
            repo(&world.shared, &facts).await.unwrap().slug(),
            "new/name"
        );
        let calls = world.log();
        assert_eq!(calls.lines().count(), 1, "{calls}");
        assert!(
            calls.starts_with("repo view github.com/old/name --json "),
            "{calls}"
        );
    }

    /// Reuses matching repository metadata across case differences.
    #[tokio::test]
    async fn a_matching_cached_repository_skips_the_github_cli() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        let cached = repo(&world.shared, &facts).await.unwrap();
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "https://github.com/OctoCat/Demo.git",
            ],
        );
        world.write("log", "");

        assert_eq!(repo(&world.shared, &facts).await.unwrap(), cached);
        assert!(world.log().is_empty(), "{}", world.log());
    }

    /// Preserves the checkout lookup for a remote on a host other than github.com.
    #[tokio::test]
    async fn a_non_github_com_remote_uses_bare_repo_view() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "https://github.example.com/octocat/demo.git",
            ],
        );
        world.write("log", "");

        assert_eq!(
            repo(&world.shared, &facts).await.unwrap().slug(),
            "octocat/demo"
        );
        assert!(
            world.log().starts_with("repo view --json "),
            "{}",
            world.log()
        );
    }

    /// Looks up a GitHub remote even after caching a negative checkout lookup.
    #[tokio::test]
    async fn a_github_remote_overrides_the_cached_not_github_result() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        std::fs::remove_file(world.gh.join("repo.json")).unwrap();
        assert!(matches!(
            repo(&world.shared, &facts).await,
            Err(ensemblr_protocol::Failure::Review(
                ensemblr_protocol::ReviewFailure::NotGithub
            ))
        ));
        git(
            &facts.root,
            &[
                "remote",
                "set-url",
                &facts.remote,
                "https://github.com/octocat/demo.git",
            ],
        );
        world.write(
            "repo.json",
            r#"{"nameWithOwner":"octocat/demo","url":"https://github.com/octocat/demo","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}"#,
        );
        world.write("log", "");

        assert_eq!(
            repo(&world.shared, &facts).await.unwrap().slug(),
            "octocat/demo"
        );
        assert!(
            world
                .log()
                .starts_with("repo view github.com/octocat/demo --json ")
        );
    }

    /// Keeps upstream PR numbers out of fork actions and links the fork's PR.
    #[tokio::test]
    async fn switching_repositories_relinks_the_same_number_without_editing_the_wrong_pr() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        let upstream = super::refresh(&world.shared, world.workspace, false)
            .await
            .unwrap()
            .unwrap();
        let fork_url = "https://github.com/contributor/demo";
        git(&facts.root, &["remote", "set-url", &facts.remote, fork_url]);
        let repo_json = std::fs::read_to_string(world.gh.join("repo.json")).unwrap();
        world.write(
            "repo.json",
            &repo_json.replace("octocat/demo", "contributor/demo"),
        );
        world.write("log", "");

        assert!(matches!(
            super::super::actions::mark_ready(&world.shared, world.workspace).await,
            Err(ensemblr_protocol::Failure::Review(
                ensemblr_protocol::ReviewFailure::NoPullRequest
            ))
        ));
        super::super::actions::retarget(&world.shared, world.workspace, "develop")
            .await
            .unwrap();
        assert!(
            !world
                .log()
                .lines()
                .any(|line| line.starts_with("pr ready ") || line.starts_with("pr edit "))
        );

        let pr_file = format!("pr-{}.json", world.branch);
        let pr_json = std::fs::read_to_string(world.gh.join(&pr_file)).unwrap();
        world.write(
            &pr_file,
            &pr_json.replace("octocat/demo", "contributor/demo"),
        );
        let fork = super::refresh(&world.shared, world.workspace, false)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(fork.pr.number, upstream.pr.number);
        assert!(fork.pr.belongs_to(&ensemblr_core::forge::ForgeRepo::new(
            ensemblr_core::forge::Forge::Github,
            "github.com",
            "contributor/demo"
        )));
        assert_eq!(
            world.shared.review.records.read(world.workspace, |state| {
                state.pr.as_ref().map(|record| record.pr.url.clone())
            }),
            Some(fork.pr.url)
        );
    }

    /// Ignores a numeric selector that GitHub CLI resolves to another branch.
    #[tokio::test]
    async fn a_numeric_branch_does_not_match_an_unrelated_pull_request_number() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        let repo = repo(&world.shared, &facts).await.unwrap();
        let pr_file = format!("pr-{}.json", world.branch);
        let pr_json = std::fs::read_to_string(world.gh.join(pr_file)).unwrap();
        world.write("pr-7.json", &pr_json);

        let snapshot = super::fetch::pr_view(
            &world.shared.config,
            &facts.worktree,
            &repo,
            &ensemblr_core::BranchName::new("7").unwrap(),
        )
        .await
        .unwrap();

        assert!(snapshot.is_none());
    }
    /// A negative lookup applies only under its own settings and raw remote address.
    #[tokio::test]
    async fn a_negative_lookup_applies_only_under_its_own_settings_and_remote() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        let mut watched = Watched {
            remote_url: Some("git@alias-one:o/r.git".to_owned()),
            negative: Some(Negative {
                setting: ForgeSetting::Auto,
                remote: Some("git@alias-one:o/r.git".to_owned()),
            }),
            ..Watched::default()
        };
        facts.layers.committed.git.forge = Some(ForgeSetting::Auto);
        assert!(super::suspended(&watched, &facts));
        watched.remote_url = Some("git@alias-two:o/r.git".to_owned());
        assert!(!super::suspended(&watched, &facts));
        watched.remote_url = Some("git@alias-one:o/r.git".to_owned());
        facts.layers.committed.git.forge = Some(ForgeSetting::Github);
        assert!(!super::suspended(&watched, &facts));
    }

    /// Dropping a Project's cached answer clears its Workspaces' negative state too.
    #[tokio::test]
    async fn forgetting_a_repository_clears_negative_state_of_its_workspaces() {
        let world = World::new().await;
        let facts = facts::live(&world.shared, world.workspace).unwrap();
        repo(&world.shared, &facts).await.unwrap();
        world
            .shared
            .review
            .forge
            .inner
            .with(world.workspace, |watched| {
                watched.scope = Some(Scope {
                    project: facts.project,
                    branch: facts.branch.clone(),
                    forge: None,
                    upstream: false,
                    archived: false,
                });
                watched.negative = Some(Negative {
                    setting: ForgeSetting::Auto,
                    remote: None,
                });
            });
        super::forget_repo(&world.shared, facts.project);
        assert!(
            !lock(&world.shared.review.forge.inner.state)
                .repos
                .contains_key(&facts.project)
        );
        world
            .shared
            .review
            .forge
            .inner
            .with(world.workspace, |watched| {
                assert!(watched.negative.is_none());
            });
    }

    /// Explicit forge settings cannot revive cached metadata when the remote no longer resolves.
    #[tokio::test]
    async fn a_disabled_forge_cannot_reuse_a_cached_repository() {
        let world = World::new().await;
        let mut facts = facts::live(&world.shared, world.workspace).unwrap();
        repo(&world.shared, &facts).await.unwrap();
        facts.layers.committed.git.forge = Some(ForgeSetting::None);
        assert!(matches!(
            super::repo_for(&world.shared, &facts, None).await,
            Err(ensemblr_protocol::Failure::Review(
                ensemblr_protocol::ReviewFailure::NotGithub
            ))
        ));
    }

    /// A refresh must not swallow a tracking-ref transition the watcher has not observed yet.
    #[tokio::test]
    async fn refresh_preserves_the_watchers_last_tracking_ref() {
        let world = World::new().await;
        let before = super::RemoteRef::Read(None);
        world
            .shared
            .review
            .forge
            .inner
            .with(world.workspace, |watch| watch.remote_ref = before);
        super::refresh(&world.shared, world.workspace, false)
            .await
            .unwrap();
        world
            .shared
            .review
            .forge
            .inner
            .with(world.workspace, |watch| {
                assert_eq!(watch.remote_ref, before);
            });
    }
}
