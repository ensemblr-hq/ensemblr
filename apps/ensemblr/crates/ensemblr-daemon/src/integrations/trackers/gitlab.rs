//! GitLab's open issues, fork upstreams included: the unassigned ones the
//! Backlog lists and the ready ones pickup asks for.

use super::github::{Fetched, GhIssue};
use super::ready::MOST;
use crate::forge::api::ApiAnswer;
use crate::shared::Shared;
use ensemblr_core::automation::pickup::marks;
use ensemblr_core::forge::{ForgeRepo, parse_issue_url};
use ensemblr_protocol::SourceProblem;
use serde::Deserialize;

/// How many rows one page of GitLab's REST API holds at most.
const PAGE: usize = 100;

/// The project metadata needed for issue availability and upstream selection.
#[derive(Deserialize)]
pub(super) struct Project {
    id: u64,
    #[serde(default)]
    issues_enabled: Option<bool>,
    #[serde(rename = "forked_from_project")]
    upstream: Option<Upstream>,
    pub(super) path_with_namespace: String,
}

/// A partial fork descriptor; only its stable identifier is required.
#[derive(Deserialize)]
struct Upstream {
    id: u64,
}

/// An issue returned by GitLab REST.
#[derive(Deserialize)]
struct Issue {
    #[serde(default)]
    id: Option<u64>,
    iid: u64,
    title: String,
    web_url: String,
    updated_at: String,
    #[serde(default)]
    labels: Vec<String>,
}

/// One issue as it is asked for by its number.
#[derive(Deserialize)]
struct Asked {
    state: String,
    labels: Vec<String>,
}

impl From<Issue> for GhIssue {
    /// The issue as the Backlog keeps a forge's.
    fn from(issue: Issue) -> Self {
        Self {
            number: issue.iid,
            id: issue.id.map(|id| id.to_string()),
            title: issue.title,
            url: issue.web_url,
            updated_at: issue.updated_at,
        }
    }
}

/// A label of a GitLab project.
#[derive(Deserialize)]
struct Label {
    name: String,
}

/// Fetches unassigned open issues of `target`, or of the project it was
/// forked from with `upstream`, into a cache answer.
pub(super) async fn fetch(shared: &Shared, target: ForgeRepo, upstream: bool) -> Fetched {
    let repo = format!("{}/{}", target.host, target.path);
    match issues(shared, &target, upstream).await {
        Ok((repo, issues)) => Fetched::Issues { repo, issues },
        Err(problem) => Fetched::Failed { repo, problem },
    }
}

/// The unassigned open issues of the project [`source_project`] picks and its
/// canonical key, or a source failure.
async fn issues(
    shared: &Shared,
    target: &ForgeRepo,
    upstream: bool,
) -> Result<(String, Vec<GhIssue>), SourceProblem> {
    let project = source_project(shared, target, upstream).await?;
    let repo = format!("{}/{}", target.host, project.path_with_namespace);
    Ok((repo, open_issues(shared, &target.host, &project).await?))
}

/// The GitLab project whose issues are read: `target`'s, or with `upstream`
/// the one it was forked from, when there is one.
///
/// # Errors
///
/// The [`SourceProblem`] of the request that failed.
pub(super) async fn source_project(
    shared: &Shared,
    target: &ForgeRepo,
    upstream: bool,
) -> Result<Project, SourceProblem> {
    let encoded = url::form_urlencoded::byte_serialize(target.path.as_bytes()).collect::<String>();
    let mut project: Project = get(shared, &target.host, &format!("projects/{encoded}")).await?;
    if upstream && let Some(parent) = project.upstream.take() {
        project = get(shared, &target.host, &format!("projects/{}", parent.id)).await?;
    }
    Ok(project)
}

/// The id of the project [`source_project`] picks.
///
/// # Errors
///
/// The [`SourceProblem`] of the request that failed.
pub(super) async fn source_id(
    shared: &Shared,
    target: &ForgeRepo,
    upstream: bool,
) -> Result<u64, SourceProblem> {
    source_project(shared, target, upstream)
        .await
        .map(|project| project.id)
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
    Ok(issues.into_iter().map(GhIssue::from).collect())
}

/// The open issues that carry the label `marker`, assigned or not, of
/// `parent`, the upstream already read for them, else of `target`, the oldest
/// update first, of the first [`MOST`] GitLab lists; whether it may have more;
/// and whether the project has such a label. GitLab's label filter minds case,
/// so the labels `marker` names are looked up first.
///
/// # Errors
///
/// The [`SourceProblem`] of the request that failed.
pub(super) async fn ready(
    shared: &Shared,
    target: &ForgeRepo,
    parent: Option<Project>,
    marker: &str,
) -> Result<(Vec<GhIssue>, bool, bool), SourceProblem> {
    let host = &target.host;
    let project = match parent {
        Some(project) => project,
        None => source_project(shared, target, false).await?,
    };
    let labels = labels(shared, host, project.id, marker).await?;
    let labelled = !labels.is_empty();
    if project.issues_enabled == Some(false) {
        return Ok((Vec::new(), false, labelled));
    }
    let mut found: Vec<GhIssue> = Vec::new();
    let mut read = 0;
    for label in labels {
        let base = format!(
            "projects/{}/issues?state=opened&labels={}&order_by=updated_at&sort=asc&per_page={PAGE}",
            project.id,
            query(&label)
        );
        for page in 1.. {
            if read >= MOST {
                return Ok((found, true, labelled));
            }
            let rows: Vec<Issue> = get(shared, host, &format!("{base}&page={page}")).await?;
            let last = rows.len() < PAGE;
            read += rows.len();
            for row in rows {
                let ready = row.labels.iter().any(|label| marks(marker, label));
                if ready && found.iter().all(|held| held.number != row.iid) {
                    found.push(row.into());
                }
            }
            if last {
                break;
            }
        }
    }
    Ok((found, false, labelled))
}

/// Whether the issue whose page is `url` is open with a label `carries` accepts,
/// in the project of that page; `None` when GitLab can't tell.
pub(super) async fn carries_marker(
    shared: &Shared,
    url: &str,
    carries: impl Fn(&str) -> bool,
) -> Option<bool> {
    let page = parse_issue_url(url)?;
    let path = format!("projects/{}/issues/{}", query(&page.path), page.number);
    let issue: Asked = get(shared, &page.host, &path).await.ok()?;
    Some(issue.state == "opened" && issue.labels.iter().any(|label| carries(label)))
}

/// The names of the labels of the project `id` on `host` that `marker` names.
/// The search finds every label that holds the marker's text, so the one meant
/// can be on any page.
///
/// # Errors
///
/// The [`SourceProblem`] of the request that failed.
async fn labels(
    shared: &Shared,
    host: &str,
    id: u64,
    marker: &str,
) -> Result<Vec<String>, SourceProblem> {
    let search = query(marker.trim());
    let mut named = Vec::new();
    for page in 1.. {
        let path = format!("projects/{id}/labels?search={search}&per_page={PAGE}&page={page}");
        let batch: Vec<Label> = get(shared, host, &path).await?;
        let last = batch.len() < PAGE;
        let all = batch.into_iter().map(|label| label.name);
        named.extend(all.filter(|name| marks(marker, name)));
        if last {
            break;
        }
    }
    Ok(named)
}

/// `text` as one value of a query string.
fn query(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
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
