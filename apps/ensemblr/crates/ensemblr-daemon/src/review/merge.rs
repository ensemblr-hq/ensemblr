//! Builder B: merging in two steps and the close-out. The preview refreshes
//! and says what blocks the merge and what follows it; the merge recomputes
//! the blockers, runs `gh pr merge --match-head-commit`, and reads the pull
//! request again (a merge queue only enqueues). The close-out runs once
//! per Workspace and pull request however the merge happened: one shared
//! future per `(workspace, number)` here, and `ClosedOut` in the log across
//! restarts and Machines. Its steps: the card to Done, the linked issue
//! through a [`LinkedIssueCloser`], the issues the description's closing
//! lines name (ADR 0300), the local Base branch fast-forwarded
//! (`ensemblr_core::review::base_sync`), archive on merge (never for an
//! agent's merge). A step that fails is recorded and the rest go on. Plan
//! §1.9, §2.8.

mod base_sync;
pub(crate) mod close_out;
mod gitlab;
mod preview;

pub(crate) use preview::preview;
#[cfg(test)]
mod closing_tests;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::integrations::closing::{PlanReads, Scope};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::closing::{ClosingIssues, ClosingReason};
use ensemblr_core::review::events::CloseOut;
use ensemblr_core::review::merge::{
    self as rules, Blocker, IssueCloseOut, LinkedIssue, LocalBaseSync, MergeMethod, MergeOrigin,
    MergeOutcome, UnconnectedTracker, linked_issue,
};
use ensemblr_core::review::pr::{Mergeable, PrSnapshot, PrState};
use ensemblr_core::{Tracker, WorkspaceId};
use ensemblr_protocol::{Failure, MergeRefusal, ReviewFailure, ReviewGh};
use tokio::sync::watch;

use crate::config::Config;
use crate::review::forge::{self, facts};
use crate::review::run;
use crate::shared::Shared;
use crate::state::lock;

/// How long a merge waits before reading the pull request a second time
/// when the first read still shows it open.
const SETTLE: Duration = Duration::from_secs(1);

/// Each close-out started, by Workspace and pull request: its outcome
/// once it has one. Only the close-out's task holds the sender, so one that
/// panics ends the wait of its callers.
type Closings = HashMap<(WorkspaceId, u64), watch::Receiver<Option<CloseOut>>>;

/// A GitHub port and a Linear one.
#[cfg(test)]
type Ports = (Arc<dyn LinkedIssueCloser>, Arc<dyn LinkedIssueCloser>);

/// What completing an issue becomes: what happened to it, or the tracker no
/// account on this Machine reaches it through, which leaves it open.
pub(crate) type Closing<'a> =
    Pin<Box<dyn Future<Output = Result<IssueCloseOut, UnconnectedTracker>> + Send + 'a>>;

/// What completing an issue a closing line names comes to: what became of it,
/// or why it stays open.
pub(crate) type Further<'a> =
    Pin<Box<dyn Future<Output = Result<IssueCloseOut, ClosingReason>> + Send + 'a>>;

/// The port the close-out completes a linked issue through: GitHub's here,
/// Linear's from phase 14, a counting double in tests.
pub(crate) trait LinkedIssueCloser: Send + Sync + fmt::Debug {
    /// Completes `issue`: `Closed`, `AlreadyDone` for one done or canceled
    /// already (left alone), `Deferred`, or `Failed`. A tracker with no
    /// account to reach it is the error.
    fn complete<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a>;

    /// Completes `issue`, which a closing line names and a plan found open,
    /// in `shared`, with what that plan `reads`. A `retry` comes after a
    /// wait, so it reads the issue again first. By default as
    /// [`Self::complete`] does.
    ///
    /// # Errors
    ///
    /// Why it stays open.
    fn complete_further<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        issue: &'a LinkedIssue,
        _reads: &'a PlanReads,
        _retry: bool,
    ) -> Further<'a> {
        Box::pin(async move {
            match self.complete(shared, issue).await {
                Ok(IssueCloseOut::Failed) => Err(ClosingReason::Rejected),
                Ok(outcome) => Ok(outcome),
                Err(_) => Err(ClosingReason::NotConnected),
            }
        })
    }
}

