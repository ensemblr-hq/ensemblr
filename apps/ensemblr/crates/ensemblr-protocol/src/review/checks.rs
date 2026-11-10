//! What the comments, the todos and the Checks tab read (Builder B's side
//! of the daemon answers them).

use ensemblr_core::RepoPath;
use ensemblr_core::review::anchor::{Placement, Side};
use ensemblr_core::review::comment::Comment;
use ensemblr_core::review::pr::{GithubThread, PrPill, PrSnapshot};
use ensemblr_core::review::todo::Todo;
use ensemblr_core::review::{CommentId, DiffSource};
use serde::{Deserialize, Serialize};

use super::changes::ConflictList;

/// A comment to write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewComment {
    /// Its file.
    pub path: RepoPath,
    /// Its line, 0-based; `None` for the whole file.
    pub line: Option<u32>,
    /// Its side.
    #[serde(default)]
    pub side: Side,
    /// What it says, 1 to 4,000 characters.
    pub body: String,
}

/// A comment, and where it sits now on this Machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentView {
    /// The comment.
    pub comment: Comment,
    /// Where it sits.
    pub placement: Placement,
}

/// Why GitHub couldn't be asked: the panel says so with the time, and never
/// shows stale green.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum RefreshProblem {
    /// `gh` isn't installed or can't be started.
    GhUnavailable,
    /// `gh` isn't signed in.
    GhNotAuthenticated,
    /// GitHub limited the rate; it says when to come back, if it did.
    GhRateLimited {
        /// After how many seconds.
        retry_after_s: Option<u32>,
    },
    /// A `gh` command failed otherwise; the daemon's log says why.
    GhFailed,
}

/// A refresh that failed, and since when the last good one is all there
/// is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshFailure {
    /// Why.
    pub problem: RefreshProblem,
    /// Since when, in milliseconds since the Unix epoch.
    pub since: i64,
}

/// The pull request's GitHub threads, a cache of this Machine's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GithubThreads {
    /// The threads.
    pub threads: Vec<GithubThread>,
    /// When they were read.
    pub fetched_at: Option<i64>,
    /// Why the last read failed, if it did.
    pub failure: Option<RefreshFailure>,
}

/// A Workspace's comments and todos.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewView {
    /// Ensemblr's comments, unresolved first, then oldest first.
    pub comments: Vec<CommentView>,
    /// GitHub's, read-only.
    pub github: GithubThreads,
    /// The todos, in order.
    pub todos: Vec<Todo>,
}

/// What to write out as documents for a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "selection", rename_all = "snake_case")]
pub enum DocumentSelection {
    /// These comments' threads.
    Comments {
        /// The comments.
        comments: Vec<CommentId>,
    },
    /// GitHub threads, each named by its first comment's link.
    Github {
        /// The links.
        urls: Vec<String>,
    },
    /// Every unresolved thread, Ensemblr's and GitHub's, at most 10.
    AllUnresolved,
    /// One file's diff, as patch text.
    Diff {
        /// The source.
        source: DiffSource,
        /// The file.
        path: RepoPath,
    },
}

/// The branch against its upstream and base.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitStatusView {
    /// Files with uncommitted changes.
    pub uncommitted: u32,
    /// Commits not pushed; 0 without an upstream.
    pub unpushed: u32,
    /// The upstream, `origin/<branch>`, if it has one.
    pub upstream: Option<String>,
    /// Commits ahead of the base.
    pub ahead: u32,
    /// Commits behind it.
    pub behind: u32,
    /// The worktree's `HEAD`, which says whether there is work past a
    /// merged pull request's head; `None` when it couldn't be read.
    #[serde(default)]
    pub head: Option<ensemblr_core::review::CommitId>,
}

/// Everything the Checks tab shows but the comments and todos.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChecksView {
    /// The Workspace's remote is GitHub.
    pub github: bool,
    /// Its pull request, as the last good refresh saw it.
    pub pr: Option<PrSnapshot>,
    /// Its pill; the Workspace's summary carries the same.
    pub pill: Option<PrPill>,
    /// Its checks still run.
    pub checking: bool,
    /// The branch.
    pub git: GitStatusView,
    /// Its conflicts.
    pub conflicts: ConflictList,
    /// The deployment preview's link, when one exists.
    pub deployment: Option<String>,
    /// When GitHub was last asked successfully.
    pub fetched_at: Option<i64>,
    /// Why the last refresh failed, if it did.
    pub failure: Option<RefreshFailure>,
}
