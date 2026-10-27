//! The three sources' files (plan §2.2 "Change lists per source"): All
//! changes from phase 4's stats, Uncommitted from the same stats against
//! `HEAD`, a commit against its first parent with renames tracked.
//! Conflicted files, unmerged in the index, go first; the stopped
//! operation comes from the repository's state. Also the commits the
//! source menu lists, and where one file's two sides are.

use std::collections::BTreeSet;
use std::sync::Arc;

use ensemblr_core::RepoPath;
use ensemblr_core::review::{ChangeStatus, ChangedFile, CommitId};
use ensemblr_protocol::{ChangesProblem, CommitInfo, GitOperation, ReviewFailure};
use gix::bstr::ByteSlice;
use gix::object::tree::diff::ChangeDetached;
use gix::revision::walk::Sorting;
use gix::traverse::commit::simple::CommitTimeOrder;
use gix::{ObjectId, Repository};

use super::Fault;
use super::engine::Caches;
use crate::git::WorkspaceGit;
use crate::git::read;
use crate::stats::side::{self, Computed, Reader, content_hash};
use crate::stats::{self, Stats};

/// One source's files, with what each one's diff worked out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Listing {
    /// The files, conflicted ones first, then by path.
    pub(super) files: Vec<(ChangedFile, Arc<Computed>)>,
    /// A stopped merge, rebase or cherry-pick.
    pub(super) operation: Option<GitOperation>,
    /// What is missing from it.
    pub(super) degraded: Option<ChangesProblem>,
    /// Commits ahead of and behind the Base branch; only All changes
    /// knows them.
    pub(super) ahead_behind: Option<(u32, u32)>,
}

impl Listing {
    /// The entry for `path`.
    pub(super) fn find(&self, path: &RepoPath) -> Option<&(ChangedFile, Arc<Computed>)> {
        self.files.iter().find(|(file, _)| file.path == *path)
    }
}

/// A worktree source's files from its stats: All changes' (`all`) or
/// Uncommitted's.
pub(super) fn from_stats(repo: &Repository, stats: &Stats, all: bool) -> gix::Result<Listing> {
    let conflicted = conflicted(repo)?;
    let mut files = stats.changed();
    for (file, _) in &mut files {
        if conflicted.contains(&file.path) {
            file.status = ChangeStatus::Conflicted;
        }
    }
    files.sort_by(|(one, _), (two, _)| {
        (one.status != ChangeStatus::Conflicted, &one.path)
            .cmp(&(two.status != ChangeStatus::Conflicted, &two.path))
    });
    let totals = stats.totals();
    Ok(Listing {
        files,
        operation: operation(repo),
        degraded: (all && stats.tip().is_none()).then_some(ChangesProblem::NoBase),
        ahead_behind: all.then_some((totals.ahead, totals.behind)),
    })
}

/// The files unmerged in the index.
pub(super) fn conflicted(repo: &Repository) -> gix::Result<BTreeSet<RepoPath>> {
    let index = read::index(repo)?;
    Ok(index
        .entries()
        .iter()
        .filter(|entry| entry.stage_raw() != 0)
        .filter_map(|entry| RepoPath::parse(entry.path(&index).to_str().ok()?).ok())
        .collect())
}

/// The operation the worktree is stopped in, of those Changes names.
pub(super) fn operation(repo: &Repository) -> Option<GitOperation> {
    use gix::state::InProgress;
    match repo.state()? {
        InProgress::Merge => Some(GitOperation::Merge),
        InProgress::Rebase | InProgress::RebaseInteractive | InProgress::ApplyMailboxRebase => {
            Some(GitOperation::Rebase)
        }
        InProgress::CherryPick | InProgress::CherryPickSequence => Some(GitOperation::CherryPick),
        InProgress::Revert | InProgress::RevertSequence => Some(GitOperation::Revert),
        InProgress::ApplyMailbox | InProgress::Bisect => None,
    }
}

