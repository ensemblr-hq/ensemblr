//! What a Workspace can be created from, as the Create from… dialog lists
//! it: a Project's branches, read from its checkout without fetching, so
//! the list is instant and works offline, and its open pull requests, from
//! `gh pr list`; and the issues and pull requests of every state the
//! composer's `#` lists, from `gh issue list` and `gh pr list`. It also reads
//! the one issue or pull request a new Workspace starts from. A Project on
//! GitLab answers each from GitLab's API instead.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::path::Path;

use ensemblr_core::forge::{Forge, ForgeRepo, parse_change_url};
use ensemblr_core::review::CommitId;
use ensemblr_core::{ProjectId, Tracker, layers};
use ensemblr_protocol::{BranchInfo, Failure, GhCommand, GlabCommand, Response};

use super::{base, create};
use crate::forge::Remote;
use crate::forge::api::ApiAnswer;
use crate::git::cli::{self, BranchTip};
use crate::shared::Shared;
use crate::{gh, settings};

mod labels;

pub(crate) use labels::forge_labels;

/// `ListBranches`.
pub(crate) async fn branches(shared: &Shared, project: ProjectId) -> Result<Response, Failure> {
    let (root, _) = create::project_place(shared, project)?;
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
    let (root, _) = create::project_place(shared, project)?;
    let repo = own_repository(shared, &root, project).await?;
    if repo.forge == Forge::Gitlab {
        return gitlab_list(shared, &repo, every_state, search, true).await;
    }
    let repository = repo.host_path();
    let list = |every_state| gh::pr_list(&shared.config, &root, &repository, every_state, search);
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
    let (root, _) = create::project_place(shared, project)?;
    let repo = own_repository(shared, &root, project).await?;
    if repo.forge == Forge::Gitlab {
        return gitlab_list(shared, &repo, true, search, false).await;
    }
    let repository = repo.host_path();
    let list =
        |every_state| gh::issue_list(&shared.config, &root, &repository, every_state, search);
    let listed = if search.trim().is_empty() {
        either(list(false), list(true)).await?
    } else {
        list(true).await?
    };
    Ok(Response::Issues {
        issues: newest_first(listed, |issue| (&issue.url, &issue.updated_at)),
    })
}

/// The repository the `origin` of `project`'s checkout at `root` names, on
/// GitHub or GitLab. The user asked for this read, so an earlier lookup that
/// named nothing is made again.
///
/// # Errors
///
/// The git or `gh` read that failed, or `NotGithub` when no repository can be
/// verified, which leaves local work available but authorizes no forge command.
async fn own_repository(
    shared: &Shared,
    root: &Path,
    project: ProjectId,
) -> Result<ForgeRepo, Failure> {
    shared.review.hosts.lookups.retry(root);
    let setting = crate::forge::setting_of(shared, project);
    let remote = Remote::read(shared, root, layers::DEFAULT_REMOTE, setting).await?;
    crate::forge::own_repository(shared, root, &remote)
        .await?
        .ok_or(Failure::Review(ensemblr_protocol::ReviewFailure::NotGithub))
}

/// What a Workspace keeps of an issue.
pub(super) struct SourceIssue {
    pub title: String,
    pub url: String,
    pub tracker: Tracker,
}