/// `gh issue close <url> --reason completed`, unless `gh issue view` says
/// it is closed already.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct GithubIssueCloser;

impl LinkedIssueCloser for GithubIssueCloser {
    /// Completes `issue` through `shared` and returns the close-out outcome.
    fn complete<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a> {
        Box::pin(async move { Ok(close_github_issue(&shared.config, issue).await) })
    }
}

/// `owner/name` and the number of a GitHub issue's page.
fn issue_of(issue: &LinkedIssue) -> Option<(String, u64)> {
    let path = issue.url.split_once("github.com/")?.1;
    let mut parts = path.split('/');
    let (owner, name, kind, number) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let number = match issue.tracker {
        Tracker::Github { number, .. } => number,
        Tracker::Other => number.parse().ok()?,
        Tracker::Kaneo(_) | Tracker::Linear(_) | Tracker::Gitlab { .. } => return None,
    };
    (kind == "issues").then(|| (format!("{owner}/{name}"), number))
}

/// Closes the linked `issue` through `config`; returns the recorded issue outcome.
async fn close_github_issue(config: &Config, issue: &LinkedIssue) -> IssueCloseOut {
    let Some((slug, number)) = issue_of(issue) else {
        tracing::warn!(url = %issue.url, "the linked issue isn't a GitHub issue's page");
        return IssueCloseOut::Failed;
    };
    let number = number.to_string();
    let view = ["issue", "view", &number, "--repo", &slug, "--json", "state"];
    if let Ok(ran) = run::gh(config, None, view, ReviewGh::IssueClose).await
        && ran.succeeded()
        && serde_json::from_slice::<serde_json::Value>(&ran.stdout)
            .is_ok_and(|issue| issue.get("state").is_some_and(|state| state == "CLOSED"))
    {
        return IssueCloseOut::AlreadyDone;
    }
    let close = [
        "issue",
        "close",
        &number,
        "--repo",
        &slug,
        "--reason",
        "completed",
    ];
    match run::gh(config, None, close, ReviewGh::IssueClose).await {
        Ok(ran) if ran.succeeded() => IssueCloseOut::Closed,
        Ok(ran) if ran.stderr.contains("already closed") => IssueCloseOut::AlreadyDone,
        Ok(ran) => {
            tracing::warn!(status = ?ran.status, stderr = %ran.stderr.trim(), "couldn't close the linked issue");
            IssueCloseOut::Failed
        }
        Err(failure) => {
            tracing::warn!(%failure, "couldn't close the linked issue");
            IssueCloseOut::Failed
        }
    }
}

/// Merges and close-outs in flight, and the ports.
#[derive(Debug)]
pub(crate) struct Merges {
    /// Completes a GitHub issue.
    pub(crate) github: Arc<dyn LinkedIssueCloser>,
    /// Completes any other tracker's issue (Linear's, phase 14).
    pub(crate) linear: Arc<dyn LinkedIssueCloser>,
    /// Completes a GitLab issue.
    gitlab: Arc<dyn LinkedIssueCloser>,
    /// Each close-out started, by Workspace and pull request: its outcome
    /// once it has one.
    closing: Mutex<Closings>,
    /// Who is merging each Workspace's pull request right now, so a
    /// refresh that sees the merge first closes it out as them.
    merging: Mutex<HashMap<WorkspaceId, MergeOrigin>>,
    /// Ports a unit test puts in place of the two above.
    #[cfg(test)]
    doubles: Mutex<Option<Ports>>,
}

impl Merges {
    /// Returns the production linked-issue ports with empty close-out and merge state.
    pub(crate) fn new() -> Self {
        Self {
            github: Arc::new(GithubIssueCloser),
            gitlab: Arc::new(gitlab::GitlabIssueCloser),
            linear: Arc::new(crate::integrations::tracker::AccountCloser),
            closing: Mutex::default(),
            merging: Mutex::default(),
            #[cfg(test)]
            doubles: Mutex::default(),
        }
    }

