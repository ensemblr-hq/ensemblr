//! Change stats of every open Workspace, worked out in full when it opens
//! or its refs move, and path by path after each watcher batch; never by
//! polling (phase 4, Builder D).
//!
//! A Workspace's changes are what the Changes panel shows: the merge base
//! of `HEAD` and its Base branch against the files in its worktree,
//! untracked ones included and ignored ones left out. Files over
//! [`LARGEST`] bytes, and binary files, count as changed with no lines.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "live's workers compute these once the lifecycle and the server reach them"
    )
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ensemblr_core::BaseBranch;
use ensemblr_protocol::{ChangeTotals, FileChange, FileStatus, LineCounts};
use gix::{ObjectId, Repository, Tree};

use crate::git::WorkspaceGit;
use crate::git::read::{self, Held};

/// Files larger than this count as changed with no line counts.
const LARGEST: u64 = 8 * 1024 * 1024;

/// How far into a file git looks for a NUL byte to call it binary.
const BINARY_PROBE: usize = 8000;

/// What one Workspace's changes are, kept while it is open so that a
/// watcher batch only works out the paths it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stats {
    /// The merge base of `HEAD` and the Base branch, or `HEAD` without one.
    base: ObjectId,
    /// The paths that differ between `base` and `HEAD`.
    committed: BTreeSet<String>,
    /// Every changed file, by path.
    files: BTreeMap<String, FileChange>,
    ahead: u32,
    behind: u32,
}

impl Stats {
    /// Works everything out: the merge base, ahead and behind, and every
    /// file that differs from the merge base.
    pub(crate) fn compute(git: &WorkspaceGit) -> gix::Result<Self> {
        let repo = read::open(&git.worktree)?;
        let (head, _) = read::head(&repo)?;
        let tip = git
            .base
            .as_ref()
            .and_then(|base| base_tip(&repo, base, &git.remote));
        let (base, ahead, behind) = match tip {
            Some(tip) => {
                let (ahead, behind) = read::ahead_behind(&repo, head, tip)?;
                let base = read::merge_base(&repo, head, tip)?.unwrap_or(head);
                (base, ahead, behind)
            }
            None => (head, 0, 0),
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
            committed,
            files: BTreeMap::new(),
            ahead,
            behind,
        };
        stats.files = stats.changed_files(&repo, &git.worktree)?;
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
        let worktree = Worktree::new(&repo, &git.worktree, self.base)?;
        let paths: Vec<String> = paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        for path in &paths {
            if self.is_directory(&worktree, path)? {
                self.files = self.changed_files(&repo, &git.worktree)?;
                return Ok(());
            }
        }
        for path in paths {
            match worktree.change(&path)? {
                Some(change) => self.files.insert(path, change),
                None => self.files.remove(&path),
            };
        }
        Ok(())
    }

    /// Every file that differs from the merge base: what `git status`
    /// shows, and what was committed since.
    fn changed_files(
        &self,
        repo: &Repository,
        root: &Path,
    ) -> gix::Result<BTreeMap<String, FileChange>> {
        let mut candidates: BTreeSet<String> = read::status_paths(repo)?.into_iter().collect();
        candidates.extend(self.committed.iter().cloned());
        let worktree = Worktree::new(repo, root, self.base)?;
        let mut files = BTreeMap::new();
        for path in candidates {
            if let Some(change) = worktree.change(&path)? {
                files.insert(path, change);
            }
        }
        Ok(files)
    }

    /// The totals every list shows.
    pub(crate) fn totals(&self) -> ChangeTotals {
        let (added, removed) = self.files.values().filter_map(|file| file.lines).fold(
            (0_u64, 0_u64),
            |(added, removed), lines| {
                (
                    added.saturating_add(lines.added),
                    removed.saturating_add(lines.removed),
                )
            },
        );
        ChangeTotals {
            files: u32::try_from(self.files.len()).unwrap_or(u32::MAX),
            added,
            removed,
            ahead: self.ahead,
            behind: self.behind,
        }
    }

    /// Every changed file, by path.
    pub(crate) fn files(&self) -> Vec<FileChange> {
        self.files.values().cloned().collect()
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

/// The Base branch's tip: its remote-tracking branch if there is one,
/// since the Workspace was cut from the freshest, else the branch as given.
fn base_tip(repo: &Repository, base: &BaseBranch, remote: &str) -> Option<ObjectId> {
    let tracking = format!("refs/remotes/{remote}/{}", base.bare(remote));
    read::resolve(repo, &tracking)
        .or_else(|_| read::resolve(repo, base.as_str()))
        .ok()
}

/// A file's bytes, unless they are too many or can't be read.
enum Content {
    Bytes(Vec<u8>),
    Unknown,
}

/// A worktree against a merge base, for working out one file at a time.
struct Worktree<'repo> {
    repo: &'repo Repository,
    root: &'repo Path,
    base: Tree<'repo>,
    index: gix::worktree::Index,
}

impl<'repo> Worktree<'repo> {
    fn new(repo: &'repo Repository, root: &'repo Path, base: ObjectId) -> gix::Result<Self> {
        Ok(Self {
            repo,
            root,
            base: read::tree(repo, base)?,
            index: read::index(repo)?,
        })
    }

