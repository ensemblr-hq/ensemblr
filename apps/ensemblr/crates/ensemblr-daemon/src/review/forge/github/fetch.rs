//! The `gh` commands the pull request's side runs, through `review::run`,
//! and what their failures mean. `gh` speaks only English, so its error
//! output is read for the few cases that have a code of their own.

use std::path::Path;

use ensemblr_core::BranchName;
use ensemblr_core::forge::ForgeRepo;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::pr::{Check, ForgeComment, ForgeThread, PrSnapshot, PrState};
use ensemblr_protocol::{Failure, ReviewFailure, ReviewGh};

use super::parse;
use crate::config::Config;
use crate::git::read;
use crate::review::forge::store::Repo;
use crate::review::run::{self, Ran};

/// The fields `pr view` asks for.
const PR_FIELDS: &str = "number,url,state,isDraft,title,body,headRefName,headRefOid,baseRefName,\
                         mergeable,mergeStateStatus,reviewDecision,comments,reviews,updatedAt,\
                         mergedAt,closedAt,isCrossRepository";

/// The fields `pr checks` asks for.
const CHECK_FIELDS: &str = "name,state,bucket,link,workflow";

/// `pr checks`' exit status while checks are pending.
const CHECKS_PENDING: i32 = 8;

/// What `pr checks` says, exiting 1, when it has no checks to list:
/// none at all, or none required on a branch nothing protects.
const NO_CHECKS: [&str; 2] = ["no checks reported", "no required checks reported"];

/// The review threads, a page at a time. `gh --paginate` follows the
/// first `pageInfo` its answer holds, and GitHub answers fields in the
/// order asked, so the threads' own comes before their comments'.
const THREADS_QUERY: &str =
    "query($owner: String!, $name: String!, $number: Int!, $endCursor: String) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      reviewThreads(first: 50, after: $endCursor) {
        pageInfo { hasNextPage endCursor }
        nodes {
          id isResolved isOutdated path line originalLine diffSide
          comments(first: 50) {
            pageInfo { hasNextPage endCursor }
            nodes { author { login } body url createdAt }
          }
        }
      }
    }
  }
}";

/// A thread's comments past the page [`THREADS_QUERY`] gave it.
const THREAD_COMMENTS_QUERY: &str = "query($id: ID!, $endCursor: String) {
  node(id: $id) {
    ... on PullRequestReviewThread {
      comments(first: 100, after: $endCursor) {
        pageInfo { hasNextPage endCursor }
        nodes { author { login } body url createdAt }
      }
    }
  }
}";

/// What `gh` says when the repository isn't on GitHub.
const NOT_GITHUB: [&str; 3] = [
    "none of the git remotes configured for this repository point to a known github host",
    "no git remotes found",
    "not a git repository",
];

/// What `gh` says when it isn't signed in.
const NOT_SIGNED_IN: [&str; 3] = ["gh auth login", "not logged in", "bad credentials"];

/// The failure `ran`, a `command` that failed, means.
pub(in crate::review) fn failure(ran: &Ran, command: ReviewGh) -> Failure {
    let said = ran.stderr.to_lowercase();
    tracing::warn!(?command, status = ?ran.status, stderr = %ran.stderr.trim(), "gh failed");
    // gh's "not GitHub" hint names `gh auth login` too, so it comes first.
    let failure = if NOT_GITHUB.iter().any(|phrase| said.contains(phrase)) {
        ReviewFailure::NotGithub
    } else if NOT_SIGNED_IN.iter().any(|phrase| said.contains(phrase)) {
        ReviewFailure::GhNotAuthenticated
    } else if said.contains("rate limit") {
        ReviewFailure::GhRateLimited {
            retry_after_s: retry_after(&said),
        }
    } else {
        ReviewFailure::Gh {
            command,
            status: ran.status,
        }
    };
    Failure::Review(failure)
}

