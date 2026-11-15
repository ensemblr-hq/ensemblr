//! What the Changes panel, the code surface, All files and the conflict
//! view read (Builder A's side of the daemon answers them).

use std::ops::Range;
use std::path::PathBuf;

use ensemblr_core::review::hunks::HunkSpan;
use ensemblr_core::review::{ChangeStatus, ChangedFile, CommitId, ContentHash, DiffSource, Lines};
use ensemblr_core::{BaseBranch, RepoPath};
use serde::{Deserialize, Serialize};

use crate::info::ChangeTotals;

/// The operation a stopped merge, rebase or cherry-pick left the worktree
/// in: Changes shows a banner naming it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitOperation {
    /// A merge.
    Merge,
    /// A rebase.
    Rebase,
    /// A cherry-pick.
    CherryPick,
    /// A revert.
    Revert,
}

/// Why a change list isn't the whole of what was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum ChangesProblem {
    /// No Base branch is known: All changes shows the uncommitted ones.
    NoBase,
    /// The repository couldn't be read; the list is the last one that was.
    Unreadable,
}

/// One source's changed files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeList {
    /// What it compares.
    pub source: DiffSource,
    /// The Base branch All changes compares against.
    pub base: Option<BaseBranch>,
    /// The files, conflicted ones first, then by path.
    pub files: Vec<ChangedFile>,
    /// Their totals, with ahead and behind.
    pub totals: ChangeTotals,
    /// The files whose Viewed mark holds for their content now.
    pub viewed: Vec<RepoPath>,
    /// A stopped merge, rebase or cherry-pick.
    pub operation: Option<GitOperation>,
    /// What is missing from it.
    pub degraded: Option<ChangesProblem>,
}

/// A commit, as the source menu lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitInfo {
    /// Its id.
    pub id: CommitId,
    /// Its message's first line.
    pub subject: String,
    /// Its author's name.
    pub author: String,
    /// When it was authored, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// One side of a diff, as the daemon read it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextMeta {
    /// Its content; `None` when the side doesn't exist (a new or deleted
    /// file).
    pub hash: Option<ContentHash>,
    /// Its lines, all of them.
    pub lines: u32,
    /// Its bytes.
    pub bytes: u64,
    /// It is binary: no text, no hunks.
    pub binary: bool,
    /// It is over the display limit (1 MiB or 20,000 lines): its text holds
    /// the first 20,000 lines and isn't highlighted.
    pub truncated: bool,
}

/// What a diff's result is keyed by: its two sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DiffKey {
    /// The old side's content.
    pub old: Option<ContentHash>,
    /// The new side's content.
    pub new: Option<ContentHash>,
}

/// One side's text, sent with a diff unless the client said it has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideText {
    /// Its content.
    pub hash: ContentHash,
    /// The text, cut as [`TextMeta::truncated`] says.
    pub text: String,
}

/// One file's diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiff {
    /// The file.
    pub path: RepoPath,
    /// How it changed.
    pub status: ChangeStatus,
    /// The result's key, for [`super::ReviewRequest::ReadWords`].
    pub key: DiffKey,
    /// The old side.
    pub old: TextMeta,
    /// The new side.
    pub new: TextMeta,
    /// Its hunks, in order; empty for a binary file.
    pub hunks: Vec<HunkSpan>,
    /// Its line counts; `None` for a binary file or one over 8 MiB.
    pub lines: Option<Lines>,
    /// The sides' texts the client didn't have yet.
    pub texts: Vec<SideText>,
}

/// The changed byte ranges of one line, for the word highlight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineWords {
    /// The line, 0-based, on its side.
    pub line: u32,
    /// The changed bytes within it.
    pub ranges: Vec<Range<u32>>,
}

/// One hunk's word diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HunkWords {
    /// The hunk's index in its diff.
    pub hunk: u32,
    /// Its removed lines' changed words.
    pub old: Vec<LineWords>,
    /// Its added lines' changed words.
    pub new: Vec<LineWords>,
}