    fn base_holds(&self, path: &str) -> gix::Result<Option<Held>> {
        read::held(self.repo, &self.base, path)
    }

    /// How `path` differs from the merge base, if it does.
    fn change(&self, path: &str) -> gix::Result<Option<FileChange>> {
        let before = match self.base_holds(path)? {
            Some(Held::Blob { size, .. }) if size > LARGEST => Some(Content::Unknown),
            Some(Held::Blob { id, .. }) => Some(Content::Bytes(read::blob(self.repo, id)?)),
            Some(Held::Other) | None => None,
        };
        let after = self.content(path);
        let status = match (&before, &after) {
            (None, None) => return Ok(None),
            (Some(Content::Bytes(old)), Some(Content::Bytes(new))) if old == new => {
                return Ok(None);
            }
            (Some(_), None) => FileStatus::Deleted,
            (None, Some(_)) if read::tracked(&self.index, Path::new(path)) => FileStatus::Added,
            (None, Some(_)) => FileStatus::Untracked,
            (Some(_), Some(_)) => FileStatus::Modified,
        };
        let bytes = |content: Option<Content>| match content {
            Some(Content::Bytes(bytes)) => Some(bytes),
            Some(Content::Unknown) => None,
            None => Some(Vec::new()),
        };
        let lines = match (bytes(before), bytes(after)) {
            (Some(old), Some(new)) if !is_binary(&old) && !is_binary(&new) => {
                let (added, removed) = read::line_counts(&old, &new);
                Some(LineCounts {
                    added: added.into(),
                    removed: removed.into(),
                })
            }
            _ => None,
        };
        Ok(Some(FileChange {
            path: path.to_owned(),
            status,
            lines,
        }))
    }

