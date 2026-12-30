//! Git reads through gix, for the change stats and the watcher (phase 4,
//! Builder D).
//!
//! gix is pinned to 0.90.0 because its API moves between releases. These
//! are the calls the stats and the watcher need, and the tests below run
//! them against a real repository and worktree. Writes never come here:
//! they go through the `git` CLI (`git::cli`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gix::bstr::{BString, ByteSlice};
use gix::index::entry::Mode;
use gix::status::UntrackedFiles;
use gix::status::tree_index::TrackRenames;
use gix::worktree::stack::state::ignore::Source;
use gix::{AttributeStack, ObjectId, Repository, Tree};

/// Compares file times to the nanosecond, not to the second as git does.
///
/// Git can't tell a file as old as its index from one edited since, so a
/// status reads it and hashes it again. A checkout of thousands of files ends
/// in the second its index is written in, and stays that way until something
/// writes the index again: every status of a new Workspace read every file.
const NANOSECONDS: &str = "gitoxide.core.useNsec=true";

/// The repository of the worktree at `worktree`, whose status is as careful
/// as git's own.
///
/// # Errors
///
/// gix's error when there is none, or it can't be read.
pub(crate) fn open(worktree: &Path) -> gix::Result<Repository> {
    gix::open(worktree)
}

/// The repository of the worktree at `worktree`, for a count that is shown
/// and decides nothing. It compares file times to the nanosecond
/// ([`NANOSECONDS`]), so it can miss an edit that kept the file's size and put
/// back its time: what deletes, merges, discards or keeps by a status uses
/// [`open`].
///
/// # Errors
///
/// gix's error when there is none, or it can't be read.
pub(crate) fn open_to_show(worktree: &Path) -> gix::Result<Repository> {
    gix::open_opts(
        worktree,
        gix::open::Options::default().config_overrides([NANOSECONDS]),
    )
}

/// The fetch addresses of `remote` in `repo`: the configured one, then what
/// git's `url.<base>.insteadOf` makes of it when that differs. Empty without
/// such a remote or address.
///
/// # Errors
///
/// gix's error when the remote's section can't be read.
pub(crate) fn remote_urls(repo: &Repository, remote: &str) -> gix::Result<Vec<String>> {
    let Some(mut found) = repo
        .try_find_remote_without_url_rewrite(remote.as_bytes().as_bstr())
        .transpose()?
    else {
        return Ok(Vec::new());
    };
    let address = |found: &gix::Remote<'_>| {
        found
            .url(gix::remote::Direction::Fetch)
            .map(|url| url.to_bstring().to_string())
    };
    let configured = address(&found);
    if let Err(error) = found.rewrite_urls() {
        tracing::debug!(%error, remote, "couldn't apply insteadOf to the remote");
    }
    let mut urls: Vec<String> = configured.into_iter().chain(address(&found)).collect();
    urls.dedup();
    Ok(urls)
}

/// The commit `HEAD` points at, and the branch it names, without
/// `refs/heads/`, unless it is detached.
pub(crate) fn head(repo: &Repository) -> gix::Result<(ObjectId, Option<String>)> {
    let id = repo.head_id()?.detach();
    let branch = repo
        .head_name()?
        .map(|name| name.shorten().to_str_lossy().into_owned());
    Ok((id, branch))
}

/// Every local branch, without `refs/heads/`.
pub(crate) fn local_branches(repo: &Repository) -> gix::Result<Vec<String>> {
    repo.references()?
        .local_branches()?
        .map(|reference| reference.map(|reference| reference.name().shorten().to_string()))
        .collect()
}

/// The commit `revision` names: a branch, `origin/main`, or anything else
/// `git rev-parse` takes.
pub(crate) fn resolve(repo: &Repository, revision: &str) -> gix::Result<ObjectId> {
    Ok(repo.rev_parse_single(revision)?.detach())
}

/// The best common ancestor of `one` and `two`, if they have one.
pub(crate) fn merge_base(
    repo: &Repository,
    one: ObjectId,
    two: ObjectId,
) -> gix::Result<Option<ObjectId>> {
    Ok(repo.merge_base(one, two)?.map(gix::Id::detach))
}