/// A file to read, in the worktree or anywhere an agent cited.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileRef {
    /// A file in the worktree.
    Workspace {
        /// Its path.
        path: RepoPath,
    },
    /// A path as an agent wrote it: absolute, `~/`, or relative to the
    /// worktree. One that climbs out is anchored on the worktree's root
    /// again; one that resolves outside it is read-only and badged.
    External {
        /// The path.
        path: PathBuf,
    },
}

/// What to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TextRef {
    /// A side a diff named: from the daemon's cache or the repository.
    Blob {
        /// Its content.
        hash: ContentHash,
    },
    /// A file as it is now.
    File {
        /// The file.
        file: FileRef,
    },
}

/// A text read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextAnswer {
    /// Its content.
    pub hash: ContentHash,
    /// The text; `None` for a binary file.
    pub text: Option<String>,
    /// Its bytes, all of them.
    pub bytes: u64,
    /// Its lines, all of them.
    pub lines: u32,
    /// Over the display limit: `text` is cut.
    pub truncated: bool,
    /// It resolved outside the worktree (symbolic links followed): the
    /// Outside workspace badge, read-only.
    pub outside: bool,
    /// Where it resolved to, for a [`FileRef::External`].
    pub resolved: Option<PathBuf>,
}

/// What to discard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum DiscardScope {
    /// These files' uncommitted changes.
    Files {
        /// The files.
        paths: Vec<RepoPath>,
    },
    /// Every uncommitted change.
    AllUncommitted,
}

/// What a discard confirms against: the paths and contents it would
/// revert, hashed. Opaque to the client.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DiscardToken(pub String);

/// What a discard would do, for its confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscardPreview {
    /// Tracked files it reverts to `HEAD`.
    pub tracked: u32,
    /// Untracked files it deletes.
    pub untracked: u32,
    /// What the discard confirms against.
    pub token: DiscardToken,
    /// How many of the Workspace's Sessions run now, which the dialog
    /// names.
    pub sessions_running: u32,
}

/// What a directory entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirEntryKind {
    /// A file.
    File,
    /// A directory.
    Directory,
    /// A symbolic link, not followed.
    Symlink,
}

/// One entry of a directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirEntry {
    /// Its path.
    pub path: RepoPath,
    /// What it is.
    pub kind: DirEntryKind,
    /// Git ignores it: dimmed.
    pub ignored: bool,
    /// A directory never expanded by itself: `node_modules`, or one over
    /// 2,000 entries.
    pub large: bool,
}

/// A page of a directory: directories first, then by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirListing {
    /// The directory; `None` for the worktree's root.
    pub dir: Option<RepoPath>,
    /// The page.
    pub entries: Vec<DirEntry>,
    /// How many entries follow it: the "N more" row.
    pub more: u32,
}

/// Which kind of conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    /// Unmerged in the index while an operation is stopped.
    InProgress,
    /// It would conflict merged with the base (`git merge-tree`).
    AgainstBase,
}

/// A Workspace's conflicts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictList {
    /// The stopped operation, if any.
    pub operation: Option<GitOperation>,
    /// Files unmerged in the index.
    pub in_progress: Vec<RepoPath>,
    /// Files that would conflict with the base.
    pub against_base: Vec<RepoPath>,
    /// The base they were worked out against.
    pub base: Option<BaseBranch>,
}

/// One conflicted file: ours against theirs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictDiff {
    /// Which kind.
    pub kind: ConflictKind,
    /// Ours (old) against theirs (new): index stages 2 and 3, or `HEAD`
    /// and the remote base.
    pub diff: FileDiff,
    /// The common ancestor's content (stage 1), if any.
    pub base: Option<ContentHash>,
    /// The worktree's file with its markers, for File mode.
    pub worktree: Option<ContentHash>,
}