/// `commit` against its first parent, renames tracked; cached by id.
pub(super) fn commit(
    repo: &Repository,
    caches: &Caches,
    commit: CommitId,
) -> Result<Listing, Fault> {
    if let Some(files) = caches.commit(commit) {
        return Ok((*files).clone());
    }
    let (tree, parent) = trees(repo, commit)?;
    let changes = repo.diff_tree_to_tree(
        parent.as_ref(),
        &tree,
        gix::diff::Options::default().with_rewrites(Some(gix::diff::Rewrites::default())),
    )?;
    let mut reader = Reader::new(repo)?;
    let mut files = Vec::with_capacity(changes.len());
    for change in changes {
        if let Some(entry) = commit_file(&mut reader, change)? {
            files.push(entry);
        }
    }
    files.sort_by(|(one, _), (two, _)| one.path.cmp(&two.path));
    let files = Listing {
        files,
        ..Listing::default()
    };
    caches.put_commit(commit, &files);
    Ok(files)
}

/// The tree of `commit` and its first parent's, if it has one.
fn trees(
    repo: &Repository,
    commit: CommitId,
) -> Result<(gix::Tree<'_>, Option<gix::Tree<'_>>), Fault> {
    let unknown = || Fault::from(ReviewFailure::UnknownCommit { commit });
    let found = repo
        .find_object(ObjectId::Sha1(*commit.as_bytes()))
        .ok()
        .and_then(|object| object.try_into_commit().ok())
        .ok_or_else(unknown)?;
    let parent = match found.parent_ids().next() {
        Some(parent) => Some(read::tree(repo, parent.detach())?),
        None => None,
    };
    Ok((found.tree()?, parent))
}

/// One file a commit changed, if it is a file review can name.
fn commit_file(
    reader: &mut Reader<'_>,
    change: ChangeDetached,
) -> gix::Result<Option<(ChangedFile, Arc<Computed>)>> {
    let blob = |mode: gix::objs::tree::EntryMode| mode.is_blob_or_symlink();
    let (path, status, old, new) = match change {
        ChangeDetached::Addition {
            location,
            entry_mode,
            id,
            ..
        } if blob(entry_mode) => (location, ChangeStatus::Added, None, Some(id)),
        ChangeDetached::Deletion {
            location,
            entry_mode,
            id,
            ..
        } if blob(entry_mode) => (location, ChangeStatus::Deleted, Some(id), None),
        ChangeDetached::Modification {
            location,
            previous_entry_mode,
            previous_id,
            entry_mode,
            id,
        } if blob(entry_mode) && blob(previous_entry_mode) => (
            location,
            ChangeStatus::Modified,
            Some(previous_id),
            Some(id),
        ),
        ChangeDetached::Rewrite {
            source_location,
            source_entry_mode,
            source_id,
            entry_mode,
            id,
            location,
            copy: false,
            ..
        } if blob(entry_mode) && blob(source_entry_mode) => {
            let Some(from) = repo_path(source_location.as_bstr()) else {
                return Ok(None);
            };
            (
                location,
                ChangeStatus::Renamed { from },
                Some(source_id),
                Some(id),
            )
        }
        _ => return Ok(None),
    };
    let Some(path) = repo_path(path.as_bstr()) else {
        return Ok(None);
    };
    let old_path = match &status {
        ChangeStatus::Renamed { from } => from.clone(),
        _ => path.clone(),
    };
    let old = old
        .map(|id| reader.blob(id, old_path.as_str()))
        .transpose()?;
    let new = new.map(|id| reader.blob(id, path.as_str())).transpose()?;
    let computed = side::compute(old.as_ref(), new.as_ref());
    let file = ChangedFile {
        path,
        status,
        lines: computed.lines,
        binary: computed.binary(),
        old: old.map(|side| side.hash),
        new: new.map(|side| side.hash),
    };
    Ok(Some((file, Arc::new(computed))))
}

fn repo_path(path: &gix::bstr::BStr) -> Option<RepoPath> {
    RepoPath::parse(path.to_str().ok()?).ok()
}

