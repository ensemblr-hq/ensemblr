//! What `gh` prints, read tolerantly: every field defaults, an unknown
//! value reads as unknown, never as a failure (plan risk 6). The tests read
//! output as gh 2.x prints it.

use std::str::FromStr as _;

use ensemblr_core::review::CommitId;
use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::pr::{
    Check, CheckState, ForgeComment, ForgeThread, MergeStateStatus, Mergeable, PrRef, PrSnapshot,
    PrState, ReviewDecision,
};
use ensemblr_core::{BranchName, RepoPath};
use serde::Deserialize;

use crate::review::forge::store::Repo;

/// A time as GitHub writes it, in milliseconds since the Unix epoch.
fn millis(text: Option<&str>) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(text?)
        .ok()
        .map(|time| time.timestamp_millis())
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawPr {
    number: u64,
    url: String,
    state: String,
    is_draft: bool,
    title: String,
    body: String,
    head_ref_name: String,
    head_ref_oid: String,
    base_ref_name: String,
    mergeable: String,
    merge_state_status: String,
    review_decision: Option<String>,
    comments: Vec<serde_json::Value>,
    reviews: Vec<serde_json::Value>,
    updated_at: Option<String>,
    merged_at: Option<String>,
    is_cross_repository: bool,
}

/// Whether `gh pr view --json …`'s pull request comes from another
/// repository, a fork.
pub(in crate::review) fn is_cross_repository(json: &[u8]) -> bool {
    serde_json::from_slice::<RawPr>(json).is_ok_and(|raw| raw.is_cross_repository)
}

/// `gh pr view --json …`'s pull request, without its checks; `None` when
/// what it printed isn't one.
pub(in crate::review) fn pull_request(json: &[u8]) -> Option<PrSnapshot> {
    let raw: RawPr = serde_json::from_slice(json).ok()?;
    let head = BranchName::new(raw.head_ref_name).ok()?;
    let base = BranchName::new(raw.base_ref_name).ok()?;
    let state = match raw.state.as_str() {
        "MERGED" => PrState::Merged {
            at: millis(raw.merged_at.as_deref()).unwrap_or_default(),
        },
        "CLOSED" => PrState::Closed,
        _ if raw.is_draft => PrState::Draft,
        _ => PrState::Open,
    };
    Some(PrSnapshot {
        pr: PrRef {
            number: raw.number,
            url: raw.url,
            head,
            base,
        },
        state,
        title: raw.title,
        body: raw.body,
        head: CommitId::from_str(&raw.head_ref_oid).unwrap_or(CommitId::from_bytes([0; 20])),
        base_commit: None,
        mergeable: match raw.mergeable.as_str() {
            "MERGEABLE" => Mergeable::Mergeable,
            "CONFLICTING" => Mergeable::Conflicting,
            _ => Mergeable::Unknown,
        },
        merge_state: merge_state(&raw.merge_state_status),
        review_decision: match raw.review_decision.as_deref() {
            Some("APPROVED") => Some(ReviewDecision::Approved),
            Some("CHANGES_REQUESTED") => Some(ReviewDecision::ChangesRequested),
            Some("REVIEW_REQUIRED") => Some(ReviewDecision::ReviewRequired),
            _ => None,
        },
        checks: Vec::new(),
        comments: u32::try_from(raw.comments.len() + raw.reviews.len()).unwrap_or(u32::MAX),
        updated_at: millis(raw.updated_at.as_deref()).unwrap_or_default(),
        merge_detail: None,
        approvals: None,
    })
}

