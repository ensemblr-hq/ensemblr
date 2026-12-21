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
//! and one added with the same content are one rename. The same stats
//! against `HEAD` are the Uncommitted source.

pub(crate) mod side;

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::review::{ChangeStatus, ChangedFile, ContentHash};
use ensemblr_core::{BaseBranch, RepoPath};
use ensemblr_protocol::{ChangeTotals, FileChange, FileStatus, LineCounts};
use gix::{ObjectId, Repository, Tree};

use self::side::{Computed, Reader};
use crate::git::WorkspaceGit;
use crate::git::read::{self, Held};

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
    /// file that differs from the merge base.
    pub(crate) fn compute(git: &WorkspaceGit) -> gix::Result<Self> {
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
            ahead,
            behind,
        };
        stats.files = stats.changed_files(&repo, &git.worktree)?;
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
            ahead: 0,
            behind: 0,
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
        let mut worktree = Worktree::new(&repo, &git.worktree, self.base)?;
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
    ) -> gix::Result<BTreeMap<String, Entry>> {
        let mut candidates: BTreeSet<String> = read::status_paths(repo)?.into_iter().collect();
        candidates.extend(self.committed.iter().cloned());
        let mut worktree = Worktree::new(repo, root, self.base)?;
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

    /// The files by path, a deleted one and an added one with the same
    /// content paired into a rename.
    fn listed(&self) -> Vec<Listed<'_>> {
        // Every deleted path per hash, in path order, so identical files
        // moved together pair one to one.
        let mut deleted: HashMap<ContentHash, VecDeque<&str>> = HashMap::new();
        for (path, entry) in &self.files {
            if let (FileStatus::Deleted, Some(old)) = (&entry.status, entry.old) {
                deleted.entry(old).or_default().push_back(path);
            }
        }
        let mut renamed: BTreeSet<&str> = BTreeSet::new();
        let mut listed: Vec<Listed<'_>> = Vec::with_capacity(self.files.len());
        for (path, entry) in &self.files {
            let from = (entry.status == FileStatus::Added)
                .then_some(entry.new)
                .flatten()
                .and_then(|new| deleted.get_mut(&new)?.pop_front());
            let Some(from) = from else {
                listed.push(Listed {
                    path,
                    status: entry.status.clone(),
                    old: entry.old,
                    new: entry.new,
                    computed: Arc::clone(&entry.computed),
                });
                continue;
            };
            renamed.insert(from);
            let mut computed = (*entry.computed).clone();
            computed.old = computed.new;
            computed.hunks.clear();
            computed.lines = computed
                .lines
                .map(|_| ensemblr_core::review::Lines::default());
            listed.push(Listed {
                path,
                status: FileStatus::Renamed {
                    from: from.to_owned(),
                },
                old: entry.new,
                new: entry.new,
                computed: Arc::new(computed),
            });
        }
        listed.retain(|file| !renamed.contains(file.path));
        listed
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
/// from it, by `git`'s request: the base the forge named, or else what the
/// merge commit says. `None` when `head` isn't the request's work: a branch
/// without commits of its own, or one moved onto its base since.
fn merged_base(
    repo: &Repository,
    git: &WorkspaceGit,
    head: ObjectId,
    tip: ObjectId,
) -> gix::Result<Option<ObjectId>> {
    let Some(request) = git.request.filter(|request| repo.has_object(request.head)) else {
        return Ok(None);
    };
    if read::merge_base(repo, head, request.head)? != Some(head) {
        return Ok(None);
    }
    match request.base.filter(|base| repo.has_object(*base)) {
        Some(base) => read::merge_base(repo, head, base),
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
pub(crate) mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};

    use ensemblr_core::BaseBranch;
    use ensemblr_protocol::{FileChange, FileStatus, LineCounts};
    use gix::ObjectId;

    use super::Stats;
    use super::side::LARGEST;
    use crate::git::read::tests::git;
    use crate::git::{RequestCommits, WorkspaceGit};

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
            request: None,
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
    fn a_staged_rename_is_one_file_and_a_crlf_checkout_is_no_change() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        fs::write(worktree.join(".gitattributes"), "*.crlf text eol=crlf\n").unwrap();
        fs::write(worktree.join("w.crlf"), "x\r\ny\r\n").unwrap();
        git(worktree, &["add", ".gitattributes", "w.crlf"]);
        git(worktree, &["commit", "--quiet", "--message", "crlf"]);
        git(worktree, &["mv", "a.txt", "moved.txt"]);

        let stats = Stats::uncommitted(&repo.git).unwrap();

        assert_eq!(
            stats.files(),
            [change(
                "moved.txt",
                FileStatus::Renamed {
                    from: "a.txt".to_owned()
                },
                Some((0, 0))
            )]
        );
        assert_eq!(stats.totals().files, 1);
    }

    #[test]
    fn two_identical_files_moved_together_are_two_renames() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        fs::write(worktree.join("p.txt"), "same\n").unwrap();
        fs::write(worktree.join("q.txt"), "same\n").unwrap();
        git(worktree, &["add", "p.txt", "q.txt"]);
        git(worktree, &["commit", "--quiet", "--message", "twins"]);
        git(worktree, &["mv", "p.txt", "r.txt"]);
        git(worktree, &["mv", "q.txt", "s.txt"]);

        let stats = Stats::uncommitted(&repo.git).unwrap();

        let rename = |path: &str, from: &str| {
            change(
                path,
                FileStatus::Renamed {
                    from: from.to_owned(),
                },
                Some((0, 0)),
            )
        };
        assert_eq!(
            stats.files(),
            [rename("r.txt", "p.txt"), rename("s.txt", "q.txt")]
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

    /// Commits `path` in the checkout at `dir`.
    ///
    /// Returns the new commit.
    fn commit(dir: &Path, path: &str) -> ObjectId {
        fs::write(dir.join(path), "new\n").unwrap();
        git(dir, &["add", path]);
        git(dir, &["commit", "--quiet", "--message", path]);
        tip(dir)
    }

    /// Returns the commit checked out at `dir`.
    fn tip(dir: &Path) -> ObjectId {
        let repo = crate::git::read::open(dir).unwrap();
        crate::git::read::head(&repo).unwrap().0
    }

    /// Merges `branch` into `repo`'s `main` with `how`, lands one more commit
    /// after it, and pushes, so `origin/main` has moved past the merge.
    fn land(repo: &Repo, branch: &str, how: &str) {
        git(&repo.root, &["merge", "--quiet", "--no-edit", how, branch]);
        commit(&repo.root, "later.txt");
        git(&repo.root, &["push", "--quiet", "origin", "main"]);
    }

    /// Returns the paths of the changes in `repo`'s worktree.
    fn changed_paths(repo: &Repo) -> Vec<String> {
        let stats = Stats::compute(&repo.git).unwrap();
        stats.files().into_iter().map(|file| file.path).collect()
    }

    #[test]
    fn a_branch_landed_by_a_merge_commit_keeps_its_changes() {
        let mut repo = repo("bach");
        commit(&repo.root, "before.txt");
        let head = commit(&repo.git.worktree, "mine.txt");
        land(&repo, "bach", "--no-ff");
        repo.git.request = Some(RequestCommits { head, base: None });

        assert_eq!(changed_paths(&repo), ["mine.txt"]);
    }

    #[test]
    fn a_merged_branch_that_took_its_base_in_shows_only_its_own_changes() {
        let mut repo = repo("bach");
        commit(&repo.git.worktree, "mine.txt");
        commit(&repo.root, "theirs.txt");
        git(
            &repo.git.worktree,
            &["merge", "--quiet", "--no-edit", "main"],
        );
        let head = tip(&repo.git.worktree);
        land(&repo, "bach", "--no-ff");
        repo.git.request = Some(RequestCommits { head, base: None });

        assert_eq!(changed_paths(&repo), ["mine.txt"]);
    }

    #[test]
    fn a_fast_forwarded_branch_keeps_its_changes_from_the_forges_base() {
        let mut repo = repo("bach");
        let base = tip(&repo.root);
        let head = commit(&repo.git.worktree, "mine.txt");
        land(&repo, "bach", "--ff-only");
        repo.git.request = Some(RequestCommits {
            head,
            base: Some(base),
        });

        assert_eq!(changed_paths(&repo), ["mine.txt"]);
    }

    #[test]
    fn a_branch_moved_onto_its_base_after_the_merge_has_no_changes() {
        let mut repo = repo("bach");
        let base = tip(&repo.root);
        let head = commit(&repo.git.worktree, "mine.txt");
        land(&repo, "bach", "--no-ff");
        git(
            &repo.git.worktree,
            &["reset", "--quiet", "--hard", "origin/main"],
        );
        repo.git.request = Some(RequestCommits {
            head,
            base: Some(base),
        });

        assert_eq!(changed_paths(&repo), Vec::<String>::new());
    }

    #[test]
    fn a_fresh_branch_its_base_merged_past_has_no_changes() {
        let repo = repo("bach");
        git(&repo.root, &["checkout", "--quiet", "-b", "other"]);
        commit(&repo.root, "other.txt");
        git(&repo.git.worktree, &["reset", "--quiet", "--hard", "other"]);
        git(&repo.root, &["checkout", "--quiet", "main"]);
        land(&repo, "other", "--no-ff");

        assert_eq!(changed_paths(&repo), Vec::<String>::new());
    }
}
