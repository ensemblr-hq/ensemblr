//! A pull request as `gh` or `glab` reports it, and the rules that read it: whether
//! its checks still run, its pill, when it is due a close-out, and how
//! often the daemon asks GitHub again (Builder B; guide 08 §Checks,
//! Ensemblr 0.2 ADR 0035). Times are milliseconds since the Unix epoch.
use std::fmt::Write as _;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::CommitId;
use super::anchor::Side;
use super::comment::Document;
use crate::forge::{self, Forge, ForgeRepo, parse_change_url};
use crate::{BranchName, RepoPath};

/// How long an empty check list still counts as checking after checks were
/// last seen on the pull request, and after a push.
pub const CHECKS_EXPECTED_MS: i64 = 3 * 60 * 1000;

/// How long a `mergeable: UNKNOWN` carries the last verdict for the same
/// head commit.
pub const CARRY_MERGEABLE_MS: i64 = 10 * 60 * 1000;

/// How often a pull request whose checks run is asked about again.
pub const FAST: Duration = Duration::from_secs(30);

/// How often any other open pull request, or a pushed branch with none
/// yet, is asked about again.
pub const SLOW: Duration = Duration::from_secs(120);

/// A Workspace's pull request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PrRef {
    /// Its number.
    pub number: u64,
    /// Its page.
    pub url: String,
    /// Its head branch.
    pub head: BranchName,
    /// The branch it merges into, as GitHub names it (`main`).
    pub base: BranchName,
}

impl PrRef {
    /// Returns whether this pull request's URL is the page of its number in
    /// `repo`, the way `repo`'s forge writes it.
    #[must_use]
    pub fn belongs_to(&self, repo: &ForgeRepo) -> bool {
        self.url
            .eq_ignore_ascii_case(&forge::change_url(repo, self.number))
    }
}

/// Where a pull request stands.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PrState {
    /// A draft.
    Draft,
    /// Open for review.
    Open,
    /// Merged.
    Merged {
        /// When.
        at: i64,
    },
    /// Closed without merging.
    Closed,
}

/// Where one check stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    /// It passed.
    Pass,
    /// It failed.
    Fail,
    /// It is queued or running.
    Pending,
    /// It was skipped.
    Skipped,
    /// It was cancelled.
    Cancelled,
    /// It failed and is allowed to fail (GitLab's `allow_failure`): shown
    /// as a warning, never as a failure.
    Warning,
    /// It waits for someone to start it (GitLab's manual jobs).
    Manual,
}

/// One check.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Check {
    /// Its name.
    pub name: String,
    /// Where it stands.
    pub state: CheckState,
    /// Whether branch protection requires it; `None` until the merge
    /// preview asks.
    pub required: Option<bool>,
    /// Its details page.
    pub link: Option<String>,
    /// Its group: the workflow on GitHub, the stage on GitLab.
    pub workflow: Option<String>,
}

/// Whether GitHub can merge it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mergeable {
    /// It can.
    Mergeable,
    /// It conflicts with its base.
    Conflicting,
    /// GitHub hasn't worked it out yet.
    #[default]
    Unknown,
}

/// GitHub's `mergeStateStatus`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeStateStatus {
    /// The head is behind the base.
    Behind,
    /// Blocked: a review or a required check is missing.
    Blocked,
    /// Mergeable and passing.
    Clean,
    /// It conflicts.
    Dirty,
    /// A draft.
    Draft,
    /// Mergeable, with passing commit status and pre-receive hooks.
    HasHooks,
    /// Not worked out yet.
    #[default]
    Unknown,
    /// Mergeable, with non-passing commit status: counts as checking.
    Unstable,
}

/// The review decision on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    /// Approved.
    Approved,
    /// Changes were requested.
    ChangesRequested,
    /// A review is required.
    ReviewRequired,
}

