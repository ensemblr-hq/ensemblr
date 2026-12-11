//! Why a review request failed: [`crate::Failure::Review`]'s codes, with
//! English only in `Display` (ADR 0115).

use ensemblr_core::review::pr::PrState;
use ensemblr_core::review::{CommentId, CommitId, ContentHash, TodoId};
use ensemblr_core::{PathProblem, RepoPath};
use serde::{Deserialize, Serialize};

/// The `git` command that failed, of those phase 10 runs. A read through
/// gix fails as `GitFailed { command: Read }`, and `fetch` and
/// `update-ref` as phase 4's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewGit {
    /// `git push`.
    Push,
    /// `git restore`, discarding.
    Restore,
    /// `git clean`, discarding.
    Clean,
    /// `git merge-tree`.
    MergeTree,
    /// `git merge --ff-only` in the root clone.
    MergeFfOnly,
}

/// The `gh` command that failed, of those phase 10 runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewGh {
    /// `gh pr view`.
    PrView,
    /// `gh pr checks`.
    PrChecks,
    /// `gh pr merge`.
    PrMerge,
    /// `gh pr ready`.
    PrReady,
    /// `gh pr edit --base`, retargeting it with its Workspace's Base branch.
    PrEdit,
    /// `gh issue close`.
    IssueClose,
    /// `gh api graphql`, the review threads.
    ApiGraphql,
    /// `gh api …/deployments`.
    ApiDeployments,
    /// `gh repo view`.
    RepoView,
}

/// The `glab` call that failed, of those phase 28 runs. Every one is a
/// `glab api` request; the name says what it was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewGlab {
    /// Reading the merge request, by branch or by number.
    MergeRequest,
    /// Reading its pipeline, jobs, bridges and statuses.
    Pipeline,
    /// Merging it.
    Merge,
    /// Taking it out of draft.
    Ready,
    /// Retargeting it.
    Edit,
    /// Closing an issue.
    IssueClose,
    /// Reading its discussions.
    Discussions,
    /// Reading its deployments.
    Deployments,
    /// Reading the project and its merge settings.
    Project,
    /// A cheap change probe.
    Probe,
}

/// Why the forge refused a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeRefusal {
    /// Branch protection or a ruleset.
    Policy,
    /// The user may not merge, or may not override.
    Permissions,
    /// The merge queue refused it.
    Queue,
    /// Something else; the daemon's log has `gh`'s words.
    Other,
}

/// Why the remote refused a push.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PushRejection {
    /// The remote has commits the branch hasn't.
    NonFastForward,
    /// A hook refused it.
    Hook,
    /// The credentials didn't work.
    Auth,
    /// The branch is protected.
    Protected,
    /// Something else; the daemon's log has git's words.
    Other,
}