/// Whether `tip` contains `commit` in `repo`; `None` when the graph can't be
/// read.
pub(crate) fn holds(repo: &Repository, tip: ObjectId, commit: ObjectId) -> Option<bool> {
    merge_base(repo, commit, tip)
        .ok()
        .map(|base| base == Some(commit))
}

/// Returns where `head` forked from the branch at `tip` before a merge commit
/// brought it in: its merge base with that merge's first parent. That is
/// `head` itself when `tip`'s first-parent line holds it, and `None` when
/// `tip` has nothing past `head`.
pub(crate) fn fork_before_merge(
    repo: &Repository,
    head: ObjectId,
    tip: ObjectId,
) -> gix::Result<Option<ObjectId>> {
    let line = repo
        .rev_walk([tip])
        .first_parent_only()
        .with_hidden([head])
        .all()?
        .map(|commit| commit.map(|commit| commit.id))
        .collect::<Result<Vec<_>, _>>()?;
    let cache = repo.commit_graph_if_enabled()?;
    let mut graph = repo.revision_graph(cache.as_ref());
    let (mut holding, mut end) = (0, line.len());
    while holding < end {
        let middle = holding + (end - holding) / 2;
        let Some(&at) = line.get(middle) else { break };
        let base = repo.merge_base_with_graph(head, at, &mut graph)?;
        if base.is_some_and(|base| base == head) {
            holding = middle + 1;
        } else {
            end = middle;
        }
    }
    let Some(&merge) = holding.checked_sub(1).and_then(|last| line.get(last)) else {
        return Ok(None);
    };
    let Some(before) = repo.find_commit(merge)?.parent_ids().next() else {
        return Ok(None);
    };
    let fork = repo.merge_base_with_graph(head, before.detach(), &mut graph)?;
    Ok(fork.map(gix::Id::detach))
}

/// How many commits `head` has that `base` hasn't, and `base` has that
/// `head` hasn't.
pub(crate) fn ahead_behind(
    repo: &Repository,
    head: ObjectId,
    base: ObjectId,
) -> gix::Result<(u32, u32)> {
    let only_in = |tip: ObjectId, hidden: ObjectId| -> gix::Result<u32> {
        repo.rev_walk([tip])
            .with_hidden([hidden])
            .all()?
            .try_fold(0_u32, |count, commit| {
                commit.map(|_| count.saturating_add(1))
            })
    };
    Ok((only_in(head, base)?, only_in(base, head)?))
}

/// The files that differ between the trees of commits `old` and `new`,
/// relative to the repository and `/`-separated; a moved one is both its
/// paths, whatever git's config says about renames.
pub(crate) fn changed_between(
    repo: &Repository,
    old: ObjectId,
    new: ObjectId,
) -> gix::Result<Vec<String>> {
    let old = repo.find_commit(old)?.tree()?;
    let new = repo.find_commit(new)?.tree()?;
    Ok(repo
        .diff_tree_to_tree(&old, &new, Some(gix::diff::Options::default()))?
        .iter()
        .filter(|change| !change.entry_mode().is_tree())
        .map(|change| change.location().to_str_lossy().into_owned())
        .collect())
}

/// The paths `git status` shows: staged, unstaged, and untracked files one
/// by one, never ignored ones. A rename is both its paths: renames aren't
/// tracked here (the stats pair them).
pub(crate) fn status_paths(repo: &Repository) -> gix::Result<Vec<String>> {
    repo.status(gix::progress::Discard)?
        .tree_index_track_renames(TrackRenames::Disabled)
        .index_worktree_rewrites(None)
        .untracked_files(UntrackedFiles::Files)
        .into_iter(Vec::<BString>::new())?
        .map(|item| item.map(|item| item.location().to_str_lossy().into_owned()))
        .collect()
}

/// The tree of commit `id`.
pub(crate) fn tree(repo: &Repository, id: ObjectId) -> gix::Result<Tree<'_>> {
    repo.find_commit(id)?.tree()
}