/// A pull request as the last refresh saw it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrSnapshot {
    /// Which.
    pub pr: PrRef,
    /// Where it stands.
    pub state: PrState,
    /// Its title.
    pub title: String,
    /// Its description.
    pub body: String,
    /// Its head commit.
    pub head: CommitId,
    /// Where it forked from its base (GitLab's `diff_refs.base_sha`); `None`
    /// on GitHub, where a merge that keeps the branch's commits leaves a merge
    /// commit to read it from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_commit: Option<CommitId>,
    /// Whether GitHub can merge it, carried over an `Unknown`
    /// ([`carry_mergeable`]).
    pub mergeable: Mergeable,
    /// GitHub's merge state.
    pub merge_state: MergeStateStatus,
    /// Its review decision.
    pub review_decision: Option<ReviewDecision>,
    /// Its checks.
    pub checks: Vec<Check>,
    /// How many comments and reviews it has, which says when its threads
    /// are worth reading again.
    pub comments: u32,
    /// When GitHub last changed it.
    pub updated_at: i64,
    /// Why GitLab can't merge it yet, or that it can (`detailed_merge_status`);
    /// `None` on GitHub and on a server too old to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge_detail: Option<MergeDetail>,
    /// Where its approvals stand on GitLab; `None` on GitHub, and when the
    /// forge doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approvals: Option<Approvals>,
}

/// Why a merge request can't merge yet, or that it can: GitLab's
/// `detailed_merge_status`, kept apart from [`MergeStateStatus`] so nothing
/// is lost in the mapping.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "status", content = "value", rename_all = "snake_case")]
pub enum MergeDetail {
    /// The source branch has to be rebased (`need_rebase`).
    NeedsRebase,
    /// It is a draft.
    Draft,
    /// Its pipeline runs.
    ChecksRunning,
    /// A pipeline has to pass first (`ci_must_pass`).
    ChecksMustPass,
    /// It needs approvals.
    NotApproved,
    /// A reviewer asked for changes.
    ChangesRequested,
    /// Discussions are unresolved.
    DiscussionsUnresolved,
    /// A merge policy or an external check blocks it.
    Policy,
    /// It conflicts with its target.
    Conflict,
    /// GitLab is still working it out.
    Checking,
    /// It can merge.
    Mergeable,
    /// A status this build doesn't know, as GitLab spelled it.
    Other(String),
}

/// Where a merge request's approvals stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Approvals {
    /// Whether it has all the approvals it needs.
    pub approved: bool,
    /// How many approvals are still missing; `None` when the server doesn't
    /// say, which shows as unknown.
    pub left: Option<u32>,
}

/// What every list shows of a Workspace's pull request (the design
/// language, §2.3). No pull request shows nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrPill {
    /// A draft: neutral.
    Draft,
    /// Open: neutral.
    Open,
    /// Its checks run: amber, as the PR band (ADR 0159).
    Checking,
    /// A check failed: Failed.
    Failing,
    /// GitHub says it conflicts with its base: Failed, as the PR band
    /// (ADR 0159).
    Conflicting,
    /// Ready to merge: green, as the PR band (ADR 0159).
    Ready,
    /// Merged: Finished.
    Merged,
    /// Closed.
    Closed,
}

/// A review comment on the forge, read-only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeComment {
    /// Its author's login: GitLab's username.
    pub login: String,
    /// What it says, Markdown.
    pub body: String,
    /// It, on GitHub.
    pub url: String,
    /// When.
    pub at: i64,
}

/// A review thread on the forge, read-only: shown in Checks, and inline when
/// its line can be placed (relocated from the pull request's head). A
/// GitLab discussion is one too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeThread {
    /// The file; `None` for a comment on the whole pull request.
    pub path: Option<RepoPath>,
    /// Its line at the head, 0-based.
    pub line: Option<u32>,
    /// Its line where it was written.
    pub original_line: Option<u32>,
    /// The side.
    pub side: Side,
    /// Whether it is resolved on GitHub.
    pub resolved: bool,
    /// Whether GitHub calls it outdated: not shown inline.
    pub outdated: bool,
    /// Its comments, oldest first.
    pub comments: Vec<ForgeComment>,
}

/// What the refresh timer knows of one Workspace ([`tier`]).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, each a yes or no"
)]
pub struct TierFacts {
    /// Its Project has a forge.
    pub forge: bool,
    /// Its branch has an upstream.
    pub upstream: bool,
    /// It is archived.
    pub archived: bool,
    /// Its pull request's state, if it has one.
    pub state: Option<PrState>,
    /// Its checks run ([`checking`]).
    pub checking: bool,
    /// GitHub hasn't worked out whether it can merge ([`unsettled`]).
    pub unsettled: bool,
    /// Its branch was pushed and the forge hasn't reported the pushed head
    /// yet ([`awaiting_push`]).
    pub awaiting_head: bool,
    /// When its branch was last pushed, as the remote-tracking ref moving
    /// showed it.
    pub pushed_at: Option<i64>,
    /// Now.
    pub now: i64,
}