    /// What is at `path` in the worktree now: a file's bytes, a symbolic
    /// link's target, or nothing for a directory or a missing file.
    fn content(&self, path: &str) -> Option<Content> {
        let full = self.root.join(path);
        let meta = match fs::symlink_metadata(&full) {
            Ok(meta) => meta,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
            Err(_) => return Some(Content::Unknown),
        };
        if meta.is_symlink() {
            return Some(fs::read_link(&full).map_or(Content::Unknown, |target| {
                Content::Bytes(target.into_os_string().into_encoded_bytes())
            }));
        }
        if !meta.is_file() {
            return None;
        }
        if meta.len() > LARGEST {
            // shortcut: a large file that was only touched shows as
            // modified until the next full recompute; hash it in chunks
            // if that turns out to matter.
            return Some(Content::Unknown);
        }
        Some(fs::read(&full).map_or(Content::Unknown, Content::Bytes))
    }
}

/// Whether git would call `bytes` binary: a NUL byte near the start.
fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_PROBE).any(|&byte| byte == 0)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::PathBuf;

    use ensemblr_core::BaseBranch;
    use ensemblr_protocol::{FileChange, FileStatus, LineCounts};

    use super::{LARGEST, Stats};
    use crate::git::WorkspaceGit;
    use crate::git::read::tests::git;

    /// A Project with a bare origin, and a Workspace on `feature` cut from
    /// `origin/main`.
    pub(crate) struct Repo {
        pub(crate) _temp: tempfile::TempDir,
        pub(crate) root: PathBuf,
        pub(crate) git: WorkspaceGit,
    }

    pub(crate) fn repo(name: &str) -> Repo {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");
        let origin = temp.path().join("origin.git");
        fs::create_dir(&root).unwrap();
        git(temp.path(), &["init", "--quiet", "--bare", "origin.git"]);
        git(&root, &["init", "--quiet", "--initial-branch", "main"]);
        fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
        fs::write(root.join("gone.txt"), "gone\n").unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\ntarget/\n").unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "--quiet", "--message", "first"]);
        git(
            &root,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        git(&root, &["push", "--quiet", "origin", "main"]);
        let worktree = temp.path().join(name);
        git(
            &root,
            &[
                "worktree",
                "add",
                "--quiet",
                "-b",
                name,
                worktree.to_str().unwrap(),
                "origin/main",
            ],
        );
        let workspace = WorkspaceGit {
            git_dir: root.join(".git/worktrees").join(name),
            common_dir: root.join(".git"),
            worktree,
            remote: "origin".to_owned(),
            base: Some(BaseBranch::new("main").unwrap()),
        };
        Repo {
            _temp: temp,
            root,
            git: workspace,
        }
    }

    fn change(path: &str, status: FileStatus, lines: Option<(u64, u64)>) -> FileChange {
        FileChange {
            path: path.to_owned(),
            status,
            lines: lines.map(|(added, removed)| LineCounts { added, removed }),
        }
    }

    #[test]
    fn a_full_recompute_finds_every_change_against_the_merge_base() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        fs::write(worktree.join("a.txt"), "one\nthree\n").unwrap();
        git(
            worktree,
            &["commit", "--quiet", "--all", "--message", "three"],
        );
        fs::write(worktree.join("a.txt"), "one\nthree\nfour\n").unwrap();
        fs::remove_file(worktree.join("gone.txt")).unwrap();
        fs::write(worktree.join("new.txt"), "new\n").unwrap();
        fs::write(worktree.join("staged.txt"), "s\n").unwrap();
        git(worktree, &["add", "staged.txt"]);
        fs::write(worktree.join("blob.bin"), b"\0\x01\x02").unwrap();
        fs::create_dir(worktree.join("node_modules")).unwrap();
        fs::write(worktree.join("node_modules/x.js"), "x\n").unwrap();
        fs::write(
            worktree.join("large.txt"),
            vec![b'a'; 1 + usize::try_from(LARGEST).unwrap()],
        )
        .unwrap();

        let stats = Stats::compute(&repo.git).unwrap();

        assert_eq!(
            stats.files(),
            [
                change("a.txt", FileStatus::Modified, Some((2, 1))),
                change("blob.bin", FileStatus::Untracked, None),
                change("gone.txt", FileStatus::Deleted, Some((0, 1))),
                change("large.txt", FileStatus::Untracked, None),
                change("new.txt", FileStatus::Untracked, Some((1, 0))),
                change("staged.txt", FileStatus::Added, Some((1, 0))),
            ]
        );
        let totals = stats.totals();
        assert_eq!((totals.files, totals.added, totals.removed), (6, 4, 2));
        assert_eq!((totals.ahead, totals.behind), (1, 0));
    }

    #[test]
    fn an_update_works_out_only_the_paths_it_is_given() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        let mut stats = Stats::compute(&repo.git).unwrap();
        assert_eq!(stats.files(), Vec::<FileChange>::new());

        fs::write(worktree.join("a.txt"), "one\n").unwrap();
        fs::write(worktree.join("unseen.txt"), "not in the batch\n").unwrap();
        let paths = BTreeSet::from([PathBuf::from("a.txt")]);
        stats.update(&repo.git, &paths).unwrap();
        assert_eq!(
            stats.files(),
            [change("a.txt", FileStatus::Modified, Some((0, 1)))]
        );

        fs::write(worktree.join("a.txt"), "one\ntwo\n").unwrap();
        stats.update(&repo.git, &paths).unwrap();
        assert_eq!(
            stats.files(),
            Vec::<FileChange>::new(),
            "a file back as it was drops out"
        );
    }

    #[test]
    fn an_update_that_names_a_directory_works_out_every_file() {
        let repo = repo("bach");
        let mut stats = Stats::compute(&repo.git).unwrap();
        fs::create_dir_all(repo.git.worktree.join("a/b")).unwrap();
        fs::write(repo.git.worktree.join("a/b/f"), "f\n").unwrap();
        fs::write(repo.git.worktree.join("elsewhere.txt"), "e\n").unwrap();

        let paths = BTreeSet::from([PathBuf::from("a")]);
        stats.update(&repo.git, &paths).unwrap();

        assert_eq!(
            stats.files(),
            [
                change("a/b/f", FileStatus::Untracked, Some((1, 0))),
                change("elsewhere.txt", FileStatus::Untracked, Some((1, 0))),
            ]
        );
    }

    #[test]
    fn the_base_is_the_remote_tracking_branch_when_there_is_one() {
        let repo = repo("bach");
        fs::write(repo.root.join("b.txt"), "b\n").unwrap();
        git(&repo.root, &["add", "b.txt"]);
        git(&repo.root, &["commit", "--quiet", "--message", "b"]);
        git(&repo.root, &["push", "--quiet", "origin", "main"]);
        git(&repo.root, &["fetch", "--quiet", "origin"]);
        git(&repo.root, &["reset", "--quiet", "--hard", "HEAD~1"]);

        let stats = Stats::compute(&repo.git).unwrap();

        assert_eq!(stats.files(), Vec::<FileChange>::new());
        assert_eq!(stats.totals().behind, 1);
    }
}
