//! What a new Workspace starts from: a [`SourceRequest`] read into its Source,
//! Base branch, name and first prompt.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::{BranchName, ProjectId, Source, Tracker};
use ensemblr_protocol::{Failure, GhCommand, GlabCommand, SourceRequest};

use crate::gh;
use crate::settings;
use crate::shared::Shared;

/// What a source request comes to once `gh` has answered.
#[derive(Debug)]
pub(super) struct Resolved {
    pub(super) source: Source,
    /// The Base branch the source names: a pull request's, or the branch a
    /// new one is cut from.
    pub(super) base: Option<String>,
    /// What an adopted branch's Workspace is called.
    pub(super) label: Option<String>,
    /// What names a cut Workspace provisionally, an issue's title.
    pub(super) prompt: Option<String>,
}

/// Resolves the `request` in `shared` for the checkout at `root` and its
/// `repository`, using GitHub or the Project's allowed Linear `teams` as
/// needed. Returns the source or a validation or lookup failure. A duplicate
/// uses its source branch as the Base branch so its diff shows only new work.
///
/// # Errors
/// Returns invalid source selectors, repository failures or Tracker lookup refusals.
pub(super) async fn resolve(
    shared: &Arc<Shared>,
    (root, repository): (&Path, Option<&str>),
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
        SourceRequest::PullRequest { number } => {
            let pull = source_pull_request(shared, root, repository, project, number).await?;
            if pull.is_cross_repository {
                return Err(Failure::PullRequestFromFork { number });
            }
            let head = BranchName::new(pull.head_ref_name.clone()).map_err(|_| {
                Failure::InvalidBranchName {
                    branch: pull.head_ref_name,
                }
            })?;
            Resolved {
                base: Some(pull.base_ref_name),
                label: Some(pull.title.clone()),
                ..resolved(Source::PullRequest {
                    number: pull.number,
                    url: pull.url,
                    title: pull.title,
                    head,
                })
            }
        }
        SourceRequest::Issue { repo, number } => {
            resolve_issue(shared, (root, repository), project, repo, number).await?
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

/// Resolves issue `number` of `repo` through `shared`, else of `repository` at
/// `root` on `project`'s forge.
///
/// # Remarks
///
/// An explicit `repo` is a Backlog's row, which another Machine may have
/// listed. It is read where its name says, and the issue's own state and
/// assignees say whether a Workspace may still be made from it, never a list,
/// which holds the newest hundred and may be minutes old.
///
/// # Errors
/// Returns `InvalidRequest` for a `repo` no forge writes, `IssueNotOpen` for an
/// issue of `repo` that is closed or assigned, or a forge read failure.
async fn resolve_issue(
    shared: &Arc<Shared>,
    (root, repository): (&Path, Option<&str>),
    project: ProjectId,
    repo: Option<String>,
    number: u64,
) -> Result<Resolved, Failure> {
    let gitlab = match repo.as_deref() {
        Some(asked) => named_gitlab(asked)?,
        None => crate::forge::resolve(shared, project).filter(|own| own.forge == Forge::Gitlab),
    };
    if let Some(forge) = gitlab {
        return resolve_gitlab_issue(shared, &forge, repo.is_some(), number).await;
    }

    let selected = repo.as_deref().or(repository);
    let issue = gh::issue_view(&shared.config, root, selected, number).await?;
    if repo.is_some() {
        let unread = Failure::GhFailed {
            command: GhCommand::IssueView,
            status: Some(0),
        };
        require_untaken(
            (issue.state.as_deref(), issue.assignees.as_deref()),
            "OPEN",
            number,
            unread,
        )?;
    }
    Ok(Resolved {
        prompt: Some(issue.title.clone()),
        ..unresolved_source(Source::Issue {
            title: issue.title,
            url: issue.url,
            tracker: Tracker::Github {
                number: issue.number,
                id: issue.id,
            },
        })
    })
}

/// The GitLab repository an explicit `source.repo` names, `None` when it names
/// a GitHub one.
///
/// # Remarks
///
/// The name itself says the forge, as the Backlog writes its rows: GitHub's is
/// `owner/name`, GitLab's `host/path/name`.
///
/// # Errors
///
/// `InvalidRequest` for a name of neither shape.
fn named_gitlab(asked: &str) -> Result<Option<ForgeRepo>, Failure> {
    let (first, rest) = asked
        .split_once('/')
        .filter(|_| asked.split('/').all(|part| !part.is_empty()))
        .ok_or_else(|| Failure::InvalidRequest {
            field: "source.repo".to_owned(),
        })?;
    Ok(rest
        .contains('/')
        .then(|| ForgeRepo::new(Forge::Gitlab, first, rest)))
}

/// Refuses an explicit issue unless its forge says it is `open`, its own word
/// for that, and assigned to nobody. `standing` is the state and the assignees
/// of the reply.
///
/// # Errors
///
/// `IssueNotOpen` for another state or an assignee, and `unread` for a reply
/// that leaves either out, which says nothing of the issue.
fn require_untaken<T>(
    standing: (Option<&str>, Option<&[T]>),
    open: &str,
    number: u64,
    unread: Failure,
) -> Result<(), Failure> {
    match standing {
        (Some(state), Some([])) if state == open => Ok(()),
        (Some(_), Some(_)) => Err(Failure::IssueNotOpen { number }),
        _ => Err(unread),
    }
}

/// Reads pull request `number` for `project` through `shared`'s forge CLI,
/// resolving GitHub's repository from `root` and optional `repository`.
/// Returns its branch metadata or a typed CLI/read failure.
async fn source_pull_request(
    shared: &Arc<Shared>,
    root: &Path,
    repository: Option<&str>,
    project: ProjectId,
    number: u64,
) -> Result<gh::PullRequest, Failure> {
    Ok(
        if let Some(repo) = crate::forge::resolve(shared, project)
            && repo.forge == Forge::Gitlab
        {
            let row = super::super::sources::gitlab_rows(
                shared,
                &repo,
                "merge_requests",
                Some(number),
                true,
                "",
            )
            .await?
            .into_iter()
            .find(|row| row.iid == number)
            .ok_or(Failure::PullRequestNotFound { number })?;
            gh::PullRequest {
                number: row.iid,
                title: row.title,
                url: row.web_url,
                head_ref_name: row.source_branch,
                base_ref_name: row.target_branch,
                is_cross_repository: row.source_project_id != row.target_project_id
                    || row.source_project_id.is_none(),
            }
        } else {
            gh::pr_view(&shared.config, root, repository, number).await?
        },
    )
}

/// Resolves issue `number` of `forge` through `shared`. An `explicit` one,
/// named with its repository, must be open and unassigned.
///
/// # Errors
/// Returns a missing issue, `IssueNotOpen` or a forge read failure.
async fn resolve_gitlab_issue(
    shared: &Arc<Shared>,
    forge: &ForgeRepo,
    explicit: bool,
    number: u64,
) -> Result<Resolved, Failure> {
    let row = super::super::sources::gitlab_rows(shared, forge, "issues", Some(number), true, "")
        .await?
        .into_iter()
        .find(|row| row.iid == number)
        .ok_or(Failure::IssueNotFound { number })?;
    if explicit {
        let state = Some(row.state.as_str()).filter(|state| !state.is_empty());
        let unread = Failure::GlabFailed {
            command: GlabCommand::Api,
            status: None,
        };
        require_untaken((state, row.assignees.as_deref()), "opened", number, unread)?;
    }
    Ok(Resolved {
        prompt: Some(row.title.clone()),
        source: Source::Issue {
            title: row.title,
            url: row.web_url,
            tracker: Tracker::Gitlab {
                iid: row.iid,
                id: row.id.map(|id| id.to_string()),
            },
        },
        base: None,
        label: None,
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
        source: linked.source,
        base: None,
        label: None,
        prompt: Some(linked.prompt),
    })
}

/// Wraps `source` without a provisional name, prompt or Base branch, returning the resolution.
fn unresolved_source(source: Source) -> Resolved {
    Resolved {
        source,
        base: None,
        label: None,
        prompt: None,
    }
}