    /// Returns the close-out port selected by `issue`'s tracker from this registry.
    pub(crate) fn closer(&self, issue: &LinkedIssue) -> Arc<dyn LinkedIssueCloser> {
        use crate::integrations::tracker::TrackerRegistry;
        let (github, linear) = (Arc::clone(&self.github), Arc::clone(&self.linear));
        #[cfg(test)]
        let (github, linear) = lock(&self.doubles).clone().unwrap_or((github, linear));
        TrackerRegistry::closer(&issue.tracker, github, Arc::clone(&self.gitlab), linear)
    }

    /// Puts `github` and `linear` in place of the production ports.
    #[cfg(test)]
    pub(crate) fn set_closers(
        &self,
        github: Arc<dyn LinkedIssueCloser>,
        linear: Arc<dyn LinkedIssueCloser>,
    ) {
        *lock(&self.doubles) = Some((github, linear));
    }
}

/// Uses `method` to merge `workspace`'s pull request in `shared`, as `origin`,
/// if its head is still `expected_head`. Pending or failed checks block the
/// merge unless `override_checks` is set. Returns the merge outcome after
/// any close-out completes.
///
/// # Errors
///
/// Returns repository, refresh, merge, or eligibility failures.
pub(crate) async fn merge(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    method: MergeMethod,
    override_checks: bool,
    expected_head: CommitId,
    origin: MergeOrigin,
) -> Result<MergeOutcome, Failure> {
    let facts = facts::live(shared, workspace)?;
    let repo = forge::repo(shared, &facts).await?;
    let snapshot = forge::refresh(shared, workspace, true)
        .await?
        .filter(|snapshot| snapshot.pr.belongs_to(&repo.forge))
        .ok_or(Failure::Review(ReviewFailure::NoPullRequest))?;
    let number = snapshot.pr.number;
    if matches!(snapshot.state, PrState::Merged { .. }) {
        return Ok(merged(shared, workspace, number, snapshot.body, origin).await);
    }
    if origin == MergeOrigin::Agent
        && facts.carried(Some(snapshot.head)).await.is_some()
        && (method != MergeMethod::Merge || !repo.methods.contains(&MergeMethod::Merge))
    {
        return Err(Failure::Review(ReviewFailure::MergeRefused {
            reason: MergeRefusal::Policy,
        }));
    }
    let gitlab = repo.forge.forge == ensemblr_core::forge::Forge::Gitlab;
    if gitlab && method == MergeMethod::Rebase {
        return Err(Failure::Review(ReviewFailure::MergeRefused {
            reason: MergeRefusal::Policy,
        }));
    }
    let admin = refuse(&snapshot, override_checks && !gitlab, expected_head)?;
    lock(&shared.review.merge.merging).insert(workspace, origin);
    let outcome = run_merge(shared, (&facts, &repo), &snapshot, method, admin, origin).await;
    lock(&shared.review.merge.merging).remove(&workspace);
    outcome
}

/// Why `snapshot` mustn't be merged now, if it mustn't; else whether the
/// merge needs `--admin` to pass the checks.
fn refuse(
    snapshot: &PrSnapshot,
    override_checks: bool,
    expected_head: CommitId,
) -> Result<bool, Failure> {
    let refused = |failure| Err(Failure::Review(failure));
    if snapshot.state == PrState::Closed {
        return refused(ReviewFailure::PullRequestNotOpen {
            state: snapshot.state.clone(),
        });
    }
    if snapshot.state == PrState::Draft {
        return refused(ReviewFailure::PullRequestIsDraft);
    }
    if snapshot.head != expected_head {
        return refused(ReviewFailure::HeadMoved {
            expected: expected_head,
            actual: snapshot.head,
        });
    }
    let conflicting = snapshot.mergeable == Mergeable::Conflicting;
    let mut failing = Vec::new();
    let mut pending = 0;
    for blocker in rules::blockers(&snapshot.state, &snapshot.checks, conflicting) {
        match blocker {
            Blocker::ChecksFailing { names } => failing = names,
            Blocker::ChecksPending { count } => pending = count,
            Blocker::Conflicts => return refused(ReviewFailure::MergeConflicts),
            Blocker::Draft | Blocker::NotOpen => {}
        }
    }
    let checks_block = !failing.is_empty() || pending > 0;
    if checks_block && !override_checks {
        return refused(ReviewFailure::ChecksBlockMerge { failing, pending });
    }
    Ok(checks_block)
}

