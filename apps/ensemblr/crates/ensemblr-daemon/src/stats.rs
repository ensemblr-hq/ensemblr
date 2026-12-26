//! Change stats of every open Workspace, worked out in full when it opens
//! or its refs move, and path by path after each watcher batch; never by
//! polling (phase 4, Builder D).
//!
//! A Workspace's changes are what the Changes panel shows: the merge base
//! of `HEAD` and its Base branch against the files in its worktree,
//! untracked ones included and ignored ones left out. Files over
//! [`side::LARGEST`] bytes, and binary files, count as changed with no
//! lines. Once the Base branch holds all of `HEAD`, the branch's pull or
//! merge request says where it forked, so a merged branch keeps its changes.
//!
//! Phase 10 keeps what each file's diff worked out, its sides' hashes and
//! its hunks, so the Changes list, the diff view and the agents' patch
//! text read the same result (`side`, the one diff path). A file deleted
//! and one added or untracked that is alike are one rename (`renames`).
//! The same stats against `HEAD` are the Uncommitted source.

mod renames;
pub(crate) mod side;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::review::{ChangeStatus, ChangedFile, ContentHash};
use ensemblr_core::{BaseBranch, RepoPath};
use ensemblr_protocol::{ChangeTotals, FileChange, FileStatus, LineCounts};
use gix::{ObjectId, Repository, Tree};

use self::renames::Rename;
use self::side::{Computed, Reader};
use crate::git::read::{self, Held};
use crate::git::{RequestCommits, WorkspaceGit};

/// What one Workspace's changes are, kept while it is open so that a
/// watcher batch only works out the paths it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stats {
    /// The merge base of `HEAD` and the Base branch, or `HEAD` without one.
    base: ObjectId,
    /// The Base branch's tip, when one is known and resolves.
    tip: Option<ObjectId>,
    /// The paths that differ between `base` and `HEAD`.
    committed: BTreeSet<String>,
    /// Every changed file, by path.
    files: BTreeMap<String, Entry>,
    /// The renames among `files`, by the path each arrived at.
    renames: BTreeMap<String, Rename>,
    ahead: u32,
    behind: u32,
}

/// One changed file, as its diff worked it out.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    status: FileStatus,
    old: Option<ContentHash>,
    new: Option<ContentHash>,
    computed: Arc<Computed>,
}

/// One changed file as a list shows it, renames paired.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listed<'stats> {
    path: &'stats str,
    status: FileStatus,
    old: Option<ContentHash>,
    new: Option<ContentHash>,
    computed: Arc<Computed>,
}

impl Stats {
    /// Works everything out: the merge base, ahead and behind, and every
    /// file that differs from the merge base. Renames of `before`, the
    /// Workspace's last stats, whose files still hold what they held aren't
    /// diffed again.
    pub(crate) fn compute(git: &WorkspaceGit, before: Option<Self>) -> gix::Result<Self> {
        let repo = read::open(&git.worktree)?;
        let (head, _) = read::head(&repo)?;
        let (base, tip) = merge_base(&repo, git, head)?;
        let (ahead, behind) = match tip {
            Some(tip) => read::ahead_behind(&repo, head, tip)?,
            None => (0, 0),
        };
        let committed: BTreeSet<String> = if base == head {
            BTreeSet::new()
        } else {
            read::changed_between(&repo, base, head)?
                .into_iter()
                .collect()
        };
        let mut stats = Self {
            base,
            tip,
            committed,
            files: BTreeMap::new(),
            renames: before.map(|stats| stats.renames).unwrap_or_default(),
            ahead,
            behind,
        };
        stats.work_out(&mut Worktree::new(&repo, &git.worktree, base)?)?;
        Ok(stats)
    }

    /// The Uncommitted source's stats: `HEAD` against the worktree.
    pub(crate) fn uncommitted(git: &WorkspaceGit) -> gix::Result<Self> {
        let repo = read::open(&git.worktree)?;
        let (head, _) = read::head(&repo)?;
        let mut stats = Self {
            base: head,
            tip: None,
            committed: BTreeSet::new(),
            files: BTreeMap::new(),
            renames: BTreeMap::new(),
            ahead: 0,
            behind: 0,
        };
        stats.work_out(&mut Worktree::new(&repo, &git.worktree, head)?)?;
        Ok(stats)
    }

