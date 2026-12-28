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
use super::monitor::{Awaiting, Extra, Known, Scope, Watched};
use super::store::{self, Repo, Verified};
use super::{fetch, view};
use crate::forge::Remote;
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
    /// Where it was read from.
    verified: Option<Verified>,
    snapshot: Option<PrSnapshot>,
    threads: Option<Result<Vec<ForgeThread>, Failure>>,
    /// The deployment was asked about.
    deployment_read: bool,
    deployment: Option<String>,
}

/// Asks the forge about `workspace`'s pull request now, for the user, and
/// acts on what it says; with `required`, marks the checks branch protection
/// requires (the merge preview's). The pull request, if the branch has one;
/// none too when the remote, the settings or the branch changed meanwhile, which
/// throws the answer away and has the monitor ask again.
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
    facts::live(shared, workspace)?;
    let (facts, asked) = look(shared, workspace).await?;
    inner.with(workspace, |watched| {
        watched.last_started = Some(Instant::now());
    });
    let fetched = fetch_from(shared, (&facts, &asked), required, lane).await;
    let (_, scope) = look(shared, workspace).await?;
    if !scope.same_target(&asked) {
        tracing::debug!(%workspace, "the remote or the branch changed during a refresh");
        put(shared, workspace, false).await;
        inner.poke(workspace);
        return Ok(None);
    }
    inner.with(workspace, Watched::note_tip);
    let outcome = match fetched {
        Ok(fetched) => {
            inner.with(workspace, |watched| watched.negative = None);
            Ok(apply(shared, workspace, fetched).await)
        }
        Err(failure) => {
            failed(shared, workspace, &scope, &failure).await;
            Err(failure)
        }
    };
    schedule_next(shared, workspace);
    outcome
}