/// What a tree holds at a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Held {
    /// A file or a symbolic link: its blob, and the blob's size.
    Blob {
        /// The blob.
        id: ObjectId,
        /// Its size in bytes.
        size: u64,
    },
    /// A directory, or a submodule's commit.
    Other,
}

/// What `tree` holds at `path`, relative and `/`-separated, if anything.
pub(crate) fn held(repo: &Repository, tree: &Tree<'_>, path: &str) -> gix::Result<Option<Held>> {
    let Some(entry) = tree.lookup_entry_by_path(path)? else {
        return Ok(None);
    };
    if !entry.mode().is_blob_or_symlink() {
        return Ok(Some(Held::Other));
    }
    let id = entry.object_id();
    let size = repo.find_header(id)?.size();
    Ok(Some(Held::Blob { id, size }))
}

/// The bytes of blob `id`.
pub(crate) fn blob(repo: &Repository, id: ObjectId) -> gix::Result<Vec<u8>> {
    Ok(repo.find_blob(id)?.take_data())
}

/// The worktree's index, or an empty one if it has none yet.
pub(crate) fn index(repo: &Repository) -> gix::Result<gix::worktree::Index> {
    repo.index_or_empty()
}

/// Whether `index` tracks `path`, relative to the worktree.
pub(crate) fn tracked(index: &gix::worktree::Index, path: &Path) -> bool {
    gix::path::into_bstr(path).is_ok_and(|path| index.entry_by_path(&path).is_some())
}

/// What git leaves out of a worktree: what its `.gitignore` files,
/// `info/exclude` and `core.excludesFile` ignore, less what is tracked, and
/// other repositories inside it. Directories are looked up once each.
pub(crate) struct Ignores<'repo> {
    stack: AttributeStack<'repo>,
    index: gix::worktree::Index,
    worktree: PathBuf,
    directories: HashMap<PathBuf, bool>,
}

impl<'repo> Ignores<'repo> {
    /// The rules of `repo`'s worktree as they are now.
    pub(crate) fn new(repo: &'repo Repository) -> gix::Result<Self> {
        let index = index(repo)?;
        let stack = repo.excludes(&index, None, Source::WorktreeThenIdMappingIfNotSkipped)?;
        Ok(Self {
            stack,
            index,
            worktree: repo.workdir().map(Path::to_path_buf).unwrap_or_default(),
            directories: HashMap::new(),
        })
    }

    /// Whether git leaves out `path`, relative to the worktree, because it
    /// or a directory above it is ignored. A tracked file is never left out,
    /// and nor is a directory that holds one. `is_dir` says what `path` is.
    pub(crate) fn ignores(&mut self, path: &Path, is_dir: bool) -> bool {
        if is_dir {
            return self.within_ignored(path) && !self.holds_tracked(path);
        }
        if path.as_os_str().is_empty() || tracked(&self.index, path) {
            return false;
        }
        path.parent()
            .is_some_and(|parent| self.within_ignored(parent))
            || self.excluded(path, Mode::FILE)
    }

    /// Whether the directory `path`, or one above it, is ignored.
    fn within_ignored(&mut self, path: &Path) -> bool {
        let mut above = PathBuf::new();
        path.components().any(|part| {
            above.push(part);
            self.directory(&above)
        })
    }

    /// Whether the index tracks a file under the directory `path`.
    fn holds_tracked(&self, path: &Path) -> bool {
        gix::path::into_bstr(path).is_ok_and(|path| {
            let mut prefix = path.into_owned();
            prefix.push(b'/');
            self.index.prefixed_entries(prefix.as_ref()).is_some()
        })
    }

    /// Whether the rules ignore the directory `path`, or it is another
    /// repository; looked up once.
    fn directory(&mut self, path: &Path) -> bool {
        if let Some(&ignored) = self.directories.get(path) {
            return ignored;
        }
        let ignored =
            self.excluded(path, Mode::DIR) || self.worktree.join(path).join(".git").exists();
        self.directories.insert(path.to_path_buf(), ignored);
        ignored
    }

