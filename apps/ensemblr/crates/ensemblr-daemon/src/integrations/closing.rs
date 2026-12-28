//! The further issues a merged pull request's closing lines name (ADR 0300):
//! finding them in the connected accounts, deciding which ones may be closed,
//! and closing those.
//!
//! An agent or an outside contributor writes the description, so an issue is
//! closed only when the repository's Issue links name it or it is a sub-issue
//! of the Workspace's linked issue, and no more than [`MAX_CLOSING`] are.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::automation::pickup::without_slug;
use ensemblr_core::integrations::KaneoAccountId;
use ensemblr_core::review::closing::{
    self, ClosingFate, ClosingIssue, ClosingIssues, ClosingReason, MAX_CLOSING, MAX_NAMED,
    Reference,
};
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue};
use ensemblr_core::{ProjectId, Tracker};
use ensemblr_kaneo::model::Column;
use ensemblr_protocol::{Failure, IntegrationsFailure, TrackerProblem};
use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::integrations::tracker::{TrackerAccounts as _, TrackerRegistry};
use crate::shared::Shared;

/// How long the merge dialog's plan waits for the trackers. What isn't back by
/// then stays open.
pub(crate) const PLAN_PATIENCE: Duration = Duration::from_secs(20);

/// How long a merge gives the further issues, their lookups and writes
/// together: longer than Kaneo's window of 60 seconds, and short enough for an
/// agent's merge to answer within a control call's two minutes.
pub(crate) const CLOSE_PATIENCE: Duration = Duration::from_secs(75);

/// How long until a call a tracker's request limit refused is made again.
const RETRY: Duration = Duration::from_secs(3);

/// How many references are looked up at once.
const AT_ONCE: usize = 5;

/// The most characters of a reference shown as an issue's name.
const MAX_NAME: usize = 80;

/// What an issue has to be under to be closed by a merge.
#[derive(Debug, Clone)]
pub(crate) struct Scope {
    /// The Workspace's Project.
    pub(crate) project: ProjectId,
    /// That Project's own checkout, whose settings count.
    pub(crate) root: PathBuf,
    /// The issue the Workspace came from, if any.
    pub(crate) linked: Option<LinkedIssue>,
    /// What one plan's lookups read once; a new one for each plan.
    pub(crate) reads: Arc<tokio::sync::Mutex<PlanReads>>,
}

/// What the lookups of one plan share, so that Kaneo isn't asked again for
/// each issue. Only an answer is kept, never a failure.
#[derive(Debug, Default)]
pub(crate) struct PlanReads {
    /// The accounts whose projects were listed again.
    pub(crate) listed: HashSet<KaneoAccountId>,
    /// The linked issue's sub-tasks, by account.
    pub(crate) children: HashMap<KaneoAccountId, HashSet<String>>,
    /// The columns of each project that holds a named issue, by account and
    /// project, which the close writes with.
    pub(crate) columns: HashMap<(KaneoAccountId, String), Vec<Column>>,
}

/// One issue a reference names in one account.
#[derive(Debug, Clone)]
pub(crate) struct Named {
    /// The issue, as the close-out completes one.
    pub(crate) issue: LinkedIssue,
    /// Its key.
    pub(crate) identifier: String,
    /// Whether it is completed or canceled already.
    pub(crate) done: bool,
    /// Whether the [`Scope`] takes it.
    pub(crate) in_scope: bool,
}

/// What a merge would do about the further issues of a description.
#[derive(Debug, Clone, Default)]
pub(crate) struct Plan {
    /// Every issue named, with what becomes of it.
    pub(crate) issues: ClosingIssues,
    /// The ones to complete, by their place in [`Plan::issues`].
    close: Vec<(usize, LinkedIssue)>,
    /// What the plan's lookups read.
    reads: Arc<tokio::sync::Mutex<PlanReads>>,
}

/// Returns what `description`'s closing lines ask of a merge under `scope`,
/// with what the trackers answer until `deadline`. Nothing is written.
pub(crate) async fn plan(
    shared: &Arc<Shared>,
    scope: &Scope,
    description: &str,
    deadline: Instant,
) -> Plan {
    let mut references = read(description.to_owned()).await;
    references.retain(|reference| !is_linked(scope.linked.as_ref(), reference));
    let unnamed = references.len().saturating_sub(MAX_NAMED);
    references.truncate(MAX_NAMED);
    let found = look_up(shared, scope, &references, deadline).await;
    let plan = Plan {
        issues: ClosingIssues {
            issues: Vec::new(),
            unnamed: u32::try_from(unnamed).unwrap_or(u32::MAX),
        },
        close: Vec::new(),
        reads: Arc::clone(&scope.reads),
    };
    decide(plan, scope.linked.as_ref(), &references, &found)
}