/// The commits on the branch since the merge base, newest first, at most
/// `limit`; none without a Base branch.
pub(super) fn commits(
    repo: &Repository,
    git: &WorkspaceGit,
    limit: u32,
) -> Result<Vec<CommitInfo>, Fault> {
    let (head, _) = read::head(repo)?;
    let (base, tip) = stats::merge_base(repo, git, head)?;
    if tip.is_none() {
        return Ok(Vec::new());
    }
    let walk = repo
        .rev_walk([head])
        .with_hidden([base])
        .sorting(Sorting::ByCommitTime(CommitTimeOrder::NewestFirst))
        .all()?;
    let mut commits = Vec::new();
    for info in walk.take(usize::try_from(limit).unwrap_or(usize::MAX)) {
        let commit = info?.object()?;
        let message = commit.message_raw_sloppy();
        let author = commit.author()?;
        commits.push(CommitInfo {
            id: CommitId::from_bytes(*content_hash(commit.id)?.as_bytes()),
            subject: message
                .lines()
                .next()
                .map_or_else(String::new, |line| line.to_str_lossy().trim().to_owned()),
            author: author.name.to_str_lossy().into_owned(),
            at: author.time()?.seconds.saturating_mul(1000),
        });
    }
    Ok(commits)
}

/// Where one file's sides are in a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Resolved {
    /// The file.
    pub(super) path: RepoPath,
    /// How it changed.
    pub(super) status: ChangeStatus,
    /// The old side's blob, and the path whose attributes it reads with.
    pub(super) old: Option<(ObjectId, String)>,
    /// The new side.
    pub(super) new: New,
}

/// Where a new side is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum New {
    /// The worktree's file.
    Worktree,
    /// A blob.
    Blob(ObjectId),
    /// Nowhere: the file is gone.
    Gone,
}

/// `path`'s sides against the commit `base` and the worktree, its status
/// as `listed` says, else as the sides and the index say.
pub(super) fn in_worktree(
    repo: &Repository,
    base: ObjectId,
    path: &RepoPath,
    listed: Option<&ChangedFile>,
) -> gix::Result<Resolved> {
    let from = match listed.map(|file| &file.status) {
        Some(ChangeStatus::Renamed { from }) => from.clone(),
        _ => path.clone(),
    };
    let old = blob_at(repo, base, from.as_str())?;
    let present = repo.workdir().is_some_and(|root| {
        std::fs::symlink_metadata(root.join(path.as_str())).is_ok_and(|meta| !meta.is_dir())
    });
    let status = match listed {
        Some(file) => file.status.clone(),
        None if conflicted(repo)?.contains(path) => ChangeStatus::Conflicted,
        None => match (&old, present) {
            (Some(_), false) => ChangeStatus::Deleted,
            (None, true)
                if read::tracked(&read::index(repo)?, std::path::Path::new(path.as_str())) =>
            {
                ChangeStatus::Added
            }
            (None, _) => ChangeStatus::Untracked,
            (Some(_), true) => ChangeStatus::Modified,
        },
    };
    Ok(Resolved {
        path: path.clone(),
        status,
        old,
        new: if present { New::Worktree } else { New::Gone },
    })
}

/// `path`'s sides in `commit` against its first parent.
pub(super) fn in_commit(
    repo: &Repository,
    commit: CommitId,
    path: &RepoPath,
    listed: Option<&ChangedFile>,
) -> Result<Resolved, Fault> {
    let (tree, parent) = trees(repo, commit)?;
    let from = match listed.map(|file| &file.status) {
        Some(ChangeStatus::Renamed { from }) => from.clone(),
        _ => path.clone(),
    };
    let old = match &parent {
        Some(parent) => held_blob(repo, parent, from.as_str())?,
        None => None,
    };
    let new = held_blob(repo, &tree, path.as_str())?;
    let status = match (listed, &old, &new) {
        (Some(file), _, _) => file.status.clone(),
        (None, None, _) => ChangeStatus::Added,
        (None, Some(_), None) => ChangeStatus::Deleted,
        (None, Some(_), Some(_)) => ChangeStatus::Modified,
    };
    Ok(Resolved {
        path: path.clone(),
        status,
        old,
        new: new.map_or(New::Gone, |(id, _)| New::Blob(id)),
    })
}

/// The blob commit `commit`'s tree holds at `path`.
pub(super) fn blob_at(
    repo: &Repository,
    commit: ObjectId,
    path: &str,
) -> gix::Result<Option<(ObjectId, String)>> {
    held_blob(repo, &read::tree(repo, commit)?, path)
}

fn held_blob(
    repo: &Repository,
    tree: &gix::Tree<'_>,
    path: &str,
) -> gix::Result<Option<(ObjectId, String)>> {
    Ok(match read::held(repo, tree, path)? {
        Some(read::Held::Blob { id, .. }) => Some((id, path.to_owned())),
        Some(read::Held::Other) | None => None,
    })
}