/// Why a review request failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "review", rename_all = "snake_case")]
pub enum ReviewFailure {
    /// A path isn't one inside a worktree.
    #[error("invalid path: {problem}")]
    InvalidPath {
        /// Why.
        problem: PathProblem,
    },
    /// The path is a directory, or doesn't exist, where a file was asked.
    #[error("{path} is not a file")]
    NotAFile {
        /// The path.
        path: RepoPath,
    },
    /// The path is a file, or doesn't exist, where a directory was asked.
    #[error("{path} is not a directory")]
    NotADirectory {
        /// The path.
        path: RepoPath,
    },
    /// A file couldn't be read.
    #[error("couldn't read {path}")]
    FileUnreadable {
        /// The path, as given.
        path: String,
    },
    /// The daemon no longer holds that text, and the repository hasn't it:
    /// read the diff again.
    #[error("the text {hash} is gone")]
    TextGone {
        /// Its content.
        hash: ContentHash,
    },
    /// No such commit.
    #[error("no commit {commit}")]
    UnknownCommit {
        /// The commit.
        commit: CommitId,
    },
    /// No such comment in the Workspace.
    #[error("no comment {comment}")]
    UnknownComment {
        /// The comment.
        comment: CommentId,
    },
    /// No such todo in the Workspace.
    #[error("no todo {todo}")]
    UnknownTodo {
        /// The todo.
        todo: TodoId,
    },
    /// A comment, reply or todo is empty.
    #[error("it is empty")]
    EmptyBody,
    /// A comment, reply or todo is too long.
    #[error("it is longer than {max} characters")]
    BodyTooLong {
        /// The most.
        max: u32,
    },
    /// Too many comments at once.
    #[error("more than {max} comments at once")]
    TooManyComments {
        /// The most.
        max: u32,
    },
    /// The line isn't in the file.
    #[error("line {line} is past the end of a {lines}-line file")]
    LineOutOfRange {
        /// The line asked for, 0-based.
        line: u32,
        /// How many the file has.
        lines: u32,
    },
    /// The files changed since the discard was previewed: preview again.
    #[error("the files changed since the preview")]
    DiscardStale,
    /// The Workspace's Project has no forge. Named for GitHub, the wire's
    /// first forge.
    #[error("the remote isn't GitHub")]
    NotGithub,
    /// `gh` isn't signed in.
    #[error("gh isn't signed in")]
    GhNotAuthenticated,
    /// GitHub limited the rate.
    #[error("GitHub limited the rate")]
    GhRateLimited {
        /// When to come back, if GitHub said.
        retry_after_s: Option<u32>,
    },
    /// `glab` isn't installed or can't be started.
    #[error("glab is not available")]
    GlabUnavailable,
    /// `glab` isn't signed in to `host`.
    #[error("glab isn't signed in to {host}")]
    GlabNotAuthenticated {
        /// The GitLab host.
        #[serde(default)]
        host: String,
    },
    /// The GitLab host limited the rate.
    #[error("GitLab limited the rate")]
    GlabRateLimited {
        /// When to come back, if the host said.
        retry_after_s: Option<u32>,
    },
    /// A `glab` call failed.
    #[error("glab {command:?} failed with status {status:?}")]
    GlabFailed {
        /// Which.
        command: ReviewGlab,
        /// The HTTP status the server answered, or the exit status.
        status: Option<i32>,
    },
    /// The branch has no pull request.
    #[error("there is no pull request")]
    NoPullRequest,
    /// The pull request is a draft: mark it ready first.
    #[error("the pull request is a draft")]
    PullRequestIsDraft,
    /// The pull request isn't open.
    #[error("the pull request is {state:?}")]
    PullRequestNotOpen {
        /// Its state.
        state: PrState,
    },
    /// Its head moved since the preview: nothing was merged.
    #[error("the pull request's head moved from {expected} to {actual}")]
    HeadMoved {
        /// The head the preview showed.
        expected: CommitId,
        /// The head now.
        actual: CommitId,
    },
    /// Checks fail or still run, and the merge wasn't told to override.
    #[error("checks block the merge")]
    ChecksBlockMerge {
        /// The failing checks.
        failing: Vec<String>,
        /// How many still run.
        pending: u32,
    },
    /// The pull request conflicts with its base.
    #[error("the pull request conflicts with its base")]
    MergeConflicts,
    /// GitHub refused the merge.
    #[error("GitHub refused the merge ({reason:?})")]
    MergeRefused {
        /// Why.
        reason: MergeRefusal,
    },
    /// The branch has no upstream, and the settings don't set one.
    #[error("the branch has no upstream")]
    NoUpstream,
    /// The remote refused the push.
    #[error("the push was refused ({reason:?})")]
    PushRejected {
        /// Why.
        reason: PushRejection,
    },
    /// The branch has nothing the remote hasn't.
    #[error("nothing to push")]
    NothingToPush,
    /// A `git` command failed.
    #[error("git {command:?} failed with status {status:?}")]
    Git {
        /// Which.
        command: ReviewGit,
        /// Its exit status, if it exited.
        status: Option<i32>,
    },
    /// A `gh` command failed.
    #[error("gh {command:?} failed with status {status:?}")]
    Gh {
        /// Which.
        command: ReviewGh,
        /// Its exit status, if it exited.
        status: Option<i32>,
    },
}