/// The last mergeability verdict, for [`carry_mergeable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    /// The head it was for.
    pub head: CommitId,
    /// The verdict.
    pub mergeable: Mergeable,
    /// When it was seen.
    pub at: i64,
}

/// Whether `snapshot`'s checks still run: one is pending, the merge state
/// is `Unstable`, the list is empty within [`CHECKS_EXPECTED_MS`] of checks
/// last being seen on it (`last_checks_seen`), or the forge hasn't reported
/// the head that was just pushed (`awaiting_head`, [`awaiting_push`]). A
/// repository that never reported a check is never held back.
#[must_use]
pub fn checking(
    snapshot: &PrSnapshot,
    last_checks_seen: Option<i64>,
    awaiting_head: bool,
    now: i64,
) -> bool {
    if matches!(snapshot.state, PrState::Merged { .. } | PrState::Closed) {
        return false;
    }
    if awaiting_head {
        return true;
    }
    if snapshot.checks.is_empty() {
        return last_checks_seen.is_some_and(|seen| now - seen <= CHECKS_EXPECTED_MS);
    }
    snapshot.merge_state == MergeStateStatus::Unstable
        || snapshot
            .checks
            .iter()
            .any(|check| check.state == CheckState::Pending)
}

/// Whether the forge still shows the head from before a push: `snapshot` is
/// open or a draft and its head isn't `pushed_head`, the tip that was
/// pushed. `None` with nothing pushed. The previous head's checks are then
/// the previous run's (ADR 0241).
#[must_use]
pub fn awaiting_push(snapshot: &PrSnapshot, pushed_head: Option<CommitId>) -> bool {
    matches!(snapshot.state, PrState::Open | PrState::Draft)
        && pushed_head.is_some_and(|pushed| pushed != snapshot.head)
}

/// `next`'s mergeability: an `Unknown` carries `previous` for the same head
/// for at most [`CARRY_MERGEABLE_MS`].
#[must_use]
pub fn carry_mergeable(previous: Option<&Carried>, next: &PrSnapshot, now: i64) -> Mergeable {
    if next.mergeable != Mergeable::Unknown {
        return next.mergeable;
    }
    previous
        .filter(|carried| carried.head == next.head && now - carried.at <= CARRY_MERGEABLE_MS)
        .map_or(Mergeable::Unknown, |carried| carried.mergeable)
}

/// Whether `check` stands in a merge's way: it failed or was cancelled. A
/// [`CheckState::Warning`] and a [`CheckState::Manual`] don't.
#[must_use]
pub const fn failed(check: &Check) -> bool {
    matches!(check.state, CheckState::Fail | CheckState::Cancelled)
}

/// Whether GitHub hasn't yet worked out if `snapshot` can merge: it
/// answers `UNKNOWN` lazily, after a push or once its base moves, and
/// settles within seconds.
#[must_use]
pub fn unsettled(snapshot: &PrSnapshot) -> bool {
    snapshot.state == PrState::Open
        && (snapshot.mergeable == Mergeable::Unknown
            || snapshot.merge_state == MergeStateStatus::Unknown)
}

/// The pill `snapshot` shows; `None` with no pull request. While the forge
/// still shows the head from before a push (`awaiting_head`) an open pull
/// request is Checking, whatever the previous head's checks said. Conflicts
/// come before failing checks, as the PR band's tone puts them.
#[must_use]
pub fn pill(snapshot: Option<&PrSnapshot>, checking: bool, awaiting_head: bool) -> Option<PrPill> {
    let snapshot = snapshot?;
    Some(match snapshot.state {
        PrState::Merged { .. } => PrPill::Merged,
        PrState::Closed => PrPill::Closed,
        PrState::Draft => PrPill::Draft,
        PrState::Open if awaiting_head => PrPill::Checking,
        PrState::Open
            if snapshot.mergeable == Mergeable::Conflicting
                || snapshot.merge_state == MergeStateStatus::Dirty =>
        {
            PrPill::Conflicting
        }
        PrState::Open if snapshot.checks.iter().any(failed) => PrPill::Failing,
        PrState::Open if checking => PrPill::Checking,
        PrState::Open
            if snapshot.mergeable == Mergeable::Mergeable
                && matches!(
                    snapshot.merge_state,
                    MergeStateStatus::Clean | MergeStateStatus::HasHooks
                ) =>
        {
            PrPill::Ready
        }
        PrState::Open => PrPill::Open,
    })
}

