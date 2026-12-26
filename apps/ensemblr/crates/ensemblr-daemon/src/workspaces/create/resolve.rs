//! What a new Workspace starts from: a [`SourceRequest`] read into its Source,
//! Base branch, name and first prompt.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::{BranchName, ProjectId, Source, Tracker};
use ensemblr_protocol::{Failure, SourceRequest};

use crate::settings;
use crate::shared::Shared;
use crate::workspaces::sources;

use super::request_head;

/// What a source request comes to once `gh` has answered.
#[derive(Debug)]
pub(super) struct Resolved {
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
}

/// Resolves the `request` in `shared` for the checkout at `root` and its
/// using GitHub or the Project's allowed Linear `teams` as
/// needed. Returns the source or a validation or lookup failure. A duplicate
/// uses its source branch as the Base branch so its diff shows only new work.
///
/// # Errors
/// Returns invalid source selectors, repository failures or Tracker lookup refusals.
pub(super) async fn resolve(
    shared: &Arc<Shared>,
    root: &Path,
    (project, teams): (ProjectId, Option<Vec<String>>),
    request: SourceRequest,
) -> Result<Resolved, Failure> {
    let resolved = unresolved_source;
    Ok(match request {
        SourceRequest::KaneoIssue { account, issue } => {
            resolve_kaneo(shared, project, root, account, &issue).await?
        }
        SourceRequest::DefaultBranch => resolved(Source::DefaultBranch),
        SourceRequest::Branch { name, duplicate } => {
            let branch = BranchName::new(name.clone())
                .map_err(|_| Failure::InvalidBranchName { branch: name })?;
            Resolved {
                base: duplicate.then(|| branch.to_string()),
                label: branch.as_str().rsplit('/').next().map(str::to_owned),
                ..resolved(Source::Branch {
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
                ..resolved(Source::PullRequest {
                    number: pull.number,
                    url: pull.url,
                    title: pull.title,
                    head,
                    from,
                })
            }
        }
        SourceRequest::Issue { repo, number } => {
            let issue = sources::issue(shared, root, project, repo.as_deref(), number).await?;
            Resolved {
                prompt: Some(issue.title.clone()),
                ..resolved(Source::Issue {
                    title: issue.title,
                    url: issue.url,
                    tracker: issue.tracker,
                })
            }
        }
        SourceRequest::LinearIssue { account, issue } => {
            let linked = crate::integrations::trackers::linear_source(
                shared,
                project,
                teams.as_deref(),
                account,
                &issue,
            )
            .await?;
            Resolved {
                prompt: Some(linked.prompt),
                ..resolved(linked.source)
            }
        }
        SourceRequest::IssueLink { title, url } => Resolved {
            prompt: Some(title.clone()),
            ..resolved(Source::Issue {
                title,
                url,
                tracker: Tracker::Other,
            })
        },
    })
}

/// Resolves `issue` as `account` through `shared` for repository `project` at `root`.
/// # Errors
/// Returns Tracker lookup failures or a repository claim refusal.
async fn resolve_kaneo(
    shared: &Arc<Shared>,
    project: ProjectId,
    root: &Path,
    account: ensemblr_core::integrations::KaneoAccountId,
    issue: &ensemblr_core::integrations::KaneoIssueId,
) -> Result<Resolved, Failure> {
    let claims = settings::read(root).settings.kaneo_projects;
    let linked =
        crate::integrations::trackers::kaneo_source(shared, project, &claims, account, issue)
            .await?;
    Ok(Resolved {
        request_forge: None,
        source: linked.source,
        base: None,
        label: None,
        prompt: Some(linked.prompt),
    })
}

/// The resolution of an issue the caller has read already: `source`, with
/// `named` naming the Workspace and its branch provisionally.
pub(super) fn found(source: Source, named: String) -> Resolved {
    Resolved {
        prompt: Some(named),
        ..unresolved_source(source)
    }
}

/// Wraps `source` without a provisional name, prompt or Base branch, returning the resolution.
fn unresolved_source(source: Source) -> Resolved {
    Resolved {
        request_forge: None,
        source,
        base: None,
        label: None,
        prompt: None,
    }
}
