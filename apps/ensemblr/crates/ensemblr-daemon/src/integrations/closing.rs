//! The further issues a merged pull request's closing lines name (ADR 0300):
//! finding them in the connected accounts, deciding which ones may be closed,
//! and closing those.
//!
//! An agent or an outside contributor writes the description, so an issue is
//! closed only when the repository's Issue links name it or it is a sub-issue
//! of the Workspace's linked issue, and no more than [`MAX_CLOSING`] are.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::automation::pickup::without_slug;
use ensemblr_core::review::closing::{
    self, ClosingFate, ClosingIssue, ClosingIssues, MAX_CLOSING, MAX_NAMED, Reference,
};
use ensemblr_core::review::merge::{IssueCloseOut, LinkedIssue};
use ensemblr_core::{ProjectId, Tracker};
use ensemblr_protocol::Failure;
use tokio::task::JoinSet;

use crate::integrations::tracker::{TrackerAccounts as _, TrackerRegistry};
use crate::shared::Shared;

/// How long a plan waits for the trackers. What isn't back by then stays open.
const PLAN_PATIENCE: Duration = Duration::from_secs(20);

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
}

/// Returns what `description`'s closing lines ask of a merge under `scope`.
/// Nothing is written.
pub(crate) async fn plan(shared: &Arc<Shared>, scope: &Scope, description: &str) -> Plan {
    let mut references = read(description.to_owned()).await;
    references.retain(|reference| !is_linked(scope.linked.as_ref(), reference));
    let unnamed = references.len().saturating_sub(MAX_NAMED);
    references.truncate(MAX_NAMED);
    let found = look_up(shared, scope, &references).await;
    let plan = Plan {
        issues: ClosingIssues {
            issues: Vec::new(),
            unnamed: u32::try_from(unnamed).unwrap_or(u32::MAX),
        },
        close: Vec::new(),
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

/// Returns what each of the first [`MAX_CLOSING`] `references` names, in their
/// order: `None` for one that couldn't be read, or wasn't back in time.
async fn look_up(
    shared: &Arc<Shared>,
    scope: &Scope,
    references: &[Reference],
) -> Vec<Option<Vec<Named>>> {
    let scope = Arc::new(scope.clone());
    let mut waiting = references.iter().take(MAX_CLOSING).cloned().enumerate();
    let mut found = vec![None; references.len().min(MAX_CLOSING)];
    let lookups = async {
        let mut running = JoinSet::new();
        loop {
            while running.len() < AT_ONCE
                && let Some((index, reference)) = waiting.next()
            {
                let (shared, scope) = (Arc::clone(shared), Arc::clone(&scope));
                running.spawn(async move {
                    let named = TrackerRegistry.named(&shared, &reference, &scope).await;
                    (index, named)
                });
            }
            match running.join_next().await {
                Some(Ok((index, Ok(named)))) => found[index] = Some(named),
                Some(Ok((_, Err(failure)))) => unread(&failure),
                Some(Err(error)) => tracing::warn!(%error, "an issue lookup stopped"),
                None => break,
            }
        }
    };
    if tokio::time::timeout(PLAN_PATIENCE, lookups).await.is_err() {
        tracing::warn!("the trackers didn't answer in time, so some issues stay open");
    }
    found
}

/// Logs why a reference couldn't be looked up.
fn unread(failure: &Failure) {
    tracing::warn!(%failure, "couldn't look up an issue a closing line names");
}

/// Returns `plan` with a line for each of `references`, from what `found`
/// says it names. The `linked` issue and a second name of one issue are left
/// out.
fn decide(
    mut plan: Plan,
    linked: Option<&LinkedIssue>,
    references: &[Reference],
    found: &[Option<Vec<Named>>],
) -> Plan {
    let mut seen: HashSet<_> = linked
        .and_then(|l| identity(&l.tracker))
        .into_iter()
        .collect();
    for (index, reference) in references.iter().enumerate() {
        let fate = match found.get(index).map(Option::as_deref) {
            None => ClosingFate::OverLimit,
            Some(None) => ClosingFate::Failed,
            Some(Some([])) => ClosingFate::NotFound,
            Some(Some([one])) => {
                if identity(&one.issue.tracker).is_none_or(|id| seen.insert(id)) {
                    plan.take(one);
                }
                continue;
            }
            Some(Some(_)) => ClosingFate::Ambiguous,
        };
        let (Reference::Key(text) | Reference::Page(text)) = reference;
        plan.issues.issues.push(ClosingIssue {
            name: text.chars().take(MAX_NAME).collect(),
            url: None,
            fate,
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
        });
    }
}

/// Completes each issue `plan` says to, one after another, and returns what
/// became of every one it names. One that fails doesn't stop the others.
pub(crate) async fn close(shared: &Arc<Shared>, mut plan: Plan) -> ClosingIssues {
    for (index, issue) in &plan.close {
        let closer = shared.review.merge.closer(issue);
        let fate = match closer.complete(shared, issue).await {
            Ok(IssueCloseOut::Closed) => ClosingFate::Completes,
            Ok(IssueCloseOut::AlreadyDone) => ClosingFate::AlreadyDone,
            Ok(_) | Err(_) => ClosingFate::Failed,
        };
        plan.issues.issues[*index].fate = fate;
    }
    plan.issues
}

#[cfg(test)]
mod tests;