/// Returns the references of `description`, read off the runtime's own
/// threads: a hostile one costs the parser seconds, and a panic in it must not
/// take the merge with it.
async fn read(description: String) -> Vec<Reference> {
    tokio::task::spawn_blocking(move || closing::references(&description))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "couldn't read a description's closing lines");
            Vec::new()
        })
}

/// Returns whether `reference` is the `linked` issue by its text: its key, or
/// its page.
fn is_linked(linked: Option<&LinkedIssue>, reference: &Reference) -> bool {
    let Some(linked) = linked else {
        return false;
    };
    match reference {
        Reference::Page(page) => without_slug(page) == without_slug(&linked.url),
        Reference::Key(key) => match &linked.tracker {
            Tracker::Linear(issue) => issue.identifier.eq_ignore_ascii_case(key),
            Tracker::Kaneo(issue) => issue.key.eq_ignore_ascii_case(key),
            Tracker::Github { .. } | Tracker::Gitlab { .. } | Tracker::Other => false,
        },
    }
}

/// Returns why `failure`, of a tracker's, left an issue unread or unwritten.
pub(crate) fn reason_of(failure: &Failure) -> ClosingReason {
    use IntegrationsFailure as I;
    let tracker = match failure {
        Failure::Integrations(I::Tracker { tracker }) => *tracker,
        Failure::Integrations(I::LinearRateLimited { .. }) => return ClosingReason::RateLimited,
        Failure::Integrations(I::LinearReconnectRequired { .. }) => {
            return ClosingReason::SignInAgain;
        }
        Failure::Integrations(I::LinearPermissionDenied) => return ClosingReason::Refused,
        Failure::Integrations(I::LinearNotConnected) => return ClosingReason::NotConnected,
        Failure::Integrations(I::LinearUnreachable | I::LinearWaitingForFleet { .. }) => {
            return ClosingReason::Unreachable;
        }
        Failure::Integrations(I::LinearInvalid { .. } | I::LinearNotFound { .. })
        | Failure::Unsupported => return ClosingReason::Rejected,
        _ => return ClosingReason::Unknown,
    };
    match tracker {
        TrackerProblem::SyncPaused | TrackerProblem::RateLimited { .. } => {
            ClosingReason::RateLimited
        }
        TrackerProblem::ReconnectRequired => ClosingReason::SignInAgain,
        TrackerProblem::PermissionDenied => ClosingReason::Refused,
        TrackerProblem::Unreachable | TrackerProblem::WaitingForFleet => ClosingReason::Unreachable,
        TrackerProblem::NotFound
        | TrackerProblem::InvalidRequest
        | TrackerProblem::SpecRefused
        | TrackerProblem::AddressInvalid
        | TrackerProblem::AssetHostRefused => ClosingReason::Rejected,
    }
}

/// Returns what `call` answers, making it again every [`RETRY`] while a
/// tracker's request limit refuses it. No attempt starts after `deadline`; one
/// already running may finish.
///
/// # Errors
///
/// `call`'s last reason, or [`ClosingReason::TimedOut`] with no attempt made.
async fn past_limit<T, F>(
    deadline: Instant,
    mut call: impl FnMut() -> F,
) -> Result<T, ClosingReason>
where
    F: Future<Output = Result<T, ClosingReason>>,
{
    let mut last = ClosingReason::TimedOut;
    while Instant::now() < deadline {
        match call().await {
            Err(ClosingReason::RateLimited) if Instant::now() + RETRY < deadline => {
                last = ClosingReason::RateLimited;
                tokio::time::sleep(RETRY).await;
            }
            answer => return answer,
        }
    }
    Err(last)
}

/// What the lookup of one reference came to.
type Looked = Result<Vec<Named>, ClosingReason>;

/// Returns what `reference` names under `scope`, waiting out a request limit
/// until `deadline`.
///
/// # Errors
///
/// Why an account couldn't answer.
async fn named(
    shared: Arc<Shared>,
    scope: Arc<Scope>,
    reference: Reference,
    deadline: Instant,
) -> Looked {
    past_limit(deadline, || async {
        TrackerRegistry
            .named(&shared, &reference, &scope)
            .await
            .map_err(|failure| {
                tracing::warn!(%failure, "couldn't look up an issue a closing line names");
                reason_of(&failure)
            })
    })
    .await
}

