//! Builder C: the Board's Backlog (plan §1.1, §2.6). Its Tracker issues
//! are each live Project's repository's unassigned open GitHub issues
//! (`gh issue list`, through phase 10's gh semaphore; issues turned off is
//! no issues and no failure; `origin`'s repository, or with
//! `show_upstream_issues` the `upstream` or default one) and every
//! connected Tracker account's cached unstarted issues, each
//! with its takers from the Projects' Issue links, less this
//! Machine's dismissals and the issues a live Workspace was created from.
//!
//! `SubscribeTrackers` sends every issue once, then deltas through a
//! coalescer of its own (`feed`, a frame's worth at a time, ADR 0108); a
//! source older than five minutes refreshes as it opens. A refresh runs
//! every source at once and answers when each has finished; a failed
//! source keeps its cached rows and says how it failed. Nothing polls.
//! A Workspace created from a Linear issue (`SourceRequest::LinearIssue`
//! in `workspaces::create`) takes [`linear_source`]; `IssueSeed` writes
//! the issue as an Attachment through phase 8's store.
//!
//! The frozen surface the other parts use: [`changed`], when the Linear
//! cache or a record changes. It only marks the Backlog stale; [`started`]'s
//! task recomputes it off the caller's path, once for a burst (ADR 0265), and
//! Setup's Kaneo check with it.

mod backlog;
mod feed;
mod github;
mod gitlab;
pub(crate) mod ready;
pub(super) mod relay;
mod seed;
pub(crate) mod source;
mod store;
mod taken;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::TrackerKey;
use ensemblr_protocol::{
    Failure, GhCommand, GlabCommand, IntegrationsRequest, IntegrationsResponse, RequestId,
    Response, ReviewFailure, SourceFreshness, SourceProblem, TrackerSource,
};
use tokio::sync::{Mutex as AsyncMutex, Notify};
use tokio::task::JoinSet;

pub(crate) use github::{failure as gh_problem, show_upstream};
pub(crate) use seed::{kaneo_source, linear_source, link};
pub(crate) use source::{ForgeSource, source};
pub(crate) use taken::{ForgeKeys, Taken, batch_keys, batch_pages, has_forge_issue, same_issue};

use crate::forge::api::ApiAnswer;
use crate::hub::FRAME;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;
use crate::state::lock;

/// How old a source may be, in ms, before a subscription asks it again.
const STALE_MS: i64 = 5 * 60 * 1000;

/// The Backlog's refreshes in flight and its subscribers.
#[derive(Debug, Default)]
pub(crate) struct Trackers {
    /// The subscribers and what each hasn't been sent yet.
    feed: feed::Feed,
    /// The Backlog as last computed, which deltas are taken against.
    current: Mutex<backlog::Snapshot>,
    /// One GitHub refresh per Project at a time; a second joins it.
    flights: Mutex<HashMap<ProjectId, Arc<Flight>>>,
    /// The GitHub sources refreshing now.
    refreshing: Mutex<HashSet<ProjectId>>,
    /// The repository each Project's GitHub source asked last; `None`
    /// when it has none.
    repos: Mutex<HashMap<ProjectId, Option<String>>>,
    /// The forge of the selected remote, keyed by Project.
    forges: Mutex<HashMap<ProjectId, Forge>>,
    /// The ambiguous team keys already said this run, per Project.
    said: Mutex<HashSet<(ProjectId, String)>>,
    /// The Backlog may no longer be `current`. A notification while it is
    /// recomputed is kept.
    stale: Arc<Notify>,
}

/// One source's refresh: a run holds `lock`; `runs` counts the finished.
#[derive(Debug, Default)]
pub(crate) struct Flight {
    lock: AsyncMutex<()>,
    runs: AtomicU64,
}

/// The answer to one of the trackers' requests.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::RefreshTrackers { force } => {
            let freshness = refresh(shared, force).await;
            Ok(Response::Integrations(IntegrationsResponse::Freshness {
                freshness,
            }))
        }
        IntegrationsRequest::DismissTrackerIssue { key } => {
            store::dismiss(shared, &key, true)?;
            changed(shared);
            Ok(Response::Done)
        }
        IntegrationsRequest::RestoreTrackerIssue { key } => {
            store::dismiss(shared, &key, false)?;
            changed(shared);
            Ok(Response::Done)
        }
        IntegrationsRequest::IssueTakers { issue, container } => {
            let projects = match issue {
                TrackerKey::Github { .. } | TrackerKey::Gitlab { .. } => {
                    super::forge_issues::takers(shared, &issue).await
                }
                _ => backlog::takers_of(shared, &issue, &container),
            };
            Ok(Response::Integrations(IntegrationsResponse::IssueTakers {
                projects,
            }))
        }
        IntegrationsRequest::IssueSeed { workspace } => seed::seed(shared, workspace).await,
        _ => Err(Failure::Unsupported),
    }
}