    /// Works out `paths` again, relative to the worktree. When one of them
    /// is or was a directory, every file is worked out again instead; the
    /// merge base, ahead and behind stay, since only refs move them.
    pub(crate) fn update(
        &mut self,
        git: &WorkspaceGit,
        paths: &BTreeSet<PathBuf>,
    ) -> gix::Result<()> {
        let repo = read::open(&git.worktree)?;
        let mut worktree = Worktree::new(&repo, &git.worktree, self.base)?;
        let paths: Vec<String> = paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        for path in &paths {
            if self.is_directory(&worktree, path)? {
                return self.work_out(&mut worktree);
            }
        }
        let mut repair = false;
        for path in paths {
            let after = worktree.change(&path)?;
            let before = match &after {
                Some(change) => self.files.insert(path.clone(), change.clone()),
                None => self.files.remove(&path),
            };
            repair |= before != after
                && [before, after]
                    .iter()
                    .flatten()
                    .any(|change| renames::may_pair(&change.status));
        }
        if repair {
            self.renames = renames::pair(&mut worktree, &self.files, &self.renames)?;
        }
        Ok(())
    }

    /// Works out every file that differs from the merge base, what `git
    /// status` shows and what was committed since, and the renames among
    /// them.
    fn work_out(&mut self, worktree: &mut Worktree<'_>) -> gix::Result<()> {
        let mut candidates: BTreeSet<String> =
            read::status_paths(worktree.repo)?.into_iter().collect();
        candidates.extend(self.committed.iter().cloned());
        let mut files = BTreeMap::new();
        for path in candidates {
            if let Some(change) = worktree.change(&path)? {
                files.insert(path, change);
            }
        }
        self.renames = renames::pair(worktree, &files, &self.renames)?;
        self.files = files;
        Ok(())
    }

    /// Whether `path` is a file git doesn't track.
    pub(crate) fn untracked(&self, path: &RepoPath) -> bool {
        self.files
            .get(path.as_str())
            .is_some_and(|entry| entry.status == FileStatus::Untracked)
    }

    /// The totals every list shows.
    pub(crate) fn totals(&self) -> ChangeTotals {
        let listed = self.listed();
        let (added, removed) = listed.iter().filter_map(|file| file.computed.lines).fold(
            (0_u64, 0_u64),
            |(added, removed), lines| {
                (
                    added.saturating_add(lines.added.into()),
                    removed.saturating_add(lines.removed.into()),
                )
            },
        );
        ChangeTotals {
            files: u32::try_from(listed.len()).unwrap_or(u32::MAX),
            added,
            removed,
            ahead: self.ahead,
            behind: self.behind,
        }
    }

    /// Every changed file, by path.
    pub(crate) fn files(&self) -> Vec<FileChange> {
        self.listed()
            .into_iter()
            .map(|file| FileChange {
                path: file.path.to_owned(),
                status: file.status,
                lines: file.computed.lines.map(|lines| LineCounts {
                    added: lines.added.into(),
                    removed: lines.removed.into(),
                }),
            })
            .collect()
    }

    /// Every changed file as review lists it, with what its diff worked
    /// out. A path review can't name (not a [`RepoPath`]) is left out.
    pub(crate) fn changed(&self) -> Vec<(ChangedFile, Arc<Computed>)> {
        self.listed()
            .into_iter()
            .filter_map(|file| {
                let path = RepoPath::parse(file.path).ok()?;
                let status = match file.status {
                    FileStatus::Added => ChangeStatus::Added,
                    FileStatus::Modified => ChangeStatus::Modified,
                    FileStatus::Deleted => ChangeStatus::Deleted,
                    FileStatus::Untracked => ChangeStatus::Untracked,
                    FileStatus::Renamed { from } => ChangeStatus::Renamed {
                        from: RepoPath::parse(&from).ok()?,
                    },
                };
                let changed = ChangedFile {
                    path,
                    status,
                    lines: file.computed.lines,
                    binary: file.computed.binary(),
                    old: file.old,
                    new: file.new,
                };
                Some((changed, file.computed))
            })
            .collect()
    }

    /// The Base branch's tip, when one is known.
    pub(crate) const fn tip(&self) -> Option<ObjectId> {
        self.tip
    }

    /// The files by path, each rename one file under its new path.
    fn listed(&self) -> Vec<Listed<'_>> {
        let left: BTreeSet<&str> = self
            .renames
            .values()
            .map(|rename| rename.from.as_str())
            .collect();
        self.files
            .iter()
            .filter(|(path, _)| !left.contains(path.as_str()))
            .map(|(path, entry)| match self.renames.get(path) {
                Some(rename) => Listed {
                    path,
                    status: FileStatus::Renamed {
                        from: rename.from.clone(),
                    },
                    old: rename.computed.old.hash,
                    new: rename.computed.new.hash,
                    computed: Arc::clone(&rename.computed),
                },
                None => Listed {
                    path,
                    status: entry.status.clone(),
                    old: entry.old,
                    new: entry.new,
                    computed: Arc::clone(&entry.computed),
                },
            })
            .collect()
    }

    /// Whether `path` is a directory now, or was one: something known
    /// lies below it, or the merge base has a tree there.
    fn is_directory(&self, worktree: &Worktree<'_>, path: &str) -> gix::Result<bool> {
        let below = format!("{path}/");
        let known_below = self
            .files
            .range(below.clone()..)
            .next()
            .is_some_and(|(known, _)| known.starts_with(&below))
            || self
                .committed
                .range(below.clone()..)
                .next()
                .is_some_and(|known| known.starts_with(&below));
        Ok(
            fs::symlink_metadata(worktree.root.join(path)).is_ok_and(|meta| meta.is_dir())
                || known_below
                || worktree.base_holds(path)? == Some(Held::Other),
        )
    }
}

