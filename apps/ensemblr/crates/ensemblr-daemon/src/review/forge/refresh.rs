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
use ensemblr_core::{ProjectId, WorkspaceId, layers, project_key};
use ensemblr_protocol::{ChecksWant, Failure, RefreshFailure, RefreshProblem, ReviewFailure};
use tokio::time::Instant;

use super::facts::{self, Facts};
use super::lanes::Lane;
use super::monitor::{Awaiting, Extra, Known, Negative, RemoteRef, Scope, Watched};
use super::store::{self, Repo};
use super::{fetch, view};
use crate::git::RequestCommits;
use crate::review::feeds::Topic;
use crate::review::{merge, records};
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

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
/// has an upstream. A failed remote read leaves the last address in place.
pub(in crate::review) async fn note_scope(shared: &Shared, facts: &Facts, upstream: bool) {
    let read = crate::forge::remote_urls(&facts.root, &facts.remote).await;
    let forge = read
        .as_ref()
        .ok()
        .and_then(|urls| crate::forge::classify_remote(shared, urls, setting(facts)));
    shared.review.forge.inner.with(facts.workspace, |watched| {
        if let Ok(urls) = read {
            watched.remote_url = urls.into_iter().next();
        }
        watched.scope = Some(Scope {
            project: facts.project,
            branch: facts.branch.clone(),
            forge,
            upstream,
            archived: facts.archived,
        });
    });
}

