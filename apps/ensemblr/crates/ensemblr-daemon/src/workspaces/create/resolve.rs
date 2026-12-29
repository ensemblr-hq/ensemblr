//! What a new Workspace starts from: a [`SourceRequest`] read into its Source,
//! Base branch, name and first prompt.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::integrations::LinkTracker;
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::{BranchName, ProjectId, Source, Tracker};
use ensemblr_protocol::{Failure, SourceRequest};

use crate::integrations::links;
use crate::shared::Shared;
use crate::workspaces::sources;

use super::request_head;

/// What a source request comes to once `gh` has answered.
#[derive(Debug)]
pub(super) struct Resolved {
    /// The pickup creating this Workspace, if any.
    pub(super) pickup: Option<ensemblr_core::AutomationName>,
    /// The forge that supplied a pull or merge request, absent for local sources.
    pub(super) request_forge: Option<ensemblr_core::forge::Forge>,
    pub(super) source: Source,
    /// The Base branch the source names: a pull request's, or the branch a
    /// new one is cut from.
    pub(super) base: Option<String>,
    /// What an adopted branch's Workspace is called.
    pub(super) label: Option<String>,
    /// What names a cut Workspace provisionally: an issue's title, or that of
    /// another repository's pull request.
    pub(super) prompt: Option<String>,
    /// The issues of the batch it is made for; none but for a pickup's.
    pub(super) issues: Vec<LinkedIssue>,
}

/// Resolves the `request` in `shared` for `project`, whose checkout is at
/// `root`, using its forge or the Issue links in effect for it as needed.
/// Returns the source or a validation or lookup failure. A duplicate
/// uses its source branch as the Base branch so its diff shows only new work.
///
/// # Errors
/// Returns invalid source selectors, repository failures or Tracker lookup refusals.
pub(super) async fn resolve(
    shared: &Arc<Shared>,
    root: &Path,
    project: ProjectId,
    request: SourceRequest,
) -> Result<Resolved, Failure> {
    Ok(match request {
        SourceRequest::KaneoIssue { account, issue } => {
            resolve_kaneo(shared, project, root, account, &issue).await?
        }
        SourceRequest::DefaultBranch => unresolved_source(Source::DefaultBranch),
        SourceRequest::Branch { name, duplicate } => {
            let branch = BranchName::new(name.clone())
                .map_err(|_| Failure::InvalidBranchName { branch: name })?;
            Resolved {
                base: duplicate.then(|| branch.to_string()),
                label: branch.as_str().rsplit('/').next().map(str::to_owned),
                ..unresolved_source(Source::Branch {
                    name: branch,
                    duplicate,
                })
            }
        }
        SourceRequest::PullRequest { number, accepted } => {
            let pull = sources::pull_request(shared, root, project, number).await?;
            let head =
                BranchName::new(pull.head.clone()).map_err(|_| Failure::InvalidBranchName {
                    branch: pull.head.clone(),
                })?;
            let from = match &pull.fork {
                Some(fork) => Some(request_head::admit(shared, root, &pull, fork, accepted).await?),
                None => None,
            };
            Resolved {
                request_forge: Some(pull.repo.forge),
                base: Some(pull.base),
                label: Some(pull.title.clone()),
                prompt: from.is_some().then(|| pull.title.clone()),
                ..unresolved_source(Source::PullRequest {
                    number: pull.number,
                    url: pull.url,
                    title: pull.title,
                    head,
                    from,
                })
            }
        }
        SourceRequest::Issue {
            repo,
            number,
            assigned_ok,
            id,
        } => {
            let named = (repo.as_deref(), number);
            let issue = sources::issue(shared, root, project, named, assigned_ok).await?;
            if id.is_some_and(|id| !is_issue(&issue.tracker, &id)) {
                return Err(Failure::IssueNotFound { number });
            }
            Resolved {
                prompt: Some(issue.title.clone()),
                ..unresolved_source(Source::Issue {
                    title: issue.title,
                    url: issue.url,
                    tracker: issue.tracker,
                })
            }
        }
        SourceRequest::LinearIssue { account, issue } => {
            let links = links::in_effect(shared, project, root, LinkTracker::Linear)?;
            let linked = crate::integrations::trackers::linear_source(
                shared, project, &links, account, &issue,
            )
            .await?;
            Resolved {
                prompt: Some(linked.prompt),
                ..unresolved_source(linked.source)
            }
        }
    })
}

/// Whether the forge issue `tracker` was read with the forge's own id
/// `expected`. An issue read without an id is not it.
fn is_issue(tracker: &Tracker, expected: &str) -> bool {
    matches!(
        tracker,
        Tracker::Github { id: Some(id), .. } | Tracker::Gitlab { id: Some(id), .. }
            if id == expected
    )
}

/// Resolves `issue` as `account` through `shared` for repository `project` at `root`.
/// # Errors
/// Returns Tracker lookup failures, a repository claim refusal, or that the picked links can't be read.
async fn resolve_kaneo(
    shared: &Arc<Shared>,
    project: ProjectId,
    root: &Path,
    account: ensemblr_core::integrations::KaneoAccountId,
    issue: &ensemblr_core::integrations::KaneoIssueId,
) -> Result<Resolved, Failure> {
    let claims = links::in_effect(shared, project, root, LinkTracker::Kaneo)?;
    let linked =
        crate::integrations::trackers::kaneo_source(shared, project, &claims, account, issue)
            .await?;
    Ok(Resolved {
        prompt: Some(linked.prompt),
        ..unresolved_source(linked.source)
    })
}

/// The resolution of what a pickup has read already: `source` and the `issues`
/// of its batch, with `named` naming the Workspace and its branch provisionally.
pub(super) fn found(source: Source, issues: Vec<LinkedIssue>, named: String) -> Resolved {
    Resolved {
        prompt: Some(named),
        issues,
        ..unresolved_source(source)
    }
}

/// Wraps `source` without a provisional name, prompt or Base branch, returning the resolution.
fn unresolved_source(source: Source) -> Resolved {
    Resolved {
        pickup: None,
        request_forge: None,
        source,
        base: None,
        label: None,
        prompt: None,
        issues: Vec::new(),
    }
}