/// Reads issue `number` for a new Workspace from the repository `named`, else
/// from `project`'s own, checked out at `root` with `gh`'s `repository`.
///
/// # Remarks
///
/// A `named` repository is a Backlog's row, which another Machine may have
/// listed. It is read where its name says, and the issue's own state and
/// assignees say whether a Workspace may still be made from it, never a list,
/// which holds the newest hundred and may be minutes old (ADR 0263). With
/// `assigned_ok`, the Issues view's ask, an assigned issue is taken, and a
/// closed one or a pull request is refused.
///
/// # Errors
///
/// `InvalidRequest` for a name no forge writes, `IssueNotOpen` for an issue
/// that is closed, or assigned without `assigned_ok`, `IssueNotFound`, or the
/// forge CLI's failure.
pub(super) async fn issue(
    shared: &Shared,
    root: &Path,
    project: ProjectId,
    (named, number): (Option<&str>, u64),
    assigned_ok: bool,
) -> Result<SourceIssue, Failure> {
    let own = match named {
        Some(asked) => named_gitlab(asked)?,
        None => Some(own_repository(shared, root, project).await?),
    };
    if let Some(forge) = own.as_ref().filter(|own| own.forge == Forge::Gitlab) {
        let row = gitlab_row(shared, forge, "issues", number)
            .await?
            .ok_or(Failure::IssueNotFound { number })?;
        if named.is_some() || assigned_ok {
            let state = Some(row.state.as_str()).filter(|state| !state.is_empty());
            let unread = Failure::GlabFailed {
                command: GlabCommand::Api,
                status: None,
            };
            let standing = (state, row.assignees.as_deref());
            require_untaken(standing, ("opened", assigned_ok), number, unread)?;
        }
        return Ok(SourceIssue {
            title: row.title,
            url: row.web_url,
            tracker: Tracker::Gitlab {
                iid: row.iid,
                id: row.id.map(|id| id.to_string()),
            },
        });
    }
    let own = own.map(|own| own.host_path());
    let repository = named
        .or(own.as_deref())
        .ok_or(Failure::Review(ensemblr_protocol::ReviewFailure::NotGithub))?;
    let issue = gh::issue_view(&shared.config, root, repository, number).await?;
    if assigned_ok && parse_change_url(&issue.url).is_some() {
        return Err(Failure::IssueNotFound { number });
    }
    if named.is_some() || assigned_ok {
        let unread = Failure::GhFailed {
            command: GhCommand::IssueView,
            status: Some(0),
        };
        require_untaken(
            (issue.state.as_deref(), issue.assignees.as_deref()),
            ("OPEN", assigned_ok),
            number,
            unread,
        )?;
    }
    Ok(SourceIssue {
        title: issue.title,
        url: issue.url,
        tracker: Tracker::Github {
            number: issue.number,
            id: issue.id,
        },
    })
}

/// A pull or merge request, read to make a Workspace from.
pub(super) struct Request {
    /// The verified repository that supplied this request, including its forge and host.
    pub(super) repo: ForgeRepo,
    /// Its number.
    pub(super) number: u64,
    /// Its title.
    pub(super) title: String,
    /// Its page.
    pub(super) url: String,
    /// Its author's login, empty for a deleted account.
    pub(super) author: String,
    /// Its head branch.
    pub(super) head: String,
    /// The branch it merges into.
    pub(super) base: String,
    /// Where its head is, when that isn't the Project's own repository.
    pub(super) fork: Option<Fork>,
}

/// The other repository a request's head is in.
pub(super) struct Fork {
    /// `owner/name`; `None` when it is gone or can't be read.
    pub(super) repository: Option<String>,
    /// The request's head commit.
    pub(super) commit: CommitId,
}

/// Reads pull request or merge request `number` of `project`, checked out at
/// `root` with `gh`'s `repository`, for a new Workspace.
///
/// # Errors
///
/// `PullRequestNotFound`, or the forge CLI's failure.
pub(super) async fn pull_request(
    shared: &Shared,
    root: &Path,
    project: ProjectId,
    number: u64,
) -> Result<Request, Failure> {
    let repo = own_repository(shared, root, project).await?;
    if repo.forge == Forge::Github {
        let pull = gh::pr_view(&shared.config, root, &repo.host_path(), number).await?;
        let fork = pull.is_cross_repository.then(|| Fork {
            repository: gh::repository_name(
                pull.head_repository_owner.as_ref(),
                pull.head_repository.as_ref(),
            ),
            commit: pull.head_ref_oid,
        });
        return Ok(Request {
            repo,
            number: pull.number,
            title: pull.title,
            url: pull.url,
            author: pull.author.map(|author| author.login).unwrap_or_default(),
            head: pull.head_ref_name,
            base: pull.base_ref_name,
            fork,
        });
    }
    let row = gitlab_row(shared, &repo, "merge_requests", number)
        .await?
        .ok_or(Failure::PullRequestNotFound { number })?;
    let same = row.source_project_id.is_some() && row.source_project_id == row.target_project_id;
    let fork = if same {
        None
    } else {
        let commit =
            row.sha
                .as_deref()
                .and_then(|sha| sha.parse().ok())
                .ok_or(Failure::GlabFailed {
                    command: GlabCommand::MergeRequests,
                    status: None,
                })?;
        let source = match row.source_project_id {
            Some(id) => gitlab_project(shared, &repo, &id.to_string()).await?,
            None => None,
        };
        Some(Fork {
            repository: source.map(|source| source.path_with_namespace),
            commit,
        })
    };
    Ok(Request {
        repo,
        number: row.iid,
        title: row.title,
        url: row.web_url,
        author: row.author.map(|author| author.username).unwrap_or_default(),
        head: row.source_branch,
        base: row.target_branch,
        fork,
    })
}