/// The repository `facts`' remote names under the `git.forge` setting (ADR
/// 0239), as [`crate::forge::own_repository`] identifies it; `None` when
/// there is none to name.
///
/// # Errors
///
/// The git or `gh` read that failed.
pub(in crate::review) async fn forge_of(
    shared: &Shared,
    facts: &Facts,
) -> Result<Option<ForgeRepo>, Failure> {
    let urls = crate::forge::remote_urls(&facts.root, &facts.remote).await?;
    crate::forge::own_repository(shared, &facts.root, (&facts.remote, &urls), setting(facts)).await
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
/// Returns the git or forge CLI failure, or `NotGithub` when the remote names
/// no repository that can be verified.
pub(in crate::review) async fn repo(shared: &Shared, facts: &Facts) -> Result<Repo, Failure> {
    let asked = forge_of(shared, facts).await?;
    repo_for(shared, facts, asked.as_ref()).await
}

/// Whether `one` and `two` name the same repository, whatever the case of
/// its path.
pub(super) fn same_repo(one: &ForgeRepo, two: &ForgeRepo) -> bool {
    one.forge == two.forge
        && one.host.eq_ignore_ascii_case(&two.host)
        && one.path.eq_ignore_ascii_case(&two.path)
}

/// Resolves the verified repository `asked` for `facts` using `shared`.
/// Missing targets refuse before reading a cache or calling the forge.
/// Returns the forge lookup failure or `NotGithub` for a missing target.
pub(super) async fn repo_for(
    shared: &Shared,
    facts: &Facts,
    asked: Option<&ForgeRepo>,
) -> Result<Repo, Failure> {
    let asked = asked.ok_or(Failure::Review(ReviewFailure::NotGithub))?;
    let inner = &shared.review.forge.inner;
    let known = lock(&inner.state).repos.get(&facts.project).cloned();
    if let Some(Known {
        repo,
        asked: before,
    }) = known
        && same_repo(&before, asked)
    {
        return Ok(repo);
    }
    let repo = if let Some(repo) =
        store::repo(shared, facts.project).filter(|repo| same_repo(&repo.forge, asked))
    {
        repo
    } else {
        let repo = fetch::repo_view(&shared.config, &facts.root, asked).await?;
        store::put_repo(shared, facts.project, &repo, facts::now());
        repo
    };
    lock(&inner.state).repos.insert(
        facts.project,
        Known {
            repo: repo.clone(),
            asked: asked.clone(),
        },
    );
    Ok(repo)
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
    if let Some(Known { repo: known, asked }) = state.repos.get(&facts.project)
        && known.forge == repo.forge
    {
        let asked = asked.clone();
        state.repos.insert(
            facts.project,
            Known {
                repo: updated,
                asked,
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

/// Hands the live worker of `workspace` in `shared` its git view again, so it
/// works out the change stats with the request now stored. Does nothing when
/// that view can't be read.
fn restat(shared: &Shared, workspace: WorkspaceId) {
    if let Ok(git) = workspaces::git(shared, workspace) {
        shared.live.worktree_changed(workspace, Some(&git));
    }
}

/// Applies `fetched` to `facts` in `shared` and returns the fetched pull request.
/// Another request, or none, drops what was kept of the previous one, its
/// threads too. When the request's commits moved, the change stats are worked
/// out again, since a merged branch's base comes from them.
async fn apply(shared: &Arc<Shared>, facts: &Facts, fetched: Fetched) -> Option<PrSnapshot> {
    let workspace = facts.workspace;
    let now = facts::now();
    let Fetched {
        mut snapshot,
        threads,
        deployment_read,
        deployment,
    } = fetched;
    let commits = snapshot.as_ref().map(RequestCommits::from);
    let (stored, threads_changed, moved) = shared.review.forge.inner.with(workspace, |watched| {
        let moved = watched.stored.snapshot.as_ref().map(RequestCommits::from) != commits;
        let mut threads_changed = false;
        if watched.stored.snapshot.as_ref().map(|old| &old.pr.url)
            != snapshot.as_ref().map(|new| &new.pr.url)
        {
            watched.stored.checks_seen_at = None;
            watched.awaiting = None;
            watched.carried = None;
            watched.deployment = None;
            threads_changed = !std::mem::take(&mut watched.stored.threads).is_empty();
            watched.stored.threads_at = None;
            watched.threads_failure = None;
        }
        if let Some(snapshot) = &mut snapshot {
            let seen = snapshot.mergeable;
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
        watched.stored.snapshot.clone_from(&snapshot);
        watched.stored.fetched_at = Some(now);
        watched.stored.failure = None;
        watched.failures = 0;
        watched.retry_after = None;
        match threads {
            Some(Ok(threads)) => {
                threads_changed |= watched.stored.threads != threads;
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
        (watched.stored.clone(), threads_changed, moved)
    });
    store::save(shared, workspace, &stored);
    if moved {
        restat(shared, workspace);
    }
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
        shared.tasks.clone().spawn(async move {
            merge::close_out(&shared, workspace, number, MergeOrigin::Observed).await;
        });
    }
}

/// Publishes what `workspace` in `shared` may show ([`view::shown`]): the pill
/// and the number on the hub, the Checks tab to its followers, and the review
/// to its own when `threads_changed` or its pull request came into view or
/// left it.
pub(in crate::review) async fn put(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    threads_changed: bool,
) {
    let resolved = view::shown(shared, workspace).await;
    let (pill, number, turned) = shared.review.forge.inner.with(workspace, |watched| {
        let now = facts::now();
        let snapshot = resolved.snapshot(watched);
        let pill = pr::pill(
            snapshot,
            watched.checking(now),
            watched.awaiting_head(now).is_some(),
        );
        let number = snapshot.map(|snapshot| snapshot.pr.number);
        let shown = snapshot.map(|snapshot| snapshot.pr.url.clone());
        let turned = watched.shown != shown;
        watched.shown = shown;
        (pill, number, turned)
    });
    shared.live.hub.put_pr(workspace, pill, number);
    view::put_checks(shared, workspace).await;
    if threads_changed || turned {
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
/// and clears cached review data and stops the timer only when the forge is
/// turned off or no address of the remote names a repository.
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
    if matches!(failure, Failure::Review(ReviewFailure::NotGithub))
        && let Ok(urls) = crate::forge::remote_urls(&facts.root, &facts.remote).await
        && (setting(facts) == ForgeSetting::None
            || urls
                .iter()
                .all(|url| project_key::authority_and_path(url).is_none()))
    {
        let remote = urls.into_iter().next();
        let negative = Negative {
            setting: setting(facts),
            remote: remote.clone(),
        };
        let (stored, dropped) = shared.review.forge.inner.with(workspace, |watched| {
            let dropped = watched.stored.snapshot.is_some();
            watched.remote_url = remote;
            watched.negative = Some(negative);
            watched.stored = store::Stored::default();
            watched.deployment = None;
            watched.awaiting = None;
            watched.carried = None;
            (watched.stored.clone(), dropped)
        });
        store::save(shared, workspace, &stored);
        if dropped {
            restat(shared, workspace);
        }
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
/// lookup state of each of its Workspaces, so the next lookup asks again.
pub(in crate::review) fn forget_repo(shared: &Shared, project: ProjectId) {
    let mut state = lock(&shared.review.forge.inner.state);
    state.repos.remove(&project);
    for watched in state.watched.values_mut() {
        if watched
            .scope
            .as_ref()
            .is_some_and(|scope| scope.project == project)
        {
            watched.negative = None;
        }
    }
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
mod tests;
