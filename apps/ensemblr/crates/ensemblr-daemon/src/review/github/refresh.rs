//! One refresh of a Workspace's pull request: `pr view`, `pr checks`, the
//! threads and the deployment while Checks shows, then what follows from
//! it: the link and state events (only on a change), the pill on the hub,
//! the Checks feed, the close-out of a merge the log recorded open, and the
//! next deadline.

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::review::ReviewEvent;
use ensemblr_core::review::merge::MergeOrigin;
use ensemblr_core::review::pr::{self, Carried, GithubThread, Mergeable, PrSnapshot};
use ensemblr_protocol::{Failure, RefreshFailure, RefreshProblem, ReviewFailure};
use tokio::time::Instant;

use super::facts::{self, Facts};
use super::monitor::{Extra, Known, RemoteRef};
use super::store::{self, Repo};
use super::{fetch, view};
use crate::review::feeds::Topic;
use crate::review::{merge, records};
use crate::shared::Shared;
use crate::state::lock;

/// What one refresh read from GitHub.
#[derive(Debug, Default)]
struct Fetched {
    snapshot: Option<PrSnapshot>,
    threads: Option<Result<Vec<GithubThread>, Failure>>,
    /// The deployment was asked about.
    deployment_read: bool,
    deployment: Option<String>,
}