/// Opens a subscription for `subscriber`: every Tracker issue now, then
/// deltas; the stale sources refresh meanwhile.
pub(super) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Response {
    let (issues, freshness, _) = swap(shared, Some(subscriber));
    let now = now_ms();
    let linear_stale = freshness.iter().any(|source| {
        matches!(
            source.source,
            TrackerSource::Linear { .. } | TrackerSource::Kaneo { .. }
        ) && is_stale(source, now)
    });
    let fetched = store::fetched_at(shared);
    let github_due = github_projects(shared)
        .iter()
        .any(|(project, _)| due(shared, &fetched, *project, now));
    if linear_stale || github_due {
        let shared = Arc::clone(shared);
        shared.tasks.clone().spawn(async move {
            refresh(&shared, false).await;
        });
    }
    Response::Integrations(IntegrationsResponse::Trackers { issues, freshness })
}

/// Ends `subscription` on `connection`, if it is this feed's.
pub(super) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    shared
        .integrations
        .trackers
        .feed
        .unsubscribe(connection, subscription)
}

/// Ends `connection`'s subscriptions.
pub(super) fn disconnected(shared: &Shared, connection: ConnectionId) {
    shared.integrations.trackers.feed.disconnected(connection);
}

/// The Backlog may have changed: [`started`]'s task recomputes it and sends
/// what did. Cheap, and safe under any lock.
pub(crate) fn changed(shared: &Shared) {
    shared.integrations.trackers.stale.notify_one();
}

/// Whether the Backlog was marked stale since this last said so. A fixture's
/// daemon runs [`started`]'s task, which takes the mark: stop its tasks first.
#[cfg(test)]
pub(crate) fn marked(shared: &Shared) -> bool {
    std::pin::pin!(shared.integrations.trackers.stale.notified()).enable()
}

/// Starts the task that recomputes the Backlog of `shared` each time it is
/// marked stale ([`changed`]). It stops with the daemon.
pub(crate) fn started(shared: &Arc<Shared>) {
    let stale = Arc::clone(&shared.integrations.trackers.stale);
    let daemon = Arc::downgrade(shared);
    let task = tokio::spawn(async move {
        loop {
            stale.notified().await;
            let Some(shared) = daemon.upgrade() else {
                return;
            };
            if let Err(error) = tokio::task::spawn_blocking(move || recompute(&shared)).await {
                tracing::error!(%error, "recomputing the Backlog panicked");
            }
        }
    });
    shared.state.keep_task(task.abort_handle());
}

/// Recomputes the Backlog of `shared`, tells every subscriber what changed,
/// within a frame, and says which team keys became ambiguous. Setup's Kaneo
/// check follows, and a repository found with another `origin` has Settings
/// hear of its links too. A Batch's keys follow the cache it read. The links
/// are read once, for all of it: a read opens every repository.
fn recompute(shared: &Arc<Shared>) {
    let (_, _, projects) = swap(shared, None);
    crate::workspaces::publish_batches(shared);
    backlog::say_ambiguous(shared, &projects);
    super::links::tell_moved(shared);
    let claims = projects.into_iter().filter_map(|taker| taker.links.kaneo);
    crate::setup::follow_kaneo(shared, claims.flatten().collect());
}

/// Recomputes the Backlog, hands the followers its delta, then follows
/// `joining`, which gets the Backlog as it is now from its answer: under
/// one lock, so no change falls between the two. Returns its issues and
/// sources, and the Projects with the links it was worked out from.
fn swap(
    shared: &Arc<Shared>,
    joining: Option<Subscriber>,
) -> (
    Vec<ensemblr_core::integrations::TrackerIssue>,
    Vec<SourceFreshness>,
    Vec<backlog::Taker>,
) {
    let trackers = &shared.integrations.trackers;
    let (issues, freshness, projects, plan) = {
        let mut current = lock(&trackers.current);
        let projects = backlog::projects(shared);
        let next = backlog::compute(shared, &projects);
        let delta = backlog::diff(&current, &next);
        *current = next;
        let plan = !delta.is_empty() && trackers.feed.put(&delta);
        if let Some(joining) = joining {
            trackers.feed.follow(joining);
        }
        (current.issues(), current.freshness.clone(), projects, plan)
    };
    if plan {
        plan_flush(shared);
    }
    (issues, freshness, projects)
}

