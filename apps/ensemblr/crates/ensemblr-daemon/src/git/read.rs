//! Git reads through gix, for the change stats (phase 4, Builder D).
//!
//! gix is pinned to 0.90.0 because its API moves between releases. These
//! are the calls the stats need, and the test below runs each against a
//! real repository and worktree. Writes never come here: they go through
//! the `git` CLI (`git::cli`).
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "step 0: the change stats call these")
)]

use std::path::Path;

use gix::bstr::{BString, ByteSlice};
use gix::diff::blob::{Algorithm, Diff, InternedInput};
use gix::status::UntrackedFiles;
use gix::{ObjectId, Repository};

/// The repository of the worktree at `worktree`.
pub(crate) fn open(worktree: &Path) -> gix::Result<Repository> {
    gix::open(worktree)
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

/// The paths that differ between the trees of commits `old` and `new`,
/// relative to the repository and `/`-separated.
pub(crate) fn changed_between(
    repo: &Repository,
    old: ObjectId,
    new: ObjectId,
) -> gix::Result<Vec<String>> {
    let old = repo.find_commit(old)?.tree()?;
    let new = repo.find_commit(new)?.tree()?;
    Ok(repo
        .diff_tree_to_tree(&old, &new, None)?
        .iter()
        .map(|change| change.location().to_str_lossy().into_owned())
        .collect())
}

/// The paths `git status` shows: staged, unstaged, and untracked files one
/// by one, never ignored ones.
pub(crate) fn status_paths(repo: &Repository) -> gix::Result<Vec<String>> {
    repo.status(gix::progress::Discard)?
        .untracked_files(UntrackedFiles::Files)
        .into_iter(Vec::<BString>::new())?
        .map(|item| item.map(|item| item.location().to_str_lossy().into_owned()))
        .collect()
}

/// The lines added and removed going from `before` to `after`.
pub(crate) fn line_counts(before: &[u8], after: &[u8]) -> (u32, u32) {
    let input = InternedInput::new(before, after);
    let diff = Diff::compute(Algorithm::Histogram, &input);
    (diff.count_additions(), diff.count_removals())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use super::{
        ahead_behind, changed_between, head, line_counts, local_branches, merge_base, open,
        resolve, status_paths,
    };

    /// Runs `git` in `dir` with no user or system config and none of
    /// Ensemblr's variables (ADR 0106).
    fn git(dir: &Path, args: &[&str]) {
        let mut command = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
                command.env_remove(name);
            }
        }
        let status = command
            .current_dir(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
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

        assert_eq!(line_counts(b"one\n", b"one\nthree\n"), (1, 0));
        assert_eq!(line_counts(b"one\ntwo\n", b"one\nthree\n"), (1, 1));
    }
}