fn merge_state(word: &str) -> MergeStateStatus {
    match word {
        "BEHIND" => MergeStateStatus::Behind,
        "BLOCKED" => MergeStateStatus::Blocked,
        "CLEAN" => MergeStateStatus::Clean,
        "DIRTY" => MergeStateStatus::Dirty,
        "DRAFT" => MergeStateStatus::Draft,
        "HAS_HOOKS" => MergeStateStatus::HasHooks,
        "UNSTABLE" => MergeStateStatus::Unstable,
        _ => MergeStateStatus::Unknown,
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawCheck {
    name: String,
    state: String,
    bucket: String,
    link: Option<String>,
    workflow: Option<String>,
}

/// `gh pr checks --json name,state,bucket,link,workflow`. `required` is
/// what the caller knows: `Some(true)` for `--required`'s list.
pub(in crate::review) fn checks(json: &[u8], required: Option<bool>) -> Option<Vec<Check>> {
    let raw: Vec<RawCheck> = serde_json::from_slice(json).ok()?;
    Some(
        raw.into_iter()
            .map(|check| Check {
                state: check_state(&check.bucket, &check.state),
                name: check.name,
                required,
                link: check.link.filter(|link| !link.is_empty()),
                workflow: check.workflow.filter(|workflow| !workflow.is_empty()),
            })
            .collect(),
    )
}

/// The bucket gh sorts a check into, else its own state.
fn check_state(bucket: &str, state: &str) -> CheckState {
    match bucket {
        "pass" => CheckState::Pass,
        "fail" => CheckState::Fail,
        "pending" => CheckState::Pending,
        "skipping" => CheckState::Skipped,
        "cancel" => CheckState::Cancelled,
        _ => match state {
            "SUCCESS" | "NEUTRAL" => CheckState::Pass,
            "SKIPPED" => CheckState::Skipped,
            "CANCELLED" => CheckState::Cancelled,
            "FAILURE" | "ERROR" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => {
                CheckState::Fail
            }
            _ => CheckState::Pending,
        },
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawRepo {
    name_with_owner: String,
    url: String,
    squash_merge_allowed: Option<bool>,
    merge_commit_allowed: Option<bool>,
    rebase_merge_allowed: Option<bool>,
}

/// `gh repo view --json nameWithOwner,url,squashMergeAllowed,…`. A method
/// gh didn't say about counts as allowed; squash comes first. The repository's
/// host is the one in the returned `url`, so an Enterprise answer keeps its
/// authority, and github.com stands in when `url` names none.
///
/// # Arguments
///
/// `json` is gh's output; returns `None` when it isn't a repository.
pub(in crate::review) fn repo(json: &[u8]) -> Option<Repo> {
    let raw: RawRepo = serde_json::from_slice(json).ok()?;
    raw.name_with_owner.split_once('/')?;
    let methods = [
        (MergeMethod::Squash, raw.squash_merge_allowed),
        (MergeMethod::Merge, raw.merge_commit_allowed),
        (MergeMethod::Rebase, raw.rebase_merge_allowed),
    ]
    .into_iter()
    .filter(|(_, allowed)| allowed.unwrap_or(true))
    .map(|(method, _)| method)
    .collect();
    let host = ensemblr_core::project_key::authority_and_path(&raw.url).map_or_else(
        || ensemblr_core::forge::GITHUB_HOST.to_owned(),
        |(host, _)| host,
    );
    Some(Repo::github_on(&host, &raw.name_with_owner, methods))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawThread {
    id: String,
    is_resolved: bool,
    is_outdated: bool,
    path: Option<String>,
    line: Option<u32>,
    original_line: Option<u32>,
    diff_side: Option<String>,
    comments: RawNodes<RawComment>,
}

#[derive(Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawNodes<T> {
    nodes: Vec<T>,
    page_info: RawPageInfo,
}

impl<T> Default for RawNodes<T> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            page_info: RawPageInfo::default(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawPageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

/// A thread whose comments go on past the page its thread came with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::review) struct MoreComments {
    /// The thread's place in the list [`threads`] reads.
    pub(in crate::review) at: usize,
    /// GitHub's node id of the thread.
    pub(in crate::review) id: String,
    /// The cursor after its last comment read.
    pub(in crate::review) after: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawComment {
    author: Option<RawAuthor>,
    body: String,
    url: String,
    created_at: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawAuthor {
    login: String,
}

/// The review threads in `gh api graphql --paginate`'s pages, one JSON
/// value after another (or one, merged). GitHub's lines are 1-based; a
/// thread's become 0-based here. Also the threads whose comments have
/// another page.
pub(in crate::review) fn threads(json: &[u8]) -> Option<(Vec<ForgeThread>, Vec<MoreComments>)> {
    let mut threads = Vec::new();
    let mut more = Vec::new();
    for page in serde_json::Deserializer::from_slice(json).into_iter::<serde_json::Value>() {
        let page = page.ok()?;
        let nodes = page.pointer("/data/repository/pullRequest/reviewThreads/nodes")?;
        let raw: Vec<RawThread> = serde_json::from_value(nodes.clone()).ok()?;
        for raw in raw {
            let next = &raw.comments.page_info;
            if let (true, Some(after)) = (next.has_next_page, &next.end_cursor) {
                more.push(MoreComments {
                    at: threads.len(),
                    id: raw.id.clone(),
                    after: after.clone(),
                });
            }
            threads.push(thread(raw));
        }
    }
    Some((threads, more))
}

/// The comments in the pages of `gh api graphql --paginate` over one
/// thread's `node(id:)`.
pub(in crate::review) fn thread_comments(json: &[u8]) -> Option<Vec<ForgeComment>> {
    let mut comments = Vec::new();
    for page in serde_json::Deserializer::from_slice(json).into_iter::<serde_json::Value>() {
        let page = page.ok()?;
        let nodes = page.pointer("/data/node/comments/nodes")?;
        let raw: Vec<RawComment> = serde_json::from_value(nodes.clone()).ok()?;
        comments.extend(raw.into_iter().map(comment));
    }
    Some(comments)
}

fn comment(raw: RawComment) -> ForgeComment {
    ForgeComment {
        login: raw
            .author
            .map_or_else(|| "ghost".to_owned(), |author| author.login),
        body: raw.body,
        url: raw.url,
        at: millis(raw.created_at.as_deref()).unwrap_or_default(),
    }
}

fn thread(raw: RawThread) -> ForgeThread {
    ForgeThread {
        path: raw.path.and_then(|path| RepoPath::parse(&path).ok()),
        line: raw.line.and_then(|line| line.checked_sub(1)),
        original_line: raw.original_line.and_then(|line| line.checked_sub(1)),
        side: if raw.diff_side.as_deref() == Some("LEFT") {
            Side::Old
        } else {
            Side::New
        },
        resolved: raw.is_resolved,
        outdated: raw.is_outdated,
        comments: raw.comments.nodes.into_iter().map(comment).collect(),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawDeployment {
    statuses_url: String,
}

/// The newest deployment's statuses' path, from
/// `gh api repos/<o>/<n>/deployments?sha=…`, for `gh api`.
pub(in crate::review) fn deployment_statuses(json: &[u8]) -> Option<String> {
    let deployments: Vec<RawDeployment> = serde_json::from_slice(json).ok()?;
    let url = &deployments.first()?.statuses_url;
    let path = url.split_once("://").map_or(url.as_str(), |(_, rest)| {
        rest.split_once('/').map_or("", |(_, path)| path)
    });
    (!path.is_empty()).then(|| path.to_owned())
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawStatus {
    state: String,
    environment_url: Option<String>,
}

/// The link of the newest successful deployment status, if it has one.
pub(in crate::review) fn deployment_url(json: &[u8]) -> Option<String> {
    let statuses: Vec<RawStatus> = serde_json::from_slice(json).ok()?;
    statuses
        .into_iter()
        .find(|status| status.state == "success")
        .and_then(|status| status.environment_url)
        .filter(|url| !url.is_empty())
}

#[cfg(test)]
mod tests;