    /// Whether a rule excludes `path`, looked up as `mode` says it is. A
    /// rule that can't be read leaves the path in: one batch too many beats a
    /// change that never shows.
    fn excluded(&mut self, path: &Path, mode: Mode) -> bool {
        self.stack
            .at_path(path, Some(mode))
            .is_ok_and(|platform| platform.is_excluded())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fs::{self, File, FileTimes};
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, SystemTime};

    use super::{
        Held, Ignores, ahead_behind, changed_between, head, held, local_branches, merge_base, open,
        open_to_show, resolve, status_paths, tree,
    };

    /// Runs `git args` in `dir` with [`crate::GIT_ENV`] and none of
    /// Ensemblr's variables (ADR 0106), which must succeed → what it
    /// printed, trimmed.
    pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
        let mut command = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
                command.env_remove(name);
            }
        }
        let output = command
            .current_dir(dir)
            .args(args)
            .envs(crate::GIT_ENV)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    #[test]
    fn gix_reads_what_the_change_stats_need() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("repo");
        let worktree = temp.path().join("bach");
        fs::create_dir(&root).unwrap();
        git(&root, &["init", "--quiet", "--initial-branch", "main"]);
        fs::write(root.join("a.txt"), "one\n").unwrap();
        fs::write(root.join(".gitignore"), "ignored/\n").unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "--quiet", "--message", "first"]);
        git(
            &root,
            &[
                "worktree", "add", "--quiet", "-b", "feature", "../bach", "main",
            ],
        );
        fs::write(worktree.join("a.txt"), "one\ntwo\n").unwrap();
        git(
            &worktree,
            &["commit", "--quiet", "--all", "--message", "two"],
        );
        fs::write(root.join("b.txt"), "b\n").unwrap();
        git(&root, &["add", "b.txt"]);
        git(&root, &["commit", "--quiet", "--message", "b"]);
        fs::write(worktree.join("a.txt"), "one\nthree\n").unwrap();
        fs::write(worktree.join("u.txt"), "u\n").unwrap();
        fs::create_dir(worktree.join("ignored")).unwrap();
        fs::write(worktree.join("ignored/x"), "x\n").unwrap();

        let repo = open(&worktree).unwrap();
        // gix doesn't normalise these: `common_dir` is `<git_dir>/../..`.
        let real = |path: &Path| fs::canonicalize(path).unwrap();
        assert_eq!(real(repo.workdir().unwrap()), real(&worktree));
        assert_eq!(
            real(repo.git_dir()),
            real(&root.join(".git/worktrees/bach"))
        );
        assert_eq!(real(repo.common_dir()), real(&root.join(".git")));

        let (tip, branch) = head(&repo).unwrap();
        assert_eq!(branch.as_deref(), Some("feature"));
        assert_eq!(local_branches(&repo).unwrap(), ["feature", "main"]);

        let main = resolve(&repo, "main").unwrap();
        let base = merge_base(&repo, tip, main).unwrap().unwrap();
        assert_eq!(base, resolve(&repo, "main~1").unwrap());
        assert_eq!(ahead_behind(&repo, tip, main).unwrap(), (1, 1));
        assert_eq!(changed_between(&repo, base, tip).unwrap(), ["a.txt"]);

        let mut changed = status_paths(&repo).unwrap();
        changed.sort();
        assert_eq!(changed, ["a.txt", "u.txt"]);

        let base = tree(&repo, base).unwrap();
        assert!(matches!(
            held(&repo, &base, "a.txt").unwrap(),
            Some(Held::Blob { size: 4, .. })
        ));
        assert_eq!(held(&repo, &base, "u.txt").unwrap(), None);
    }

    /// Gives the file at `path` the modification time `millis` into `second`.
    fn touch(path: &Path, second: SystemTime, millis: u64) {
        let times = FileTimes::new().set_modified(second + Duration::from_millis(millis));
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_times(times)
            .unwrap();
    }

    /// A checkout often ends in the second its index is written in. An edit
    /// that keeps the file's size and time tells the two cases apart, as
    /// nothing but the content gives it away: before the index, the content
    /// isn't read; after it, it is. What decides over the worktree reads it
    /// both times, as git does.
    #[test]
    fn only_a_file_newer_than_the_index_is_read_for_a_status_to_show() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let second = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let file = root.join("a.txt");
        git(root, &["init", "--quiet", "--initial-branch", "main"]);
        git(root, &["config", "core.trustctime", "false"]);
        for (written, changed) in [(100, Vec::<String>::new()), (500, vec!["a.txt".to_owned()])] {
            fs::write(&file, "one\n").unwrap();
            touch(&file, second, written);
            git(root, &["add", "a.txt"]);
            git(
                root,
                &["commit", "--quiet", "--allow-empty", "--message", "a"],
            );
            touch(&root.join(".git/index"), second, 400);
            fs::write(&file, "two\n").unwrap();
            touch(&file, second, written);

            assert_eq!(status_paths(&open_to_show(root).unwrap()).unwrap(), changed);
            assert_eq!(status_paths(&open(root).unwrap()).unwrap(), ["a.txt"]);
        }
    }

    #[test]
    fn changed_between_names_both_paths_of_a_moved_and_edited_file() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        git(root, &["init", "--quiet", "--initial-branch", "main"]);
        fs::create_dir(root.join("dir")).unwrap();
        fs::write(root.join("dir/old.txt"), "1\n2\n3\n4\n5\n").unwrap();
        git(root, &["add", "dir"]);
        git(root, &["commit", "--quiet", "--message", "old"]);
        git(root, &["mv", "dir/old.txt", "new.txt"]);
        fs::write(root.join("new.txt"), "1\n2\n3\n4\nfive\n").unwrap();
        git(root, &["commit", "--quiet", "--all", "--message", "new"]);

        let repo = open(root).unwrap();
        let old = resolve(&repo, "HEAD~1").unwrap();
        let new = resolve(&repo, "HEAD").unwrap();

        let mut changed = changed_between(&repo, old, new).unwrap();
        changed.sort();
        assert_eq!(changed, ["dir/old.txt", "new.txt"]);
    }

    #[test]
    fn ignores_leave_out_what_git_leaves_out() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        git(root, &["init", "--quiet", "--initial-branch", "main"]);
        fs::write(root.join(".gitignore"), "node_modules/\n*.log\n").unwrap();
        fs::write(root.join("kept.log"), "tracked anyway\n").unwrap();
        git(root, &["add", "--force", ".gitignore", "kept.log"]);
        git(root, &["commit", "--quiet", "--message", "first"]);
        fs::create_dir_all(root.join("vendor/other/.git")).unwrap();

        let repo = open(root).unwrap();
        let mut ignores = Ignores::new(&repo).unwrap();

        assert!(ignores.ignores(Path::new("node_modules"), true));
        assert!(ignores.ignores(Path::new("node_modules/left-pad/index.js"), false));
        assert!(ignores.ignores(Path::new("debug.log"), false));
        assert!(ignores.ignores(Path::new("vendor/other/file"), false));
        assert!(!ignores.ignores(Path::new("kept.log"), false));
        assert!(!ignores.ignores(Path::new("src/main.rs"), false));
        assert!(!ignores.ignores(Path::new("vendor"), true));
    }

    #[test]
    fn a_tracked_file_in_an_ignored_directory_is_not_left_out() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        git(root, &["init", "--quiet", "--initial-branch", "main"]);
        fs::write(root.join(".gitignore"), "build/\n").unwrap();
        fs::create_dir_all(root.join("build/cache")).unwrap();
        fs::write(root.join("build/keep.txt"), "tracked anyway\n").unwrap();
        git(root, &["add", "--force", ".gitignore", "build/keep.txt"]);
        git(root, &["commit", "--quiet", "--message", "first"]);

        let repo = open(root).unwrap();
        let mut ignores = Ignores::new(&repo).unwrap();

        assert!(!ignores.ignores(Path::new("build"), true));
        assert!(!ignores.ignores(Path::new("build/keep.txt"), false));
        assert!(ignores.ignores(Path::new("build/out.o"), false));
        assert!(ignores.ignores(Path::new("build/cache"), true));
    }
}