/// One GitLab project, as `GET projects/<id>` gives it.
#[derive(serde::Deserialize)]
pub(super) struct GitlabProject {
    /// `group/name`, with every group between.
    pub(super) path_with_namespace: String,
    /// The project it was forked from.
    pub(super) forked_from_project: Option<GitlabParent>,
}

/// The project a GitLab project was forked from.
#[derive(serde::Deserialize)]
pub(super) struct GitlabParent {
    /// `group/name`.
    pub(super) path_with_namespace: String,
}

/// The project `key` names on `repo`'s host, an id or an encoded path; `None`
/// when GitLab says there is none for this account.
///
/// # Errors
///
/// The `glab` failure or GitLab's refusal.
pub(super) async fn gitlab_project(
    shared: &Shared,
    repo: &ForgeRepo,
    key: &str,
) -> Result<Option<GitlabProject>, Failure> {
    let path = format!("projects/{key}");
    let answer = crate::glab::api(&shared.config, &repo.host, "GET", &path, &[], None).await?;
    if answer.status == 404 {
        return Ok(None);
    }
    gitlab_body(&answer, &repo.host).map(Some)
}

/// What `answer` from `host` holds, read as `T`.
///
/// # Errors
///
/// The sign-in's repair, or `GlabFailed` for any other refusal and for a body
/// of another shape.
fn gitlab_body<T: serde::de::DeserializeOwned>(
    answer: &ApiAnswer,
    host: &str,
) -> Result<T, Failure> {
    if let Some(failure) = crate::integrations::trackers::glab_repair(answer, host) {
        return Err(failure);
    }
    if !answer.ok() {
        return Err(Failure::GlabFailed {
            command: GlabCommand::Api,
            status: Some(i32::from(answer.status)),
        });
    }
    serde_json::from_slice(&answer.body).map_err(|_| Failure::GlabFailed {
        command: GlabCommand::Api,
        status: None,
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
/// for that, and assigned to nobody, or to anybody with `assigned_ok`.
/// `standing` is the state and the assignees of the reply.
///
/// # Errors
///
/// `IssueNotOpen` for another state or an assignee, and `unread` for a reply
/// that leaves either out, which says nothing of the issue.
fn require_untaken<T>(
    standing: (Option<&str>, Option<&[T]>),
    (open, assigned_ok): (&str, bool),
    number: u64,
    unread: Failure,
) -> Result<(), Failure> {
    match standing {
        (Some(state), Some(assignees))
            if state == open && (assigned_ok || assignees.is_empty()) =>
        {
            Ok(())
        }
        (Some(_), Some(_)) => Err(Failure::IssueNotOpen { number }),
        _ => Err(unread),
    }
}

/// What the `open` and `every` lists hold together. One that the forge's
/// CLI couldn't read is logged and left out, so the other still lists; the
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
                    .inspect_err(|failure| tracing::warn!(?failure, "couldn't list"))
                    .ok()
            })
            .flatten()
            .collect()),
    }
}

/// `rows` the most recently updated first, each page once as its copy
/// updated last; `key` gives a row's page and time. A forge writes its
/// times alike (GitHub in UTC as `…Z`), so the text sorts as time does.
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

/// `repo`'s path as GitLab's `projects/` routes take it.
pub(super) fn gitlab_key(repo: &ForgeRepo) -> String {
    url::form_urlencoded::byte_serialize(repo.path.as_bytes()).collect()
}

