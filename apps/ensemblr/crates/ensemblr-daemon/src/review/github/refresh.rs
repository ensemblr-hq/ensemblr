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

/// Resolves the repository for `facts` in the daemon's `shared` state.
///
/// A github.com remote overrides stale stored metadata. In memory, the
/// requested slug identifies the lookup even when GitHub redirects it.
///
/// # Errors
///
/// Returns the GitHub CLI failure or a cached `NotGithub` for the checkout fallback.
pub(in crate::review) async fn repo(shared: &Shared, facts: &Facts) -> Result<Repo, Failure> {
    let slug =
        crate::projects::remote_github_repository(&shared.config, &facts.root, &facts.remote).await;
    repo_for_slug(shared, facts, slug.as_deref()).await
}

/// Resolves the repository for `facts` in `shared` from the already-read
/// remote `slug` or the checkout default.
///
/// # Errors
///
/// Returns the GitHub CLI failure or a cached `NotGithub` for the checkout fallback.
pub(super) async fn repo_for_slug(
    shared: &Shared,
    facts: &Facts,
    slug: Option<&str>,
) -> Result<Repo, Failure> {
    let matches_stored =
        |repo: &Repo| slug.is_none_or(|slug| repo.slug().eq_ignore_ascii_case(slug));
    let same_request = |asked: Option<&str>| match (asked, slug) {
        (Some(asked), Some(slug)) => asked.eq_ignore_ascii_case(slug),
        (None, None) => true,
        _ => false,
    };
    let inner = &shared.review.github.inner;
    let known = lock(&inner.state).repos.get(&facts.project).cloned();
    match known {
        Some(Known::Github { repo, asked }) if same_request(asked.as_deref()) => return Ok(repo),
        Some(Known::NotGithub) if slug.is_none() => {
            return Err(Failure::Review(ReviewFailure::NotGithub));
        }
        _ => {}
    }
    let repo = match store::repo(shared, facts.project).filter(matches_stored) {
        Some(repo) => repo,
        None => match fetch::repo_view(&shared.config, &facts.root, slug).await {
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
    };
    lock(&inner.state).repos.insert(
        facts.project,
        Known::Github {
            repo: repo.clone(),
            asked: slug.map(str::to_owned),
        },
    );
    Ok(repo)
}

/// Fetches the pull request for `facts` using `shared` and reads required checks
/// when `required` is set.
///
/// # Errors
///
/// Returns repository, pull request, or check lookup failures.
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
                .map(|old| (&old.pr.url, old.comments))
                != Some((&snapshot.pr.url, snapshot.comments))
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
    let (stored, threads_changed) = shared.review.github.inner.with(workspace, |watched| {
        if let Some(snapshot) = &mut snapshot {
            let seen = snapshot.mergeable;
            if watched
                .stored
                .snapshot
                .as_ref()
                .is_some_and(|old| old.pr.url != snapshot.pr.url)
            {
                watched.carried = None;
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

#[cfg(test)]
mod tests {
    use super::{facts, repo, store};
    use crate::review::github::fixture::{World, git};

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
        assert!(fork.pr.belongs_to(fork_url));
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
}