/// Merges `snapshot` in `(facts, repo)` through `shared` with `method` and
/// GitHub-only `admin`, attributing close-out to `origin`.
/// Returns the merged close-out outcome or Queued when the forge keeps it open.
///
/// # Errors
///
/// Returns the forge's refusal, a stale head, or a failed follow-up read.
async fn run_merge(
    shared: &Arc<Shared>,
    (facts, repo): (&facts::Facts, &forge::store::Repo),
    snapshot: &PrSnapshot,
    method: MergeMethod,
    admin: bool,
    origin: MergeOrigin,
) -> Result<MergeOutcome, Failure> {
    let workspace = facts.workspace;
    let number = snapshot.pr.number;
    let pr = (number, snapshot.head);
    let ran = forge::pr_merge(&shared.config, &facts.worktree, repo, pr, method, admin).await?;
    if !ran.succeeded() {
        return Err(if repo.forge.forge == ensemblr_core::forge::Forge::Gitlab {
            gitlab::refusal(shared, workspace, snapshot, ran.status).await
        } else {
            refusal(shared, workspace, snapshot, &ran).await
        });
    }
    if gitlab_said_merged(repo, &ran.stdout) {
        let read = read_back(shared, (facts, repo), snapshot)
            .await
            .inspect_err(|failure| {
                tracing::debug!(%failure, "the read after the GitLab merge failed");
            })
            .ok()
            .flatten();
        let description = read.map_or_else(|| snapshot.body.clone(), |read| read.body);
        return Ok(merged(shared, workspace, number, description, origin).await);
    }
    settled(shared, (facts, repo), snapshot, origin).await
}

/// Returns `snapshot`'s own request as the forge shows it now: the one of the
/// Workspace's branch, or the one of that number when the branch shows a newer
/// request or none. `None` when the forge knows neither.
///
/// # Errors
///
/// A failed read.
async fn read_back(
    shared: &Arc<Shared>,
    (facts, repo): (&facts::Facts, &forge::store::Repo),
    snapshot: &PrSnapshot,
) -> Result<Option<PrSnapshot>, Failure> {
    let of_branch = forge::refresh(shared, facts.workspace, false).await?;
    match of_branch.filter(|now| now.pr.url.eq_ignore_ascii_case(&snapshot.pr.url)) {
        Some(now) => Ok(Some(now)),
        None => forge::by_number(shared, (facts, repo), snapshot.pr.number).await,
    }
}

/// Returns whether `repo` is a GitLab project whose merge answered `said`
/// with the merge request already merged.
fn gitlab_said_merged(repo: &forge::store::Repo, said: &[u8]) -> bool {
    repo.forge.forge == ensemblr_core::forge::Forge::Gitlab
        && serde_json::from_slice::<serde_json::Value>(said)
            .is_ok_and(|mr| mr.get("state").is_some_and(|state| state == "merged"))
}

/// Reads `snapshot`'s request in `repo` again after its merge command, until
/// the forge shows it merged, and closes it out as `origin`. Returns the merged
/// close-out, or Queued when it is still open.
///
/// # Errors
///
/// A failed read, or a pull request closed without a merge.
async fn settled(
    shared: &Arc<Shared>,
    (facts, repo): (&facts::Facts, &forge::store::Repo),
    snapshot: &PrSnapshot,
    origin: MergeOrigin,
) -> Result<MergeOutcome, Failure> {
    let (workspace, number) = (facts.workspace, snapshot.pr.number);
    for attempt in 0..2 {
        if attempt > 0 {
            tokio::time::sleep(SETTLE).await;
        }
        match read_back(shared, (facts, repo), snapshot).await? {
            Some(now) if matches!(now.state, PrState::Merged { .. }) => {
                return Ok(merged(shared, workspace, number, now.body, origin).await);
            }
            Some(now) if now.state == PrState::Closed => {
                return Err(Failure::Review(ReviewFailure::PullRequestNotOpen {
                    state: PrState::Closed,
                }));
            }
            _ => {}
        }
    }
    Ok(MergeOutcome::Queued { number })
}