/// Returns what each of the first [`MAX_CLOSING`] `references` names, in their
/// order; one that isn't back by `deadline` is out of time.
async fn look_up(
    shared: &Arc<Shared>,
    scope: &Scope,
    references: &[Reference],
    deadline: Instant,
) -> Vec<Looked> {
    let scope = Arc::new(scope.clone());
    let mut waiting = references.iter().take(MAX_CLOSING).cloned().enumerate();
    let mut found = vec![Err(ClosingReason::TimedOut); references.len().min(MAX_CLOSING)];
    let lookups = async {
        let mut running = JoinSet::new();
        loop {
            while running.len() < AT_ONCE
                && let Some((index, reference)) = waiting.next()
            {
                let lookup = named(Arc::clone(shared), Arc::clone(&scope), reference, deadline);
                running.spawn(async move { (index, lookup.await) });
            }
            match running.join_next().await {
                Some(Ok((index, looked))) => {
                    if let Some(slot) = found.get_mut(index) {
                        *slot = looked;
                    }
                }
                Some(Err(error)) => tracing::warn!(%error, "an issue lookup stopped"),
                None => break,
            }
        }
    };
    if tokio::time::timeout_at(deadline, lookups).await.is_err() {
        tracing::warn!("the trackers didn't answer in time, so some issues stay open");
    }
    found
}

/// Returns `plan` with a line for each of `references`, from what `found`
/// says it names. The `linked` issue and a second name of one issue are left
/// out.
fn decide(
    mut plan: Plan,
    linked: Option<&LinkedIssue>,
    references: &[Reference],
    found: &[Looked],
) -> Plan {
    let mut seen: HashSet<_> = linked
        .and_then(|l| identity(&l.tracker))
        .into_iter()
        .collect();
    for (index, reference) in references.iter().enumerate() {
        let (fate, reason) = match found.get(index).map(|looked| looked.as_deref()) {
            None => (ClosingFate::OverLimit, None),
            Some(Err(reason)) => (ClosingFate::Failed, Some(*reason)),
            Some(Ok([])) => (ClosingFate::NotFound, None),
            Some(Ok([one])) => {
                if identity(&one.issue.tracker).is_none_or(|id| seen.insert(id)) {
                    plan.take(one);
                }
                continue;
            }
            Some(Ok(_)) => (ClosingFate::Ambiguous, None),
        };
        let (Reference::Key(text) | Reference::Page(text)) = reference;
        let name: String = text.chars().take(MAX_NAME).collect();
        if let Some(reason) = reason {
            tracing::warn!(issue = %name, ?reason, "a further issue stays open");
        }
        plan.issues.issues.push(ClosingIssue {
            name,
            url: None,
            fate,
            reason,
        });
    }
    plan
}

/// Returns what tells one tracker issue from every other: its tracker and
/// organization, and its id there.
fn identity(tracker: &Tracker) -> Option<(String, String)> {
    match tracker {
        Tracker::Linear(issue) => Some((
            format!("linear {}", issue.organization),
            issue.issue.as_str().to_owned(),
        )),
        Tracker::Kaneo(issue) => Some((
            format!("kaneo {}", issue.organization.as_str()),
            issue.issue.as_str().to_owned(),
        )),
        Tracker::Github { .. } | Tracker::Gitlab { .. } | Tracker::Other => None,
    }
}

impl Plan {
    /// Adds the one issue a reference names, to be completed when it is open
    /// and in scope.
    fn take(&mut self, one: &Named) {
        let fate = if one.done {
            ClosingFate::AlreadyDone
        } else if one.in_scope {
            self.close
                .push((self.issues.issues.len(), one.issue.clone()));
            ClosingFate::Completes
        } else {
            ClosingFate::OutOfScope
        };
        self.issues.issues.push(ClosingIssue {
            name: one.identifier.clone(),
            url: Some(one.issue.url.clone()),
            fate,
            reason: None,
        });
    }
}

/// Completes each issue `plan` says to, one after another, and returns what
/// became of every one it names. One that fails doesn't stop the others; one
/// whose turn comes after `deadline` isn't tried.
pub(crate) async fn close(
    shared: &Arc<Shared>,
    mut plan: Plan,
    deadline: Instant,
) -> ClosingIssues {
    let reads = plan.reads.lock().await;
    for (index, issue) in &plan.close {
        let Some(line) = plan.issues.issues.get_mut(*index) else {
            continue;
        };
        let closer = shared.review.merge.closer(issue);
        let mut again = false;
        let done = past_limit(deadline, || {
            let retry = std::mem::replace(&mut again, true);
            closer.complete_further(shared, issue, &reads, retry)
        })
        .await;
        (line.fate, line.reason) = match done {
            Ok(IssueCloseOut::AlreadyDone) => (ClosingFate::AlreadyDone, None),
            Ok(_) => (ClosingFate::Completes, None),
            Err(reason) => {
                tracing::warn!(issue = %line.name, ?reason, "a further issue stays open");
                (ClosingFate::Failed, Some(reason))
            }
        };
    }
    drop(reads);
    plan.issues
}

#[cfg(test)]
mod tests;
