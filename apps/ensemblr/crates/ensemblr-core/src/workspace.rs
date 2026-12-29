//! A Workspace: one stream of work on a Project, in a git worktree with its
//! own branch.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::branch::{BaseBranch, BranchName};
use crate::id::{EnvironmentId, MoveId, ProjectId, SessionId, WorkspaceId, WorktreeId};
use crate::integrations::{KaneoIssueRef, LinearIssueRef};
use crate::name::NameProblem;
use crate::permission::PermissionMode;
use crate::review::CommitId;
use crate::review::merge::LinkedIssue;
use crate::session::SessionRecord;
use crate::worktree::{ChildWorktree, WorktreeState};

/// The longest [`WorkspaceName`], in characters.
pub const WORKSPACE_NAME_MAX: usize = 64;

/// A Workspace's display name: letters, digits and combining marks of any
/// script, spaces, `.`, `_`, `-` and apostrophes, in Unicode's composed
/// form (NFC), not starting with a dot, at most [`WORKSPACE_NAME_MAX`]
/// characters long (Ensemblr 0.2 ADR 0043 §8, widened by ADR 0233).
/// [`crate::naming::display_name`] turns any label into one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct WorkspaceName(String);

/// The rule of [`WorkspaceName`], which a Child worktree's name follows too
/// through [`WorkspaceName::new`].
///
/// # Errors
///
/// The [`NameProblem`] `name` breaks.
fn check_name(name: &str) -> Result<(), NameProblem> {
    if name.trim().is_empty() {
        return Err(NameProblem::Empty);
    }
    if name.chars().count() > WORKSPACE_NAME_MAX {
        return Err(NameProblem::TooLong);
    }
    if name.starts_with('.') {
        return Err(NameProblem::LeadingDot);
    }
    let allowed = |c: char| {
        c.is_alphanumeric()
            || is_combining_mark(c)
            || matches!(c, ' ' | '.' | '_' | '-' | '\'' | '\u{2019}')
    };
    if !name.chars().all(allowed) {
        return Err(NameProblem::Disallowed);
    }
    Ok(())
}

impl WorkspaceName {
    /// `name` in Unicode's composed form (NFC), if it follows the rule
    /// above, so `é` typed as `e` and a combining accent is the same name.
    ///
    /// # Errors
    ///
    /// The [`NameProblem`] it breaks.
    pub fn new(name: impl Into<String>) -> Result<Self, NameProblem> {
        let name: String = name.into().nfc().collect();
        check_name(&name)?;
        Ok(Self(name))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for WorkspaceName {
    type Error = NameProblem;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<WorkspaceName> for String {
    fn from(name: WorkspaceName) -> Self {
        name.0
    }
}

impl fmt::Display for WorkspaceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A column of the Board. A new Workspace starts In progress.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum BoardColumn {
    /// Not started.
    Backlog,
    /// Being worked on.
    #[default]
    InProgress,
    /// Waiting for review.
    InReview,
    /// Finished.
    Done,
    /// Given up.
    Canceled,
}

/// Whether a Workspace cut its Owned branch or adopted an existing one. It
/// never deletes or renames a branch it didn't cut (ADR 0043 R3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ownership {
    /// Created fresh for this Workspace.
    Cut,
    /// It existed before.
    Adopted,
}

/// The tracker an issue comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Tracker {
    /// A GitHub issue of the Project's repository.
    Github {
        /// Its number.
        number: u64,
        /// Its node id; absent on a source written before ids (ADR 0271).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// A GitLab issue of the Project's repository.
    Gitlab {
        /// Its project-scoped number (`iid`).
        iid: u64,
        /// Its global id; absent on a source written before ids (ADR 0271).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// A Linear issue (phase 14). It names the organization, never a
    /// Machine's account: each Machine finds its own (ADR 0113). Boxed, so
    /// every `Source` stays small.
    Linear(Box<LinearIssueRef>),
    /// A Kaneo issue, naming its organization rather than a local account.
    Kaneo(Box<KaneoIssueRef>),
    /// A link to an issue elsewhere.
    Other,
}

/// Where another repository's pull request stood when a Workspace was made
/// from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkHead {
    /// `owner/name`; `None` when the repository is gone or can't be read.
    pub repository: Option<String>,
    /// The commit the branch was cut at.
    pub commit: CommitId,
}

/// What a Workspace was created from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// Something new, cut from the Project's `branch_from` or its default
    /// branch.
    DefaultBranch,
    /// An existing branch: adopted, or with `duplicate` a new branch cut
    /// from its tip. The default branch always cuts (ADR 0043 R5).
    Branch {
        /// The branch.
        name: BranchName,
        /// Whether a new branch was cut from its tip instead.
        duplicate: bool,
    },
    /// A pull or merge request: the Workspace adopted its head branch, or,
    /// for one from another repository, cut a branch of its own.
    PullRequest {
        /// Its number.
        number: u64,
        /// Its link.
        url: String,
        /// Its title.
        title: String,
        /// Its head branch.
        head: BranchName,
        /// Where it came from when that isn't the Project's own repository.
        /// The Workspace cut its branch at that commit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<ForkHead>,
    },
    /// An issue, for which the Workspace cut a branch.
    Issue {
        /// Its title.
        title: String,
        /// Its link.
        url: String,
        /// Where it is tracked.
        tracker: Tracker,
    },
}

/// Where a Workspace's name stands (Ensemblr 0.2 ADR 0050). A cut
/// Workspace starts on a generated placeholder; a user rename sets all
/// three to false, and nothing renames it automatically again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameState {
    /// It still carries the generated placeholder.
    pub placeholder: bool,
    /// It carries a name guessed from the first prompt, with no model
    /// involved.
    pub provisional: bool,
    /// An agent named it.
    pub named: bool,
}