/// What a `gh pr merge` that failed as `ran` means.
async fn refusal(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    snapshot: &PrSnapshot,
    ran: &run::Ran,
) -> Failure {
    let said = ran.stderr.to_lowercase();
    if said.contains("head branch was modified") || said.contains("head commit") {
        let actual = forge::refresh(shared, workspace, false)
            .await
            .ok()
            .flatten()
            .map_or(snapshot.head, |now| now.head);
        return Failure::Review(ReviewFailure::HeadMoved {
            expected: snapshot.head,
            actual,
        });
    }
    if said.contains("merge conflict") || said.contains("not mergeable") {
        return Failure::Review(ReviewFailure::MergeConflicts);
    }
    let reason = if said.contains("merge queue") {
        MergeRefusal::Queue
    } else if said.contains("permission")
        || said.contains("admin")
        || said.contains("not authorized")
    {
        MergeRefusal::Permissions
    } else if said.contains("protected branch")
        || said.contains("required status")
        || said.contains("review")
        || said.contains("ruleset")
    {
        MergeRefusal::Policy
    } else {
        match forge::gh_failure(ran, ReviewGh::PrMerge) {
            failure @ Failure::Review(
                ReviewFailure::GhNotAuthenticated | ReviewFailure::GhRateLimited { .. },
            ) => return failure,
            _ => MergeRefusal::Other,
        }
    };
    tracing::warn!(?reason, stderr = %ran.stderr.trim(), "GitHub refused the merge");
    Failure::Review(ReviewFailure::MergeRefused { reason })
}

/// Returns the scope a merge of the Workspace of `facts` closes issues
/// within.
fn closing_scope(facts: &facts::Facts) -> Scope {
    Scope {
        project: facts.project,
        root: facts.root.clone(),
        linked: linked_issue(&facts.source),
        reads: Arc::default(),
    }
}

/// The close-out of a merge that couldn't be closed out.
fn unfinished() -> CloseOut {
    CloseOut {
        issue: IssueCloseOut::Failed,
        unconnected: None,
        further: ClosingIssues::default(),
        base: LocalBaseSync::Unavailable,
        archived: false,
    }
}

/// Returns the outcome of merged pull request `number` of `workspace`: its
/// close-out, run or recorded, with `description` and `origin` as
/// [`close_out`] takes them.
async fn merged(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    number: u64,
    description: String,
    origin: MergeOrigin,
) -> MergeOutcome {
    let closed = close_out(shared, workspace, number, description, origin).await;
    let closed = closed.unwrap_or_else(unfinished);
    MergeOutcome::Merged {
        number,
        issue: closed.issue,
        unconnected: closed.unconnected,
        further: closed.further,
        base: closed.base,
        archived: closed.archived,
    }
}

/// Closes out pull request `number` of `workspace`, merged by `origin`:
/// once, whoever asks; a second caller awaits the first's. `description` is
/// the pull request's, from the forge read that saw the merge; the first
/// caller's counts. Returns what it did, as recorded.
///
/// A refresh that sees the merge first closes it out as whoever is merging,
/// so that an agent's merge never archives.
pub(crate) async fn close_out(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    number: u64,
    description: String,
    origin: MergeOrigin,
) -> Option<CloseOut> {
    let recorded = shared
        .review
        .records
        .read(workspace, |state| state.closed_out.get(&number).cloned());
    if recorded.is_some() {
        return recorded;
    }
    let merges = &shared.review.merge;
    let mut outcome = {
        let mut closing = lock(&merges.closing);
        if let Some(started) = closing.get(&(workspace, number)) {
            started.clone()
        } else {
            let (sender, receiver) = watch::channel(None);
            closing.insert((workspace, number), receiver.clone());
            let origin = match origin {
                MergeOrigin::Observed => lock(&merges.merging)
                    .get(&workspace)
                    .copied()
                    .unwrap_or(origin),
                origin => origin,
            };
            let shared = Arc::clone(shared);
            shared.tasks.clone().spawn(async move {
                let done = close_out::run(&shared, workspace, number, origin, description).await;
                sender.send_replace(Some(done));
            });
            receiver
        }
    };
    let done = outcome.wait_for(Option::is_some).await.ok()?;
    done.clone()
}