/// Reads GitLab REST rows from `repo` and `resource`, filtering by optional project-local `iid`
/// and `search`; returns typed rows or a CLI/API failure.
async fn gitlab_rows(
    shared: &Shared,
    repo: &ForgeRepo,
    resource: &str,
    iid: Option<u64>,
    every: bool,
    search: &str,
) -> Result<Vec<GitlabRow>, Failure> {
    let encoded = gitlab_key(repo);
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
        let batch: Vec<GitlabRow> = gitlab_body(&answer, &repo.host)?;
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
struct GitlabRow {
    iid: u64,
    id: Option<u64>,
    title: String,
    web_url: String,
    #[serde(default)]
    source_branch: String,
    #[serde(default)]
    target_branch: String,
    source_project_id: Option<u64>,
    target_project_id: Option<u64>,
    /// A merge request's head commit.
    sha: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    state: String,
    #[serde(default)]
    updated_at: String,
    author: Option<GitlabAuthor>,
    /// Who an issue is assigned to; only whether anyone is matters.
    assignees: Option<Vec<serde::de::IgnoredAny>>,
}

/// The author of a REST merge request.
#[derive(serde::Deserialize)]
struct GitlabAuthor {
    username: String,
}

/// Reads row `number` of `repo`'s `resource`, `None` when GitLab lists none.
///
/// # Errors
///
/// The `glab` failure or GitLab's refusal.
async fn gitlab_row(
    shared: &Shared,
    repo: &ForgeRepo,
    resource: &str,
    number: u64,
) -> Result<Option<GitlabRow>, Failure> {
    Ok(gitlab_rows(shared, repo, resource, Some(number), true, "")
        .await?
        .into_iter()
        .find(|row| row.iid == number))
}

/// Lists `repo`'s merge requests when `pulls` is true, otherwise issues; applies `every`
/// and `search` and returns the matching protocol response. Every state with no search
/// lists the open ones on their own as well, as [`pull_requests`] does on GitHub.
async fn gitlab_list(
    shared: &Shared,
    repo: &ForgeRepo,
    every: bool,
    search: &str,
    pulls: bool,
) -> Result<Response, Failure> {
    use ensemblr_protocol::{IssueInfo, PullRequestInfo, PullRequestState};
    let resource = if pulls { "merge_requests" } else { "issues" };
    let list = |every| gitlab_rows(shared, repo, resource, None, every, search);
    let rows = if every && search.trim().is_empty() {
        let both = either(list(false), list(true)).await?;
        newest_first(both, |row| (&row.web_url, &row.updated_at))
    } else {
        list(every).await?
    };
    let forge = Some(Forge::Gitlab);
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
                    head_repository: None,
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
    use std::os::unix::fs::PermissionsExt as _;

    use ensemblr_core::forge::{Forge, ForgeRepo};
    use ensemblr_core::paths::Places;
    use ensemblr_protocol::{Failure, GhCommand, Response};

    use crate::config::Config;
    use crate::shared::Shared;

    use super::{BranchTip, either, gitlab_list, listed, newest_first};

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

    /// A `glab` whose list of every state holds only a newer closed row,
    /// and whose list of the open ones an older one.
    const CROWDED_GLAB: &str = r#"#!/bin/sh
for last; do :; done
case "$last" in
*"state=opened"*)
    printf 'HTTP/2.0 200 OK\r\n\r\n[{"iid":1,"title":"old","web_url":"https://gitlab.example.test/g/p/1","state":"opened","updated_at":"2026-01-01T00:00:00.000Z"}]' ;;
*"state=all"*)
    printf 'HTTP/2.0 200 OK\r\n\r\n[{"iid":2,"title":"new","web_url":"https://gitlab.example.test/g/p/2","state":"closed","updated_at":"2026-02-01T00:00:00.000Z"}]' ;;
*) exit 1 ;;
esac
"#;

    #[tokio::test]
    async fn gitlabs_open_issues_and_merge_requests_are_listed_past_the_newest_closed_ones() {
        let temp = tempfile::tempdir().unwrap();
        let glab = temp.path().join("glab");
        std::fs::write(&glab, CROWDED_GLAB).unwrap();
        std::fs::set_permissions(&glab, std::fs::Permissions::from_mode(0o755)).unwrap();
        let shared = Shared::open(Config {
            glab,
            harnesses: false,
            ..Config::new(Places::under(&temp.path().join("dirs"))).without_file_watching()
        })
        .unwrap();
        let repo = ForgeRepo::new(Forge::Gitlab, "gitlab.example.test", "g/p");

        let issues = gitlab_list(&shared, &repo, true, "", false).await;
        let pulls = gitlab_list(&shared, &repo, true, "", true).await;

        let Ok(Response::Issues { issues }) = issues else {
            panic!("{issues:?}");
        };
        assert_eq!(
            issues.iter().map(|issue| issue.number).collect::<Vec<_>>(),
            [2, 1]
        );
        let Ok(Response::PullRequests { pull_requests }) = pulls else {
            panic!("{pulls:?}");
        };
        assert_eq!(
            pull_requests
                .iter()
                .map(|pull| pull.number)
                .collect::<Vec<_>>(),
            [2, 1]
        );
    }
}