/// The seconds after "retry after" or "retry-after:", if gh printed them.
fn retry_after(said: &str) -> Option<u32> {
    let (_, rest) = said
        .split_once("retry-after:")
        .or_else(|| said.split_once("retry after"))?;
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// What `command` printed, if it exited 0.
fn output(ran: Ran, command: ReviewGh) -> Result<Vec<u8>, Failure> {
    if ran.succeeded() {
        Ok(ran.stdout)
    } else {
        Err(failure(&ran, command))
    }
}

/// `parsed`, or the failure of a `command` whose output didn't read.
fn read<T>(parsed: Option<T>, command: ReviewGh) -> Result<T, Failure> {
    parsed.ok_or_else(|| {
        tracing::warn!(
            ?command,
            "gh printed something that isn't what was asked for"
        );
        Failure::Review(ReviewFailure::Gh {
            command,
            status: Some(0),
        })
    })
}

/// Reads GitHub repository metadata using the GitHub CLI from `config`.
/// Targets `forge` on its own host (github.com or an Enterprise server), or
/// uses the checkout default at `root` when none is named; the repository
/// returned keeps the host gh reports.
///
/// # Errors
///
/// Returns the GitHub CLI failure or a failure to parse its output.
pub(in crate::review) async fn repo_view(
    config: &Config,
    root: &Path,
    forge: Option<&ForgeRepo>,
) -> Result<Repo, Failure> {
    let repository = forge.map(ForgeRepo::host_path);
    let fields = "nameWithOwner,url,squashMergeAllowed,mergeCommitAllowed,rebaseMergeAllowed";
    let args = ["repo", "view"]
        .into_iter()
        .chain(repository.as_deref())
        .chain(["--json", fields]);
    let ran = run::gh(config, Some(root), args, ReviewGh::RepoView).await?;
    let json = output(ran, ReviewGh::RepoView)?;
    read(parse::repo(&json), ReviewGh::RepoView)
}

/// Reads `branch`'s pull request for `repo` using the GitHub CLI from `config`
/// in `dir`. Returns `None` when the branch has no matching pull request.
///
/// `gh pr view <branch>` matches the head branch's name alone, in any state,
/// so a fork's pull request, or one of an older branch of the same name,
/// isn't this Workspace's.
///
/// A numeric branch can make GitHub CLI return a pull request by number,
/// so the returned head must match.
///
/// # Errors
///
/// Returns the GitHub CLI failure or a failure to parse its output.
pub(in crate::review) async fn pr_view(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    branch: &BranchName,
) -> Result<Option<PrSnapshot>, Failure> {
    let slug = repo.target();
    let args = [
        "pr",
        "view",
        branch.as_str(),
        "--repo",
        &slug,
        "--json",
        PR_FIELDS,
    ];
    let ran = run::gh(config, Some(dir), args, ReviewGh::PrView).await?;
    if !ran.succeeded() && ran.stderr.contains("no pull requests found") {
        return Ok(None);
    }
    let json = output(ran, ReviewGh::PrView)?;
    if parse::is_cross_repository(&json) {
        return Ok(None);
    }
    let snapshot = read(parse::pull_request(&json), ReviewGh::PrView)?;
    if snapshot.pr.head != *branch {
        return Ok(None);
    }
    if matches!(snapshot.state, PrState::Merged { .. } | PrState::Closed)
        && !in_history(dir, branch, snapshot.head).await
    {
        return Ok(None);
    }
    Ok(Some(snapshot))
}

/// Whether finished request `head` belongs to Owned `branch` in checkout `dir`.
/// Missing commits or an unreadable branch cannot establish that history.
async fn in_history(dir: &Path, branch: &BranchName, head: CommitId) -> bool {
    let dir = dir.to_owned();
    let branch = format!("refs/heads/{branch}");
    tokio::task::spawn_blocking(move || {
        let Ok(theirs) = gix::ObjectId::from_hex(head.to_string().as_bytes()) else {
            return false;
        };
        let Ok(repo) = read::open(&dir) else {
            return false;
        };
        let Ok(ours) = read::resolve(&repo, &branch) else {
            return false;
        };
        matches!(read::merge_base(&repo, theirs, ours), Ok(Some(base)) if base == theirs)
    })
    .await
    .unwrap_or(false)
}

/// Pull request `number`'s checks; only the ones branch protection
/// requires with `required`. Pending checks are not a failure.
pub(in crate::review) async fn pr_checks(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    number: u64,
    required: bool,
) -> Result<Vec<Check>, Failure> {
    let (number, slug) = (number.to_string(), repo.target());
    let mut args = vec![
        "pr",
        "checks",
        &number,
        "--repo",
        &slug,
        "--json",
        CHECK_FIELDS,
    ];
    if required {
        args.push("--required");
    }
    let ran = run::gh(config, Some(dir), args, ReviewGh::PrChecks).await?;
    if ran.status == Some(CHECKS_PENDING) {
        return read(
            parse::checks(&ran.stdout, required.then_some(true)),
            ReviewGh::PrChecks,
        );
    }
    if !ran.succeeded() && NO_CHECKS.iter().any(|said| ran.stderr.contains(said)) {
        return Ok(Vec::new());
    }
    let json = output(ran, ReviewGh::PrChecks)?;
    read(
        parse::checks(&json, required.then_some(true)),
        ReviewGh::PrChecks,
    )
}

/// Pull request `number`'s review threads.
pub(in crate::review) async fn threads(
    config: &Config,
    repo: &Repo,
    number: u64,
) -> Result<Vec<ForgeThread>, Failure> {
    let query = format!("query={THREADS_QUERY}");
    let (owner, name, number) = (
        format!("owner={}", repo.owner()),
        format!("name={}", repo.name()),
        format!("number={number}"),
    );
    let args = [
        "api",
        "graphql",
        "--hostname",
        &repo.forge.host,
        "--paginate",
        "-f",
        &query,
        "-f",
        &owner,
        "-f",
        &name,
        "-F",
        &number,
    ];
    let ran = run::gh(config, None, args, ReviewGh::ApiGraphql).await?;
    let json = output(ran, ReviewGh::ApiGraphql)?;
    let (mut threads, more) = read(parse::threads(&json), ReviewGh::ApiGraphql)?;
    for rest in more {
        let comments = thread_comments(config, &repo.forge.host, &rest).await?;
        if let Some(thread) = threads.get_mut(rest.at) {
            thread.comments.extend(comments);
        }
    }
    Ok(threads)
}

/// The comments of `rest`'s thread after its first page, every page of
/// them.
async fn thread_comments(
    config: &Config,
    host: &str,
    rest: &parse::MoreComments,
) -> Result<Vec<ForgeComment>, Failure> {
    let query = format!("query={THREAD_COMMENTS_QUERY}");
    let (id, after) = (
        format!("id={}", rest.id),
        format!("endCursor={}", rest.after),
    );
    let args = [
        "api",
        "graphql",
        "--hostname",
        host,
        "--paginate",
        "-f",
        &query,
        "-f",
        &id,
        "-f",
        &after,
    ];
    let ran = run::gh(config, None, args, ReviewGh::ApiGraphql).await?;
    let json = output(ran, ReviewGh::ApiGraphql)?;
    read(parse::thread_comments(&json), ReviewGh::ApiGraphql)
}

/// The deployment preview's link for `head`, if one succeeded.
pub(in crate::review) async fn deployment(
    config: &Config,
    repo: &Repo,
    head: CommitId,
) -> Result<Option<String>, Failure> {
    let path = format!(
        "repos/{}/{}/deployments?sha={head}&per_page=5",
        repo.owner(),
        repo.name()
    );
    let host = repo.forge.host.as_str();
    let args = ["api", "--hostname", host, &path];
    let ran = run::gh(config, None, args, ReviewGh::ApiDeployments).await?;
    let json = output(ran, ReviewGh::ApiDeployments)?;
    let Some(statuses) = parse::deployment_statuses(&json) else {
        return Ok(None);
    };
    let path = format!("{statuses}?per_page=5");
    let args = ["api", "--hostname", host, &path];
    let ran = run::gh(config, None, args, ReviewGh::ApiDeployments).await?;
    let json = output(ran, ReviewGh::ApiDeployments)?;
    Ok(parse::deployment_url(&json))
}

/// `gh pr merge <number>`, insisting on `head`; with `admin`, past what
/// branch protection asks. How it ended is the caller's to read.
pub(in crate::review) async fn pr_merge(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    (number, head): (u64, CommitId),
    method: MergeMethod,
    admin: bool,
) -> Result<Ran, Failure> {
    let (number, slug, head) = (number.to_string(), repo.target(), head.to_string());
    let method = match method {
        MergeMethod::Squash => "--squash",
        MergeMethod::Merge => "--merge",
        MergeMethod::Rebase => "--rebase",
    };
    let mut args = vec![
        "pr",
        "merge",
        &number,
        "--repo",
        &slug,
        method,
        "--match-head-commit",
        &head,
    ];
    if admin {
        args.push("--admin");
    }
    run::gh(config, Some(dir), args, ReviewGh::PrMerge).await
}

/// `gh pr ready <number>`.
pub(in crate::review) async fn pr_ready(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    number: u64,
) -> Result<(), Failure> {
    let (number, slug) = (number.to_string(), repo.target());
    let args = ["pr", "ready", &number, "--repo", &slug];
    let ran = run::gh(config, Some(dir), args, ReviewGh::PrReady).await?;
    output(ran, ReviewGh::PrReady).map(|_| ())
}

/// `gh pr edit <number> --base <base>`, `base` as GitHub names it (`main`).
pub(in crate::review) async fn pr_edit_base(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    number: u64,
    base: &str,
) -> Result<(), Failure> {
    let (number, slug) = (number.to_string(), repo.target());
    let args = ["pr", "edit", &number, "--repo", &slug, "--base", base];
    let ran = run::gh(config, Some(dir), args, ReviewGh::PrEdit).await?;
    output(ran, ReviewGh::PrEdit).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::Repo;
    use super::{failure, retry_after};
    use crate::config::Config;
    use crate::review::run::Ran;
    use ensemblr_core::paths::Places;
    use ensemblr_protocol::{Failure, ReviewFailure, ReviewGh};

    fn failed(stderr: &str) -> Failure {
        let ran = Ran {
            status: Some(1),
            stdout: Vec::new(),
            stderr: stderr.to_owned(),
        };
        failure(&ran, ReviewGh::PrView)
    }

    #[test]
    fn gh_s_error_output_says_which_failure_it_is() {
        assert_eq!(
            failed("To get started with GitHub CLI, please run:  gh auth login\n"),
            Failure::Review(ReviewFailure::GhNotAuthenticated)
        );
        assert_eq!(
            failed("GraphQL: API rate limit exceeded for user ID 1. Retry after 37 seconds."),
            Failure::Review(ReviewFailure::GhRateLimited {
                retry_after_s: Some(37)
            })
        );
        assert_eq!(
            failed(
                "none of the git remotes configured for this repository point to a known GitHub host. To tell gh about a new GitHub host, please use `gh auth login`"
            ),
            Failure::Review(ReviewFailure::NotGithub)
        );
        assert_eq!(
            failed("no git remotes found"),
            Failure::Review(ReviewFailure::NotGithub)
        );
        assert_eq!(
            failed("HTTP 502: Bad Gateway"),
            Failure::Review(ReviewFailure::Gh {
                command: ReviewGh::PrView,
                status: Some(1)
            })
        );
    }

    /// A `gh` with one pull request of two threads, the second with 52
    /// comments: 50 on the threads' page, the rest on two pages of its
    /// node, given only from the cursor its first page ended at.
    const PAGED_GH: &str = r#"#!/bin/sh
case "$*" in
*"id=PRRT_b"*"endCursor=QzUw"*)
    printf '%s' '{"data":{"node":{"comments":{"pageInfo":{"hasNextPage":true,"endCursor":"QzUx"},"nodes":[{"body":"51"}]}}}}'
    printf '%s' '{"data":{"node":{"comments":{"pageInfo":{"hasNextPage":false,"endCursor":"QzUy"},"nodes":[{"body":"52"}]}}}}'
    ;;
*"number=7"*)
    printf '%s' '{"data":{"repository":{"pullRequest":{"reviewThreads":{"pageInfo":{"hasNextPage":false,"endCursor":"VDI"},"nodes":[{"id":"PRRT_a","comments":{"pageInfo":{"hasNextPage":false,"endCursor":"QzE"},"nodes":[{"body":"a"}]}},{"id":"PRRT_b","comments":{"pageInfo":{"hasNextPage":true,"endCursor":"QzUw"},"nodes":[{"body":"50"}]}}]}}}}}'
    ;;
*) exit 1 ;;
esac
"#;

    #[tokio::test]
    async fn a_threads_comments_past_its_first_page_are_fetched_too() {
        use std::os::unix::fs::PermissionsExt as _;

        let temp = tempfile::tempdir().unwrap();
        let gh = temp.path().join("gh");
        std::fs::write(&gh, PAGED_GH).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let config = Config {
            gh,
            ..Config::new(Places::under(&temp.path().join("dirs"))).without_file_watching()
        };
        let repo = Repo::github("octocat/demo", Vec::new());

        let threads = super::threads(&config, &repo, 7).await.unwrap();

        let bodies = |at: usize| {
            threads[at]
                .comments
                .iter()
                .map(|comment| comment.body.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(bodies(0), ["a"]);
        assert_eq!(bodies(1), ["50", "51", "52"]);
    }

    #[test]
    fn a_retry_after_is_read_when_gh_prints_one() {
        assert_eq!(retry_after("retry-after: 60"), Some(60));
        assert_eq!(
            retry_after("you have exceeded a secondary rate limit"),
            None
        );
    }
}