/// Returns pull request `number` of `repo` in the user's lane, read from the
/// checkout of `facts` and left out of the Workspace's Checks: its branch may
/// show a newer one.
///
/// # Errors
///
/// The forge CLI's failure.
pub(in crate::review) async fn by_number(
    shared: &Shared,
    (facts, repo): (&Facts, &Repo),
    number: u64,
) -> Result<Option<PrSnapshot>, Failure> {
    let read = fetch::pr_by_number(&shared.config, &facts.worktree, repo, number);
    held(shared, repo, Lane::Interactive, read).await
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

/// Reads `workspace`'s settings and git for where its pull request is looked
/// for, keeps that for the readers of [`Watched::current`], and returns it with
/// its facts. It asks no forge and waits for no refresh, but schedules one when
/// it hides the pull request.
///
/// # Errors
///
/// As [`facts::of`]; a remote that can't be read is the scope's to say.
pub(super) async fn look(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<(Facts, Scope), Failure> {
    let inner = &shared.review.forge.inner;
    load(shared, workspace);
    let place = inner.with(workspace, Watched::begin_read);
    let facts = facts::of(shared, workspace)?;
    let scope = Scope {
        project: facts.project,
        branch: facts.branch.clone(),
        remote: Remote::read(shared, &facts.root, &facts.remote, setting(&facts)).await,
        tip: view::tip(&facts, facts.tracking_ref()).await,
        archived: facts.archived,
    };
    if inner.with(workspace, |known| known.keep_scope(place, scope.clone())) {
        schedule_next(shared, workspace);
    }
    Ok((facts, scope))
}

/// `workspace`'s pull request as last seen, when it is its Owned branch's on
/// the repository its remote names now.
pub(crate) async fn current(shared: &Shared, workspace: WorkspaceId) -> Option<PrSnapshot> {
    look(shared, workspace).await.ok()?;
    let inner = &shared.review.forge.inner;
    inner.with(workspace, |watched| watched.current().cloned())
}

/// The repository `facts`' remote names, as [`crate::forge::own_repository`]
/// identifies it for a forge call: `gh` may have to say.
///
/// # Errors
///
/// The git or `gh` read that failed, or `NotGithub` when no repository can be
/// verified.
pub(in crate::review) async fn forge_of(
    shared: &Shared,
    facts: &Facts,
) -> Result<ForgeRepo, Failure> {
    let remote = Remote::read(shared, &facts.root, &facts.remote, setting(facts)).await?;
    verified(shared, facts, &remote).await
}

/// [`forge_of`], for the `remote` already read.
///
/// # Errors
///
/// What `gh` failed with, or `NotGithub`.
async fn verified(shared: &Shared, facts: &Facts, remote: &Remote) -> Result<ForgeRepo, Failure> {
    crate::forge::own_repository(shared, &facts.root, remote)
        .await?
        .ok_or(Failure::Review(ReviewFailure::NotGithub))
}

/// `facts`' `git.forge` setting.
fn setting(facts: &Facts) -> ForgeSetting {
    layers::forge(&facts.layers.layers()).0
}

/// What `facts`' repository is and allows, for a call to its forge.
///
/// # Errors
///
/// As [`forge_of`], or the forge CLI's failure.
pub(in crate::review) async fn repo(shared: &Shared, facts: &Facts) -> Result<Repo, Failure> {
    let asked = forge_of(shared, facts).await?;
    repo_for(shared, facts, &asked).await
}

/// Whether `one` and `two` name the same repository, whatever the case of
/// its path.
pub(super) fn same_repo(one: &ForgeRepo, two: &ForgeRepo) -> bool {
    one.forge == two.forge
        && one.host.eq_ignore_ascii_case(&two.host)
        && one.path.eq_ignore_ascii_case(&two.path)
}

/// What the verified repository `asked` of `facts` is and allows. In memory the
/// answer stands for the repository asked about, which the forge may redirect.
///
/// # Errors
///
/// The forge CLI's failure.
pub(super) async fn repo_for(
    shared: &Shared,
    facts: &Facts,
    asked: &ForgeRepo,
) -> Result<Repo, Failure> {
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

/// Reads `facts`' pull request from the repository `scope`'s remote names, as
/// [`fetch_all`] does, and says which that was.
///
/// # Errors
///
/// The remote's own, `NotGithub` when nothing verifies a repository for it, or
/// what [`fetch_all`] fails with.
async fn fetch_from(
    shared: &Shared,
    (facts, scope): (&Facts, &Scope),
    required: bool,
    lane: Lane,
) -> Result<Fetched, Failure> {
    let remote = scope.remote.as_ref().map_err(Clone::clone)?;
    let asked = verified(shared, facts, remote).await?;
    let repo = repo_for(shared, facts, &asked).await?;
    let fetched = Box::pin(fetch_all(shared, (facts, &repo), required, lane)).await?;
    Ok(Fetched {
        verified: Some(Verified {
            remote: remote.evidence(),
            repo: repo.forge,
        }),
        ..fetched
    })
}

/// Fetches the pull request for `facts` from `repo`, reads required checks
/// when `required` is set, and the threads and the deployment when a
/// follower of the Checks feed wants them. Every call after the pull request
/// itself runs beside the others.
///
/// # Errors
///
/// Returns pull request or check lookup failures.
async fn fetch_all(
    shared: &Shared,
    (facts, repo): (&Facts, &Repo),
    required: bool,
    lane: Lane,
) -> Result<Fetched, Failure> {
    let config = &shared.config;
    let snapshot = held(
        shared,
        repo,
        lane,
        fetch::pr_view(config, &facts.worktree, repo, &facts.branch),
    )
    .await;
    save_capabilities(shared, facts, repo);
    let Some(mut snapshot) = snapshot? else {
        return Ok(Fetched::default());
    };
    let number = snapshot.pr.number;
    let (want, commented) = refresh_wants(shared, facts, &snapshot);
    let (checks, required_names, threads, deployment) = tokio::join!(
        held(
            shared,
            repo,
            lane,
            fetch::pr_checks(config, &facts.worktree, repo, number, false, snapshot.head)
        ),
        async {
            if required {
                Some(
                    held(
                        shared,
                        repo,
                        lane,
                        fetch::pr_checks(
                            config,
                            &facts.worktree,
                            repo,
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
                Some(held(shared, repo, lane, fetch::threads(config, repo, &snapshot)).await)
            } else {
                None
            }
        },
        async {
            if want.deployment {
                Some(
                    held(
                        shared,
                        repo,
                        lane,
                        fetch::deployment(config, repo, snapshot.head),
                    )
                    .await,
                )
            } else {
                None
            }
        },
    );
    save_capabilities(shared, facts, repo);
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
        verified: None,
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

/// Applies `fetched` to `workspace` in `shared` and returns the fetched pull
/// request. Another request, or none, drops what was kept of the previous one,
/// its threads too: a request's link names its repository and its number.
async fn apply(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    fetched: Fetched,
) -> Option<PrSnapshot> {
    let now = facts::now();
    let Fetched {
        verified,
        mut snapshot,
        threads,
        deployment_read,
        deployment,
    } = fetched;
    let (stored, threads_changed) = shared.review.forge.inner.with(workspace, |watched| {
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
        watched.stored.verified = verified;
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
/// the log recorded open, with the description this read shows.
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
        let description = snapshot.body.clone();
        shared.tasks.clone().spawn(async move {
            merge::close_out(
                &shared,
                workspace,
                number,
                description,
                MergeOrigin::Observed,
            )
            .await;
        });
    }
}

/// Hands the live worker of `workspace` in `shared` its git view again, so it
/// works out the change stats with the request now stored. Does nothing when
/// that view can't be read.
fn restat(shared: &Shared, workspace: WorkspaceId) {
    if let Ok(git) = workspaces::git(shared, workspace) {
        shared.live.worktree_changed(workspace, Some(&git));
    }
}

/// Publishes what `workspace` may show, read locally: the pill and the number on
/// the hub, the Checks tab to its followers, the review to its own when
/// `threads_changed` or another pull request came into view, and the commits to
/// the change stats when they changed, since a merged branch's base comes from
/// them. The hub hears of it while the monitor's state is held, so that an
/// older publication never lands after a newer one.
pub(in crate::review) async fn put(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    threads_changed: bool,
) {
    if let Err(failure) = look(shared, workspace).await {
        tracing::debug!(%workspace, %failure, "nothing to publish a pull request for");
        return;
    }
    let (turned, moved) = shared.review.forge.inner.with(workspace, |watched| {
        let now = facts::now();
        let snapshot = watched.current();
        let awaiting = watched.awaiting_head(now).is_some();
        let pill = pr::pill(snapshot, watched.checking(now), awaiting);
        let number = snapshot.map(|snapshot| snapshot.pr.number);
        shared.live.hub.put_pr(workspace, pill, number);
        let link = snapshot.map(|snapshot| snapshot.pr.url.clone());
        let shown = link.zip(watched.commits());
        let before = std::mem::replace(&mut watched.shown, shown);
        let link = |shown: &Option<_>| shown.as_ref().map(|(link, _): &(String, _)| link.clone());
        (
            link(&before) != link(&watched.shown),
            before != watched.shown,
        )
    });
    if moved {
        restat(shared, workspace);
    }
    view::put_checks(shared, workspace).await;
    if threads_changed || turned {
        crate::review::comments::put(shared, workspace).await;
    }
}

/// The Checks tab's words for `failure`, which began at `since`.
fn refresh_failure(failure: &Failure, since: i64) -> RefreshFailure {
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
    RefreshFailure { problem, since }
}

/// Applies `failure` of a refresh of `workspace` that looked in `scope`. Keeps
/// the last good snapshot on refresh failures, retries head races, and clears
/// cached review data and stops the timer only when the forge is turned off or
/// no address of the remote names a repository.
async fn failed(shared: &Arc<Shared>, workspace: WorkspaceId, scope: &Scope, failure: &Failure) {
    let inner = &shared.review.forge.inner;
    if matches!(failure, Failure::Review(ReviewFailure::HeadMoved { .. })) {
        inner.schedule(workspace, Instant::now() + HEAD_MOVED_RETRY);
        return;
    }
    if matches!(failure, Failure::Review(ReviewFailure::NotGithub))
        && let Ok(remote) = &scope.remote
        && remote.is_nowhere()
    {
        inner.with(workspace, |watched| {
            watched.negative = Some(remote.key.clone());
            watched.stored = store::Stored::default();
            watched.deployment = None;
            watched.awaiting = None;
            watched.carried = None;
        });
        store::save(shared, workspace, &store::Stored::default());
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

/// Whether the monitor refreshes `workspace` on a timer.
pub(super) fn has_tier(shared: &Shared, workspace: WorkspaceId) -> bool {
    let inner = &shared.review.forge.inner;
    inner.with(workspace, |watched| {
        pr::tier(&watched.tier_facts(facts::now())).is_some()
    })
}

/// Puts `workspace` back in the queue for when its tier, backoff or extras say.
pub(super) fn schedule_next(shared: &Shared, workspace: WorkspaceId) {
    let inner = &shared.review.forge.inner;
    let now = Instant::now();
    let next = {
        let mut state = lock(&inner.state);
        let state = &mut *state;
        let watched = state.watched.entry(workspace).or_default();
        watched.extras.retain(|at, _| *at > now);
        let tier = watched.tier_facts(facts::now());
        watched.next(&tier, &state.queue, now)
    };
    if let Some(next) = next {
        inner.schedule(workspace, next);
    }
}

#[cfg(test)]
mod tests;
