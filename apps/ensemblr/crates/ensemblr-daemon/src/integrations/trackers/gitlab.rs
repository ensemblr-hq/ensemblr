//! GitLab's unassigned open Backlog issues, including fork upstreams.

use super::github::{Fetched, GhIssue};
use crate::forge::api::ApiAnswer;
use crate::shared::Shared;
use ensemblr_core::{ProjectId, forge::ForgeRepo};
use ensemblr_protocol::SourceProblem;
use serde::Deserialize;

/// The project metadata needed for issue availability and upstream selection.
#[derive(Deserialize)]
struct Project {
    id: u64,
    #[serde(default)]
    issues_enabled: Option<bool>,
    #[serde(rename = "forked_from_project")]
    upstream: Option<Upstream>,
    path_with_namespace: String,
}

/// A partial fork descriptor; only its stable identifier is required.
#[derive(Deserialize)]
struct Upstream {
    id: u64,
}

/// An issue returned by GitLab REST.
#[derive(Deserialize)]
struct Issue {
    iid: u64,
    title: String,
    web_url: String,
    labels: Vec<String>,
    updated_at: String,
    author: Option<Author>,
}

/// The public username of an issue's author.
#[derive(Deserialize)]
struct Author {
    username: String,
}

/// Fetches unassigned open issues for project `id` on `target` into a cache answer.
pub(super) async fn fetch(shared: &Shared, id: ProjectId, target: ForgeRepo) -> Fetched {
    let repo = format!("{}/{}", target.host, target.path);
    match issues(shared, id, &target).await {
        Ok((repo, issues)) => Fetched::Issues { repo, issues },
        Err(problem) => Fetched::Failed { repo, problem },
    }
}

/// Reads project metadata and issues through `shared` for `id` on `target`,
/// returning their canonical key and rows or a source failure.
async fn issues(
    shared: &Shared,
    id: ProjectId,
    target: &ForgeRepo,
) -> Result<(String, Vec<GhIssue>), SourceProblem> {
    let encoded = url::form_urlencoded::byte_serialize(target.path.as_bytes()).collect::<String>();
    let mut project: Project = get(shared, &target.host, &format!("projects/{encoded}")).await?;
    let root = shared
        .state
        .records()
        .projects
        .get(&id)
        .map(|entry| entry.place.path.clone());
    let upstream = root
        .and_then(|root| {
            crate::settings::layer_data(shared, id, crate::settings::read(&root).settings).ok()
        })
        .is_some_and(|data| super::github::show_upstream(&data.layers()));
    if upstream && let Some(parent) = project.upstream.take() {
        project = get(shared, &target.host, &format!("projects/{}", parent.id)).await?;
    }
    let repo = format!("{}/{}", target.host, project.path_with_namespace);
    Ok((repo, open_issues(shared, &target.host, &project).await?))
}

/// Reads `project`'s open, unassigned issues on `host`; none when its Issues
/// are off.
async fn open_issues(
    shared: &Shared,
    host: &str,
    project: &Project,
) -> Result<Vec<GhIssue>, SourceProblem> {
    if project.issues_enabled == Some(false) {
        return Ok(Vec::new());
    }
    let path = format!(
        "projects/{}/issues?state=opened&assignee_id=None&order_by=updated_at&sort=desc&per_page=100",
        project.id
    );
    let issues: Vec<Issue> = get(shared, host, &path).await?;
    Ok(issues
        .into_iter()
        .map(|issue| GhIssue {
            number: issue.iid,
            title: issue.title,
            url: issue.web_url,
            labels: issue.labels,
            updated_at: issue.updated_at,
            author: issue.author.map(|author| author.username),
        })
        .collect())
}

/// Whether `asked` is the repository `target`, or the parent GitLab names for
/// it as a fork.
///
/// # Errors
///
/// How `glab` failed to name the parent.
pub(super) async fn takes(
    shared: &Shared,
    target: &ForgeRepo,
    asked: &str,
) -> Result<bool, SourceProblem> {
    if format!("{}/{}", target.host, target.path).eq_ignore_ascii_case(asked) {
        return Ok(true);
    }
    let encoded = url::form_urlencoded::byte_serialize(target.path.as_bytes()).collect::<String>();
    let fork: Project = get(shared, &target.host, &format!("projects/{encoded}")).await?;
    let Some(parent) = fork.upstream else {
        return Ok(false);
    };
    let parent: Project = get(shared, &target.host, &format!("projects/{}", parent.id)).await?;
    let named = format!("{}/{}", target.host, parent.path_with_namespace);
    Ok(named.eq_ignore_ascii_case(asked))
}

/// Reads typed JSON from `host` and `path`, returning bounded source failures.
async fn get<T: serde::de::DeserializeOwned>(
    shared: &Shared,
    host: &str,
    path: &str,
) -> Result<T, SourceProblem> {
    let answer = crate::glab::api(&shared.config, host, "GET", path, &[], None)
        .await
        .map_err(|error| {
            if matches!(error, ensemblr_protocol::Failure::GlabUnavailable) {
                SourceProblem::GlabMissing
            } else {
                SourceProblem::GlabFailed
            }
        })?;
    if let Some(problem) = problem(&answer, host) {
        return Err(problem);
    }
    serde_json::from_slice(&answer.body).map_err(|_| SourceProblem::GlabFailed)
}

/// What `host`'s `answer` says went wrong: a rate limit, a missing sign-in or
/// another refusal. `None` when it answered.
pub(super) fn problem(answer: &ApiAnswer, host: &str) -> Option<SourceProblem> {
    if answer.rate_limited() {
        return Some(SourceProblem::GlabRateLimited);
    }
    if answer.ok() {
        return None;
    }
    Some(match answer.status {
        401 => SourceProblem::GlabNotAuthenticated {
            host: host.to_owned(),
        },
        _ => SourceProblem::GlabFailed,
    })
}