/// Whether seeing `observed` closes a pull request out, given the state
/// the log recorded for it last. A first-ever sight of a merged one closes
/// nothing out (a fresh install must not close out old work); one recorded
/// open and now merged does, after any downtime.
#[must_use]
pub const fn close_out_due(recorded: Option<&PrState>, observed: &PrState) -> bool {
    matches!(observed, PrState::Merged { .. })
        && matches!(recorded, Some(PrState::Open | PrState::Draft))
}

/// How long until the daemon asks GitHub about a Workspace again: [`FAST`]
/// while its checks run, while GitHub hasn't worked out whether it can
/// merge ([`unsettled`]), or within [`CHECKS_EXPECTED_MS`] of a push, [`SLOW`]
/// for an open or draft pull request and for a pushed branch with none
/// yet, and `None`, no timer at all, for a branch with no upstream, a
/// merged or closed pull request, an archived Workspace or a remote that
/// has no forge.
#[must_use]
pub fn tier(facts: &TierFacts) -> Option<Duration> {
    if !facts.forge || facts.archived || !facts.upstream {
        return None;
    }
    if matches!(facts.state, Some(PrState::Merged { .. } | PrState::Closed)) {
        return None;
    }
    let pushed_lately = facts
        .pushed_at
        .is_some_and(|pushed| facts.now - pushed <= CHECKS_EXPECTED_MS);
    Some(
        if facts.checking || facts.unsettled || facts.awaiting_head || pushed_lately {
            FAST
        } else {
            SLOW
        },
    )
}

/// `thread` as a document for a chat, as
/// [`super::comment::thread_document`] writes Ensemblr's own.
///
/// The forge is read off the first comment's page, so a merge request's
/// discussion is named for GitLab; a thread with no comment reads as
/// GitHub's.
///
/// Returns the document: its place, status, link and every comment.
#[must_use]
pub fn github_thread_document(thread: &ForgeThread) -> Document {
    let forge = thread
        .comments
        .first()
        .and_then(|first| parse_change_url(&first.url))
        .map_or(Forge::Github, |page| page.forge);
    let (slug, change) = match forge {
        Forge::Github => ("github", "pull request"),
        Forge::Gitlab => ("gitlab", "merge request"),
    };
    let host = forge.name();
    let line = thread.line.or(thread.original_line).map(|line| line + 1);
    let place = match (&thread.path, line) {
        (Some(path), Some(line)) => format!("`{path}:{line}`"),
        (Some(path), None) => format!("`{path}`"),
        (None, _) => format!("the {change}"),
    };
    let status = match (thread.resolved, thread.outdated) {
        (true, _) => format!("resolved on {host}"),
        (false, true) => format!("unresolved, outdated on {host}"),
        (false, false) => "unresolved".to_owned(),
    };
    let mut markdown = format!("# {host} review thread on {place}\n\n- Status: {status}\n");
    if let Some(first) = thread.comments.first() {
        let _infallible = writeln!(markdown, "- Link: {}", first.url);
    }
    for comment in &thread.comments {
        let _infallible = write!(markdown, "\n## @{}\n\n", comment.login);
        markdown.push_str(comment.body.trim_end());
        markdown.push('\n');
    }
    let name = thread
        .path
        .as_ref()
        .map_or_else(|| change.replace(' ', "-"), |path| path.file_name().to_owned());
    let number = thread
        .comments
        .first()
        .and_then(|comment| comment.url.rsplit(|c: char| !c.is_ascii_digit()).next())
        .filter(|digits| !digits.is_empty())
        .unwrap_or("thread");
    let file_name = match line {
        Some(line) => format!("{slug}-{name}-L{line}-{number}.md"),
        None => format!("{slug}-{name}-{number}.md"),
    };
    Document {
        file_name,
        markdown,
    }
}

#[cfg(test)]
mod tests;
