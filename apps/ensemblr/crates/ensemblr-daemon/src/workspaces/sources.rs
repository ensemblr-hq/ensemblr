//! What a Workspace can be created from, as the Create from… dialog lists
//! it: a Project's branches, read from its checkout without fetching, so
//! the list is instant and works offline, and its open pull requests, from
//! `gh pr list`; and the issues and pull requests of every state the
//! composer's `#` lists, from `gh issue list` and `gh pr list`.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};
use std::future::Future;

use ensemblr_core::{ProjectId, layers};
use ensemblr_protocol::{BranchInfo, Failure, Response};

use super::{base, create};
use crate::git::cli::{self, BranchTip};
use crate::shared::Shared;
use crate::{gh, settings};

/// `ListBranches`.
pub(crate) async fn branches(shared: &Shared, project: ProjectId) -> Result<Response, Failure> {
    let (root, _, _) = create::project_place(shared, project)?;
    let layers = settings::layer_data(shared, project, settings::read(&root).settings)?;
    let configured = layers::remote(&layers.layers());
    let remote = base::remote(&shared.config, &root, configured).await?;
    let default = base::default_branch(&shared.config, &root, &remote).await?;
    // What `SourceRequest::DefaultBranch` cuts from, as `create` decides it.
    let cuts_from = layers::branch_from(&layers.layers()).or(default);
    let tips = cli::branch_tips(&shared.config, &root, &remote).await?;
    Ok(Response::Branches {
        branches: listed(&tips, &remote, cuts_from.as_deref()),
    })
}

/// `ListPullRequests`, the most recently updated first. Every state with
/// no search lists the open ones on their own as well, so the newest
/// merged and closed ones can't push an older open one past `gh`'s cap.
pub(crate) async fn pull_requests(
    shared: &Shared,
    project: ProjectId,
    every_state: bool,
    search: &str,
) -> Result<Response, Failure> {
    if let Some(repo) = crate::forge::resolve(shared, project)
        && repo.forge == ensemblr_core::forge::Forge::Gitlab
    {
        return gitlab_list(shared, &repo, every_state, search, true).await;
    }
    let (root, _, repository) = create::project_place(shared, project)?;
    let list = |every_state| {
        gh::pr_list(
            &shared.config,
            &root,
            repository.as_deref(),
            every_state,
            search,
        )
    };
    let listed = if every_state && search.trim().is_empty() {
        either(list(false), list(true)).await?
    } else {
        list(every_state).await?
    };
    Ok(Response::PullRequests {
        pull_requests: newest_first(listed, |pull| (&pull.url, &pull.updated_at)),
    })
}

/// `ListIssues`: every issue, open or closed, GitHub's search finds for
/// `search`, the most recently updated first. With no search the open ones
/// are listed on their own as well, as [`pull_requests`]' are.
pub(crate) async fn issues(
    shared: &Shared,
    project: ProjectId,
    search: &str,
) -> Result<Response, Failure> {
    if let Some(repo) = crate::forge::resolve(shared, project)
        && repo.forge == ensemblr_core::forge::Forge::Gitlab
    {
        return gitlab_list(shared, &repo, true, search, false).await;
    }
    let (root, _, repository) = create::project_place(shared, project)?;
    let list = |every_state| {
        gh::issue_list(
            &shared.config,
            &root,
            repository.as_deref(),
            every_state,
            search,
        )
    };
    let listed = if search.trim().is_empty() {
        either(list(false), list(true)).await?
    } else {
        list(true).await?
    };
    Ok(Response::Issues {
        issues: newest_first(listed, |issue| (&issue.url, &issue.updated_at)),
    })
}

/// What the `open` and `every` lists hold together. One that `gh`
/// couldn't read is logged and left out, so the other still lists; the
/// open one's failure is the answer when neither could be read.
async fn either<T>(
    open: impl Future<Output = Result<Vec<T>, Failure>>,
    every: impl Future<Output = Result<Vec<T>, Failure>>,
) -> Result<Vec<T>, Failure> {
    match tokio::join!(open, every) {
        (Err(failure), Err(_)) => Err(failure),
        (open, every) => Ok([open, every]
            .into_iter()
            .filter_map(|listed| {
                listed
                    .inspect_err(|failure| tracing::warn!(?failure, "`gh` couldn't list"))
                    .ok()
            })
            .flatten()
            .collect()),
    }
}