/// The merge base of `head` and `git`'s Base branch, and the branch's tip;
/// `head` itself when no Base branch resolves. When the Base branch holds
/// all of `head`, it is where `head` forked before it was merged
/// ([`merged_base`]).
pub(crate) fn merge_base(
    repo: &Repository,
    git: &WorkspaceGit,
    head: ObjectId,
) -> gix::Result<(ObjectId, Option<ObjectId>)> {
    let tip = git
        .base
        .as_ref()
        .and_then(|base| base_tip(repo, base, &git.remote));
    let base = match tip {
        Some(tip) => match read::merge_base(repo, head, tip)? {
            Some(base) if base != head => base,
            Some(_) => merged_base(repo, git, head, tip)?.unwrap_or(head),
            None => head,
        },
        None => head,
    };
    Ok((base, tip))
}

/// Returns where `head`, which the Base branch at `tip` holds all of, forked
/// from it, by `git`'s request: the base the forge named, when the clone has
/// it, or else what the merge commit says. `None` when `head` isn't the
/// request's head (a branch without commits of its own, or one moved since),
/// and when the remote no longer names the request's repository.
fn merged_base(
    repo: &Repository,
    git: &WorkspaceGit,
    head: ObjectId,
    tip: ObjectId,
) -> gix::Result<Option<ObjectId>> {
    let ours = |request: &&RequestCommits| {
        request.head == head && request.remote.holds_in(&git.common_dir, &git.remote)
    };
    let Some(request) = git.request.as_ref().filter(ours) else {
        return Ok(None);
    };
    match request.base.filter(|base| repo.has_object(*base)) {
        Some(base) => Ok(Some(base)),
        None => read::fork_before_merge(repo, head, tip),
    }
}

/// The Base branch's tip: its remote-tracking branch if there is one,
/// since the Workspace was cut from the freshest, else the branch as given.
pub(crate) fn base_tip(repo: &Repository, base: &BaseBranch, remote: &str) -> Option<ObjectId> {
    let tracking = format!("refs/remotes/{remote}/{}", base.bare(remote));
    read::resolve(repo, &tracking)
        .or_else(|_| read::resolve(repo, base.as_str()))
        .ok()
}

/// A worktree against a merge base, for working out one file at a time.
struct Worktree<'repo> {
    repo: &'repo Repository,
    root: &'repo Path,
    base: Tree<'repo>,
    index: gix::worktree::Index,
    reader: Reader<'repo>,
}

impl<'repo> Worktree<'repo> {
    fn new(repo: &'repo Repository, root: &'repo Path, base: ObjectId) -> gix::Result<Self> {
        Ok(Self {
            repo,
            root,
            base: read::tree(repo, base)?,
            index: read::index(repo)?,
            reader: Reader::new(repo)?,
        })
    }

    fn base_holds(&self, path: &str) -> gix::Result<Option<Held>> {
        read::held(self.repo, &self.base, path)
    }

    /// How `path` differs from the merge base, if it does.
    fn change(&mut self, path: &str) -> gix::Result<Option<Entry>> {
        let old = match self.base_holds(path)? {
            Some(Held::Blob { id, .. }) => Some(self.reader.blob(id, path)?),
            Some(Held::Other) | None => None,
        };
        let new = self.reader.worktree(path)?;
        let status = match (&old, &new) {
            (None, None) => return Ok(None),
            (Some(old), Some(new)) if old.hash == new.hash => return Ok(None),
            (Some(_), None) => FileStatus::Deleted,
            (None, Some(_)) if read::tracked(&self.index, Path::new(path)) => FileStatus::Added,
            (None, Some(_)) => FileStatus::Untracked,
            (Some(_), Some(_)) => FileStatus::Modified,
        };
        Ok(Some(Entry {
            status,
            old: old.as_ref().map(|side| side.hash),
            new: new.as_ref().map(|side| side.hash),
            computed: Arc::new(side::compute(old.as_ref(), new.as_ref())),
        }))
    }
}

#[cfg(test)]
pub(crate) mod tests;