/// Asks GitHub about `workspace`'s pull request now, and acts on what it
/// says; with `required`, marks the checks branch protection requires (the
/// merge preview's). The pull request, if the branch has one.
///
/// # Errors
///
/// What `gh` failed with, also kept as the Checks tab's refresh failure;
/// [`Failure::AlreadyArchived`] for an archived Workspace.
pub(in crate::review) async fn refresh(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    required: bool,
) -> Result<Option<PrSnapshot>, Failure> {
    let inner = &shared.review.github.inner;
    let held = inner.refresh_lock(workspace);
    let _held = held.lock().await;
    let facts = facts::live(shared, workspace)?;
    load(shared, workspace);
    let permit = inner.permits.acquire().await;
    inner.with(workspace, |watched| {
        watched.last_started = Some(Instant::now());
    });
    let fetched = fetch_all(shared, &facts, required).await;
    drop(permit);
    let upstream = view::tracking_tip(&facts).await;
    inner.with(workspace, |watched| {
        watched.remote_ref = RemoteRef::Read(upstream);
    });
    let outcome = match fetched {
        Ok(fetched) => Ok(apply(shared, &facts, fetched).await),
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
    let inner = &shared.review.github.inner;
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

/// `facts`' Project's repository: what is known, then the store, then
/// `gh repo view`, once.
pub(in crate::review) async fn repo(shared: &Shared, facts: &Facts) -> Result<Repo, Failure> {
    let inner = &shared.review.github.inner;
    let known = lock(&inner.state).repos.get(&facts.project).cloned();
    let repo = match known {
        Some(Known::Github(repo)) => return Ok(repo),
        Some(Known::NotGithub) => return Err(Failure::Review(ReviewFailure::NotGithub)),
        None => match store::repo(shared, facts.project) {
            Some(repo) => repo,
            None => match fetch::repo_view(&shared.config, &facts.root).await {
                Ok(repo) => {
                    store::put_repo(shared, facts.project, &repo, facts::now());
                    repo
                }
                Err(failure @ Failure::Review(ReviewFailure::NotGithub)) => {
                    lock(&inner.state)
                        .repos
                        .insert(facts.project, Known::NotGithub);
                    return Err(failure);
                }
                Err(failure) => return Err(failure),
            },
        },
    };
    lock(&inner.state)
        .repos
        .insert(facts.project, Known::Github(repo.clone()));
    Ok(repo)
}

async fn fetch_all(shared: &Shared, facts: &Facts, required: bool) -> Result<Fetched, Failure> {
    let config = &shared.config;
    let repo = repo(shared, facts).await?;
    let Some(mut snapshot) = fetch::pr_view(config, &facts.worktree, &repo, &facts.branch).await?
    else {
        return Ok(Fetched::default());
    };
    let number = snapshot.pr.number;
    snapshot.checks = fetch::pr_checks(config, &facts.worktree, &repo, number, false).await?;
    if required {
        let names: Vec<String> = fetch::pr_checks(config, &facts.worktree, &repo, number, true)
            .await?
            .into_iter()
            .map(|check| check.name)
            .collect();
        for check in &mut snapshot.checks {
            check.required = Some(names.contains(&check.name));
        }
    }
    let shown = shared
        .review
        .feeds
        .followed(&Topic::Checks(facts.workspace));
    let commented = shared.review.github.inner.with(facts.workspace, |watched| {
        let stored = &watched.stored;
        stored.threads_at.is_none()
            || stored
                .snapshot
                .as_ref()
                .map(|old| (old.pr.number, old.comments))
                != Some((number, snapshot.comments))
    });
    let threads = if shown || commented {
        Some(fetch::threads(config, &repo, number).await)
    } else {
        None
    };
    let deployment = if shown {
        fetch::deployment(config, &repo, snapshot.head)
            .await
            .unwrap_or_else(|failure| {
                tracing::debug!(%failure, "couldn't read the deployment preview");
                None
            })
    } else {
        None
    };
    Ok(Fetched {
        snapshot: Some(snapshot),
        threads,
        deployment_read: shown,
        deployment,
    })
}

/// Keeps what `fetched` says, and acts on it. The pull request.
async fn apply(shared: &Arc<Shared>, facts: &Facts, fetched: Fetched) -> Option<PrSnapshot> {
    let workspace = facts.workspace;
    let now = facts::now();
    let Fetched {
        mut snapshot,
        threads,
        deployment_read,
        deployment,
    } = fetched;
    let (stored, threads_changed) = shared.review.github.inner.with(workspace, |watched| {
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
            watched.extras.retain(|_, extra| *extra == Extra::Command);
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

/// Records a pull request found or changed, and closes out a merge the log
/// recorded open.
fn record(shared: &Arc<Shared>, workspace: WorkspaceId, snapshot: &PrSnapshot) {
    let (linked, mut recorded) = shared.review.records.read(workspace, |state| {
        state.pr.as_ref().map_or((None, None), |record| {
            (Some(record.pr.number), record.state.clone())
        })
    });
    let number = snapshot.pr.number;
    let write = |event| {
        if let Err(failure) = records::record(shared, workspace, event, |_| Ok(())) {
            tracing::warn!(%workspace, %failure, "couldn't record the pull request");
        }
    };
    if linked != Some(number) {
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
/// its own when GitHub's threads changed.
pub(in crate::review) async fn put(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    threads_changed: bool,
) {
    let (pill, number) = shared.review.github.inner.with(workspace, |watched| {
        (
            pr::pill(
                watched.stored.snapshot.as_ref(),
                watched.checking(facts::now()),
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
        _ => RefreshProblem::GhFailed,
    };
    RefreshFailure {
        problem,
        since: now,
    }
}

/// Keeps the last good snapshot and says since when refreshing fails; a
/// repository off GitHub fails nothing.
async fn failed(shared: &Arc<Shared>, facts: &Facts, failure: &Failure) {
    let workspace = facts.workspace;
    if matches!(failure, Failure::Review(ReviewFailure::NotGithub)) {
        view::put_checks(shared, workspace).await;
        return;
    }
    let now = facts::now();
    let stored = shared.review.github.inner.with(workspace, |watched| {
        let since = watched.stored.failure.map_or(now, |failure| failure.since);
        watched.stored.failure = Some(RefreshFailure {
            since,
            ..refresh_failure(failure, now)
        });
        watched.failures = watched.failures.saturating_add(1);
        watched.retry_after = match failure {
            Failure::Review(ReviewFailure::GhRateLimited {
                retry_after_s: Some(seconds),
            }) => Some(std::time::Duration::from_secs(u64::from(*seconds))),
            _ => None,
        };
        watched.stored.clone()
    });
    store::save(shared, workspace, &stored);
    put(shared, workspace, false).await;
}

/// Puts `facts`' Workspace back in the queue for when its tier, backoff or
/// extras say.
pub(super) fn schedule_next(shared: &Shared, facts: &Facts, upstream: bool) {
    let inner = &shared.review.github.inner;
    let github = !matches!(
        lock(&inner.state).repos.get(&facts.project),
        Some(Known::NotGithub)
    );
    let now = Instant::now();
    let next = {
        let mut state = lock(&inner.state);
        let state = &mut *state;
        let watched = state.watched.entry(facts.workspace).or_default();
        watched.extras.retain(|at, _| *at > now);
        let tier = watched.tier_facts((github, upstream, facts.archived), facts::now());
        watched.next(&tier, &state.queue, now)
    };
    if let Some(next) = next {
        inner.schedule(facts.workspace, next);
    }
}