/// `rows` the most recently updated first, each page once as its copy
/// updated last; `key` gives a row's page and time. GitHub gives every
/// time in UTC as `…Z`, so the text sorts as time does.
fn newest_first<T>(mut rows: Vec<T>, key: impl Fn(&T) -> (&String, &String)) -> Vec<T> {
    rows.sort_by(|a, b| key(b).1.cmp(key(a).1));
    let mut seen = HashSet::new();
    rows.into_iter()
        .filter(|row| seen.insert(key(row).0.clone()))
        .collect()
}

/// The branch `tips` name, merged by short name, without `<remote>/HEAD`:
/// `cuts_from` first, then the newest tip first, then by name.
fn listed(tips: &[BranchTip], remote: &str, cuts_from: Option<&str>) -> Vec<BranchInfo> {
    let tracking = format!("refs/remotes/{remote}/");
    let mut by_name: BTreeMap<&str, BranchInfo> = BTreeMap::new();
    for tip in tips {
        let (short, on_remote) = match tip.name.strip_prefix("refs/heads/") {
            Some(short) => (short, false),
            None => match tip.name.strip_prefix(&tracking) {
                Some("HEAD") | None => continue,
                Some(short) => (short, true),
            },
        };
        let branch = by_name.entry(short).or_insert_with(|| BranchInfo {
            name: short.to_owned(),
            local: false,
            remote: false,
            default: cuts_from == Some(short),
            checked_out: false,
            updated: tip.updated,
        });
        branch.local |= !on_remote;
        branch.remote |= on_remote;
        branch.checked_out |= tip.checked_out;
        branch.updated = branch.updated.max(tip.updated);
    }
    let mut branches: Vec<BranchInfo> = by_name.into_values().collect();
    // Stable, so equal tips keep the map's name order.
    branches.sort_by_key(|branch| (!branch.default, Reverse(branch.updated)));
    branches
}

/// Reads GitLab REST rows from `repo` and `resource`, filtering by optional project-local `iid`
/// and `search`; returns typed rows or a CLI/API failure.
pub(super) async fn gitlab_rows(
    shared: &Shared,
    repo: &ensemblr_core::forge::ForgeRepo,
    resource: &str,
    iid: Option<u64>,
    every: bool,
    search: &str,
) -> Result<Vec<GitlabRow>, Failure> {
    let encoded: String = url::form_urlencoded::byte_serialize(repo.path.as_bytes()).collect();
    let iid = iid.or_else(|| search.trim().trim_start_matches('#').parse::<u64>().ok());
    let query = {
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.append_pair("state", if every { "all" } else { "opened" });
        query
            .append_pair("order_by", "updated_at")
            .append_pair("sort", "desc")
            .append_pair("per_page", "100");
        if let Some(iid) = iid {
            query.append_pair("iids[]", &iid.to_string());
        }
        if iid.is_none() && !search.trim().is_empty() {
            query.append_pair("search", search.trim());
        }
        query.finish()
    };
    let mut rows = Vec::new();
    let pages = if resource == "merge_requests" && iid.is_none() {
        2
    } else {
        1
    };
    for page in 1..=pages {
        let path = format!("projects/{encoded}/{resource}?{query}&page={page}");
        let answer = crate::glab::api(&shared.config, &repo.host, "GET", &path, &[], None).await?;
        if let Some(failure) = crate::integrations::trackers::glab_repair(&answer, &repo.host) {
            return Err(failure);
        }
        if !answer.ok() {
            return Err(Failure::GlabFailed {
                command: ensemblr_protocol::GlabCommand::Api,
                status: Some(i32::from(answer.status)),
            });
        }
        let batch: Vec<GitlabRow> =
            serde_json::from_slice(&answer.body).map_err(|_| Failure::GlabFailed {
                command: ensemblr_protocol::GlabCommand::Api,
                status: None,
            })?;
        let last = batch.len() < 100;
        rows.extend(batch);
        if last {
            break;
        }
    }
    Ok(rows)
}

/// One REST issue or merge request; `iid` is local to the project, `id` global to the host.
#[derive(serde::Deserialize)]
pub(super) struct GitlabRow {
    pub iid: u64,
    pub id: Option<u64>,
    pub title: String,
    pub web_url: String,
    #[serde(default)]
    pub source_branch: String,
    #[serde(default)]
    pub target_branch: String,
    pub source_project_id: Option<u64>,
    pub target_project_id: Option<u64>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub updated_at: String,
    pub author: Option<GitlabAuthor>,
    /// Who an issue is assigned to; only whether anyone is matters.
    pub assignees: Option<Vec<serde::de::IgnoredAny>>,
}

/// The author of a REST merge request.
#[derive(serde::Deserialize)]
pub(super) struct GitlabAuthor {
    pub username: String,
}