/// Whether a Workspace's worktree is there, or archived.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lifecycle {
    /// It has a worktree.
    #[default]
    Live,
    /// Its worktree was removed and its work kept (§1.6 of the phase plan).
    Archived,
}

/// A Workspace as every Machine knows it. Its path, port and setup marker
/// are local to this Machine, never in the log (ADR 0113).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    /// Its id.
    pub id: WorkspaceId,
    /// The Project it belongs to.
    pub project: ProjectId,
    /// Its name.
    pub name: WorkspaceName,
    /// Where its name stands.
    pub naming: NameState,
    /// Its Owned branch.
    pub branch: BranchName,
    /// Whether it cut that branch or adopted it.
    pub ownership: Ownership,
    /// The branch it merges into, if one is known. It means the merge
    /// target and nothing else (ADR 0043 R1).
    pub base: Option<BaseBranch>,
    /// What it was created from.
    pub source: Source,
    /// The issues of the batch a pickup made it for (ADR 0281). Only pickup
    /// reads them: to everything else the Workspace is linked to no issue.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub issues: Vec<LinkedIssue>,
    /// The pickup that created it, even when no Session started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pickup: Option<crate::AutomationName>,
    /// Its Board column.
    pub column: BoardColumn,
    /// Its place in that column ([`crate::board`]); empty until it is
    /// moved.
    pub rank: String,
    /// Whether it is pinned.
    pub pinned: bool,
    /// Whether bulk deletion is refused while archived.
    #[serde(default)]
    pub locked: bool,
    /// Whether it is live or archived.
    pub lifecycle: Lifecycle,
    /// Its Sessions, by id.
    pub sessions: BTreeMap<SessionId, SessionRecord>,
    /// Its own Permission mode; `None` takes config.json's
    /// ([`crate::permission::effective_mode`]).
    pub permission_mode: Option<PermissionMode>,
    /// Where it went, while this copy is archived after a Move; cleared by
    /// `Restored` and by `Arrived` (ADR 0194).
    #[serde(default)]
    pub moved_to: Option<MovedTo>,
    /// Its Child worktrees, by id, in every state: a Merged or Discarded
    /// one stays as a record (ADR 0205).
    #[serde(default)]
    pub children: BTreeMap<WorktreeId, ChildWorktree>,
}

impl Workspace {
    /// Its Child worktrees that still have a folder.
    pub fn live_children(&self) -> impl Iterator<Item = &ChildWorktree> {
        self.children
            .values()
            .filter(|child| child.state == WorktreeState::Live)
    }
}

/// Where a Workspace went in a Move: the Environment, the name of its
/// Machine as the source knew it, and the Move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovedTo {
    /// The target Environment.
    pub environment: EnvironmentId,
    /// Its Machine's name, so a row can say where without reaching it.
    pub machine: String,
    /// The Move.
    pub mv: MoveId,
}

#[cfg(test)]
mod tests {
    use super::Source;

    #[test]
    fn a_source_written_before_ids_reads_and_writes_the_same_bytes() {
        for written in [
            r#"{"kind":"issue","title":"t","url":"u","tracker":{"kind":"github","number":3}}"#,
            r#"{"kind":"issue","title":"t","url":"u","tracker":{"kind":"gitlab","iid":3}}"#,
            r#"{"kind":"pull_request","number":7,"url":"u","title":"t","head":"main"}"#,
        ] {
            let read: Source = serde_json::from_str(written).unwrap();
            assert_eq!(serde_json::to_string(&read).unwrap(), written);
        }
    }
}