/// Flushes the feed a frame from now.
fn plan_flush(shared: &Arc<Shared>) {
    let shared = Arc::clone(shared);
    shared.tasks.clone().spawn(async move {
        tokio::time::sleep(FRAME).await;
        if shared.integrations.trackers.feed.flush() {
            plan_flush(&shared);
        }
    });
}

/// The failure `gh`'s error output `said` means when the user can repair it, a
/// sign-in or a rate limit.
pub(crate) fn gh_repair(said: &str) -> Option<Failure> {
    github::failure(said)
        .filter(|problem| *problem != SourceProblem::GhFailed)
        .map(refusal)
}

/// The failure `host`'s GitLab `answer` means when the user can repair it, a
/// sign-in or a rate limit.
pub(crate) fn glab_repair(answer: &ApiAnswer, host: &str) -> Option<Failure> {
    gitlab::problem(answer, host)
        .filter(|problem| *problem != SourceProblem::GlabFailed)
        .map(refusal)
}

/// `problem` as the failure a create answers with.
fn refusal(problem: SourceProblem) -> Failure {
    match problem {
        SourceProblem::GhMissing => Failure::GhUnavailable,
        SourceProblem::GhNotAuthenticated => Failure::Review(ReviewFailure::GhNotAuthenticated),
        SourceProblem::GhRateLimited => Failure::Review(ReviewFailure::GhRateLimited {
            retry_after_s: None,
        }),
        SourceProblem::GhFailed => Failure::GhFailed {
            command: GhCommand::IssueList,
            status: None,
        },
        SourceProblem::GlabMissing => Failure::GlabUnavailable,
        SourceProblem::GlabNotAuthenticated { host } => {
            Failure::Review(ReviewFailure::GlabNotAuthenticated { host })
        }
        SourceProblem::GlabRateLimited => Failure::Review(ReviewFailure::GlabRateLimited {
            retry_after_s: None,
        }),
        SourceProblem::GlabFailed => Failure::GlabFailed {
            command: GlabCommand::IssueList,
            status: None,
        },
        SourceProblem::Kaneo { .. } | SourceProblem::Linear { .. } => Failure::Internal,
    }
}

/// Refreshes the sources: every one with `force`, else the stale ones,
/// GitHub's and Linear's at once. Once each has finished: where every one
/// stands.
pub(crate) async fn refresh(shared: &Arc<Shared>, force: bool) -> Vec<SourceFreshness> {
    let now = now_ms();
    let fetched = store::fetched_at(shared);
    let mut runs = JoinSet::new();
    for (project, root) in github_projects(shared) {
        if force || due(shared, &fetched, project, now) {
            runs.spawn(github::refresh(Arc::clone(shared), project, root));
        }
    }
    let github = async { while runs.join_next().await.is_some() {} };
    let ((), _linear, _kaneo) = tokio::join!(
        github,
        super::tracker::TrackerRegistry::implementations()[0].refresh(
            shared,
            ensemblr_protocol::IssueScope::Unstarted,
            force
        ),
        super::tracker::TrackerRegistry::implementations()[1].refresh(
            shared,
            ensemblr_protocol::IssueScope::Window,
            force
        )
    );
    recompute(shared);
    lock(&shared.integrations.trackers.current)
        .freshness
        .clone()
}

/// Whether `project`'s GitHub source is due a refresh that isn't forced:
/// never asked, or asked more than five minutes ago. One found to have no
/// GitHub repository this run waits for a forced refresh.
fn due(
    shared: &Shared,
    fetched: &HashMap<ProjectId, Option<i64>>,
    project: ProjectId,
    now: i64,
) -> bool {
    if lock(&shared.integrations.trackers.repos).get(&project) == Some(&None) {
        return false;
    }
    fetched
        .get(&project)
        .copied()
        .flatten()
        .is_none_or(|at| now - at > STALE_MS)
}

/// Every Project and its checkout.
fn github_projects(shared: &Shared) -> Vec<(ProjectId, std::path::PathBuf)> {
    shared
        .state
        .records()
        .projects
        .values()
        .map(|entry| (entry.project.id, entry.place.path.clone()))
        .collect()
}