/// Lists `repo`'s merge requests when `pulls` is true, otherwise issues; applies `every`
/// and `search` and returns the matching protocol response.
async fn gitlab_list(
    shared: &Shared,
    repo: &ensemblr_core::forge::ForgeRepo,
    every: bool,
    search: &str,
    pulls: bool,
) -> Result<Response, Failure> {
    use ensemblr_protocol::{IssueInfo, PullRequestInfo, PullRequestState};
    let rows = gitlab_rows(
        shared,
        repo,
        if pulls { "merge_requests" } else { "issues" },
        None,
        every,
        search,
    )
    .await?;
    let forge = Some(ensemblr_core::forge::Forge::Gitlab);
    Ok(if pulls {
        Response::PullRequests {
            pull_requests: rows
                .into_iter()
                .map(|row| PullRequestInfo {
                    number: row.iid,
                    title: row.title,
                    url: row.web_url,
                    author: row.author.map(|author| author.username).unwrap_or_default(),
                    head: row.source_branch,
                    base: row.target_branch,
                    draft: row.draft,
                    state: match row.state.as_str() {
                        "merged" => PullRequestState::Merged,
                        "closed" => PullRequestState::Closed,
                        _ => PullRequestState::Open,
                    },
                    cross_repository: row.source_project_id != row.target_project_id
                        || row.source_project_id.is_none(),
                    updated_at: row.updated_at,
                    forge,
                })
                .collect(),
        }
    } else {
        Response::Issues {
            issues: rows
                .into_iter()
                .map(|row| IssueInfo {
                    number: row.iid,
                    title: row.title,
                    url: row.web_url,
                    closed: row.state == "closed",
                    updated_at: row.updated_at,
                    forge,
                })
                .collect(),
        }
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_protocol::{Failure, GhCommand};

    use super::{BranchTip, either, listed, newest_first};

    #[test]
    fn a_page_listed_twice_keeps_its_copy_updated_last_newest_first() {
        let rows: Vec<(String, String)> = [
            ("pull/7", "2026-11-01T00:00:00Z"),
            ("pull/8", "2026-11-10T00:00:00Z"),
            ("pull/7", "2026-11-20T00:00:00Z"),
        ]
        .into_iter()
        .map(|(page, at)| (page.to_owned(), at.to_owned()))
        .collect();

        let kept = newest_first(rows, |(page, at)| (page, at));

        let kept: Vec<(&str, &str)> = kept
            .iter()
            .map(|(page, at)| (page.as_str(), at.as_str()))
            .collect();
        assert_eq!(
            kept,
            [
                ("pull/7", "2026-11-20T00:00:00Z"),
                ("pull/8", "2026-11-10T00:00:00Z")
            ]
        );
    }

    #[tokio::test]
    async fn one_list_gh_couldnt_read_leaves_the_other_and_both_failing_fail() {
        let failed = || Failure::GhFailed {
            command: GhCommand::PrList,
            status: Some(1),
        };

        let open = either(async { Ok(vec![7]) }, async { Err(failed()) }).await;
        let every = either(async { Err(failed()) }, async { Ok(vec![8]) }).await;
        let neither = either::<u64>(async { Err(failed()) }, async { Err(failed()) }).await;

        assert_eq!(open, Ok(vec![7]));
        assert_eq!(every, Ok(vec![8]));
        assert_eq!(neither, Err(failed()));
    }

    #[test]
    fn branches_merge_by_short_name_with_the_one_cut_from_first_then_the_newest() {
        let tips: Vec<BranchTip> = [
            ("refs/heads/main", 100),
            ("refs/heads/work", 300),
            ("refs/remotes/origin/HEAD", 100),
            ("refs/remotes/origin/main", 150),
            ("refs/remotes/origin/feature/x", 200),
            ("refs/remotes/origin/b", 200),
            ("refs/remotes/upstream/elsewhere", 900),
        ]
        .into_iter()
        .map(|(name, updated)| BranchTip {
            name: name.to_owned(),
            updated,
            checked_out: name == "refs/heads/work",
        })
        .collect();

        let branches = listed(&tips, "origin", Some("main"));

        let shown: Vec<_> = branches
            .iter()
            .map(|branch| {
                (
                    branch.name.as_str(),
                    branch.local,
                    branch.remote,
                    branch.default,
                    branch.checked_out,
                    branch.updated,
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("main", true, true, true, false, 150),
                ("work", true, false, false, true, 300),
                ("b", false, true, false, false, 200),
                ("feature/x", false, true, false, false, 200),
            ]
        );
    }
}
