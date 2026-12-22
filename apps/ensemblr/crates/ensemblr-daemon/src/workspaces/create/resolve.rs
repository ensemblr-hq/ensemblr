//! What a new Workspace starts from: a [`SourceRequest`] read into its Source,
//! Base branch, name and first prompt.

use std::path::Path;
use std::sync::Arc;

use ensemblr_core::{BranchName, ProjectId, Source, Tracker};
use ensemblr_protocol::{Failure, SourceRequest};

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

/// Resolves issue `number` of `repo`, or of `repository` at `root`, on
/// `project`'s forge through `shared`.
///
/// # Errors
/// Returns an unclaimed repository or a forge read failure.
async fn resolve_issue(
    shared: &Arc<Shared>,
    (root, repository): (&Path, Option<&str>),
    project: ProjectId,
    repo: Option<String>,
    number: u64,
) -> Result<Resolved, Failure> {
    if let Some(forge) = crate::forge::resolve(shared, project)
        && forge.forge == ensemblr_core::forge::Forge::Gitlab
    {
        return resolve_gitlab_issue(shared, (project, root), forge, repo.as_deref(), number).await;
    }

    let selected = match repo.as_deref() {
        Some(asked) => {
            let held =
                || crate::integrations::trackers::has_github_issue(shared, project, asked, number);
            listed(shared, (project, root), (asked, number), held).await?;
            Some(asked)
        }
        None => repository,
    };
    let issue = gh::issue_view(&shared.config, root, selected, number).await?;
    Ok(Resolved {
        prompt: Some(issue.title.clone()),
        ..unresolved_source(Source::Issue {
            title: issue.title,
            url: issue.url,
            tracker: Tracker::Github {
                number: issue.number,
            },
        })
    })
}

/// Lets issue `number` of the repository `asked` make a Workspace of
/// `project` when the cached Backlog holds it, as `held` says, fetching once
/// from the checkout at `root` when it doesn't.
///
/// # Remarks
///
/// A clone just made, or one last asked a while ago, may not list an issue
/// another Machine does, and a fresh clone of a fork has none of the settings
/// or remotes that made that Machine list the parent's: the forge's word on
/// the parent takes it, from the same open, unassigned query.
///
/// # Errors
///
/// How the forge failed, `IssueNotOpen` for an issue of its repository or of
/// the parent that isn't open and unassigned, and `InvalidRequest` for any
/// other repository.
async fn listed(
    shared: &Arc<Shared>,
    (project, root): (ProjectId, &Path),
    (asked, number): (&str, u64),
    held: impl Fn() -> bool,
) -> Result<(), Failure> {
    use crate::integrations::trackers;

    if held() {
        return Ok(());
    }
    trackers::refresh_project(shared, project, root).await;
    if held() {
        return Ok(());
    }
    if let Some(failure) = trackers::source_failure(shared, project) {
        return Err(failure);
    }
    let not_open = Failure::IssueNotOpen { number };
    if trackers::source_repo(shared, project).is_some_and(|repo| repo.eq_ignore_ascii_case(asked)) {
        return Err(not_open);
    }
    match trackers::parent_issues(shared, project, root, asked).await? {
        Some(numbers) if numbers.contains(&number) => Ok(()),
        Some(_) => Err(not_open),
        None => Err(Failure::InvalidRequest {
            field: "source.repo".to_owned(),
        }),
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
            && repo.forge == ensemblr_core::forge::Forge::Gitlab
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

/// Resolves `number` on `forge` for `project` at `root`, authorizing
/// `asked_repo` against `shared`'s Backlog cache. Returns its linked issue or a
/// typed refusal.
async fn resolve_gitlab_issue(
    shared: &Arc<Shared>,
    (project, root): (ProjectId, &Path),
    forge: ensemblr_core::forge::ForgeRepo,
    asked_repo: Option<&str>,
    number: u64,
) -> Result<Resolved, Failure> {
    let forge = match asked_repo {
        Some(asked) => {
            let held =
                || crate::integrations::trackers::has_gitlab_issue(shared, project, asked, number);
            listed(shared, (project, root), (asked, number), held).await?;
            let (host, path) = asked.split_once('/').ok_or(Failure::InvalidRequest {
                field: "source.repo".into(),
            })?;
            ensemblr_core::forge::ForgeRepo::new(ensemblr_core::forge::Forge::Gitlab, host, path)
        }
        None => forge,
    };
    let row = super::super::sources::gitlab_rows(shared, &forge, "issues", Some(number), true, "")
        .await?
        .into_iter()
        .find(|row| row.iid == number)
        .ok_or(Failure::IssueNotFound { number })?;
    Ok(Resolved {
        prompt: Some(row.title.clone()),
        source: Source::Issue {
            title: row.title,
            url: row.web_url,
            tracker: Tracker::Gitlab { iid: row.iid },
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