/// Whether `source` should be asked again as a subscription opens.
fn is_stale(source: &SourceFreshness, now: i64) -> bool {
    !source.refreshing
        && source
            .fetched_at
            .is_none_or(|fetched| now - fetched > STALE_MS)
}

/// Now, in ms since the epoch.
pub(crate) fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

impl Trackers {
    /// `project`'s flight, made the first time.
    fn flight(&self, project: ProjectId) -> Arc<Flight> {
        Arc::clone(lock(&self.flights).entry(project).or_default())
    }
}

/// Runs `work` as `flight`'s run, unless a run finished while this waited
/// for the one before: that one is joined instead.
pub(crate) async fn single_flight<F: Future<Output = ()>>(flight: &Flight, work: F) {
    let seen = flight.runs.load(Ordering::Acquire);
    let _held = flight.lock.lock().await;
    if flight.runs.load(Ordering::Acquire) != seen {
        return;
    }
    work.await;
    flight.runs.fetch_add(1, Ordering::Release);
}

/// Runs `work` under `flight` once nothing else does, and counts it as a run,
/// so a [`single_flight`] caller that waited through it joins it.
pub(crate) async fn run_after<F: Future<Output = ()>>(flight: &Flight, work: F) {
    let _held = flight.lock.lock().await;
    work.await;
    flight.runs.fetch_add(1, Ordering::Release);
}

/// Asks `projects`' forge sources anew after an edit to one of their issues,
/// and tells the Backlog. An issue numbered `closed` leaves it.
pub(crate) async fn refresh_after_edit(
    shared: &Arc<Shared>,
    projects: Vec<ProjectId>,
    closed: Option<u64>,
) {
    let mut runs = JoinSet::new();
    for (project, root) in github_projects(shared) {
        if projects.contains(&project) {
            let shared = Arc::clone(shared);
            runs.spawn(github::refresh_after_edit(shared, project, root, closed));
        }
    }
    while runs.join_next().await.is_some() {}
    changed(shared);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use ensemblr_core::ProjectId;
    use ensemblr_protocol::{SourceFreshness, TrackerSource};

    use super::{Flight, STALE_MS, is_stale, single_flight};
    use crate::control::ops::workspace::tests::open_harnessless;

    #[tokio::test]
    async fn forgetting_a_project_drops_the_source_a_gitlab_remote_left() {
        let temp = tempfile::tempdir().unwrap();
        let shared = open_harnessless(temp.path());
        let project = ProjectId::from_uuid(uuid::Uuid::from_u128(1));
        shared
            .state
            .store()
            .local(|sql| {
                sql.execute(
                    "INSERT INTO tracker_sources (source, fetched_at) VALUES (?1, 1)",
                    [format!("gitlab:{project}")],
                )?;
                Ok(())
            })
            .unwrap();

        super::store::forget(&shared, project);

        let left = shared.state.store().read(super::store::sources).unwrap();
        assert!(left.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_refresh_asked_during_a_run_joins_it() {
        let flight = Arc::new(Flight::default());
        let ran = Arc::new(AtomicU32::new(0));
        let run = |flight: Arc<Flight>, ran: Arc<AtomicU32>| async move {
            single_flight(&flight, async {
                tokio::time::sleep(Duration::from_millis(50)).await;
                ran.fetch_add(1, Ordering::SeqCst);
            })
            .await;
        };
        let first = tokio::spawn(run(Arc::clone(&flight), Arc::clone(&ran)));
        tokio::time::sleep(Duration::from_millis(10)).await;
        let second = tokio::spawn(run(Arc::clone(&flight), Arc::clone(&ran)));
        first.await.unwrap();
        second.await.unwrap();
        assert_eq!(ran.load(Ordering::SeqCst), 1);

        run(Arc::clone(&flight), Arc::clone(&ran)).await;
        assert_eq!(ran.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_source_is_stale_after_five_minutes_unless_it_refreshes() {
        let source = |fetched_at, refreshing| SourceFreshness {
            source: TrackerSource::Github {
                project: ProjectId::from_uuid(uuid::Uuid::from_u128(1)),
                repo: None,
            },
            fetched_at,
            refreshing,
            failure: None,
            failure_since: None,
        };
        let now = 10 * STALE_MS;
        assert!(is_stale(&source(None, false), now));
        assert!(!is_stale(&source(None, true), now));
        assert!(!is_stale(&source(Some(now - STALE_MS), false), now));
        assert!(is_stale(&source(Some(now - STALE_MS - 1), false), now));
    }
}
