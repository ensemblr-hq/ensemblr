//! Worktree writes and Child worktree merge operations.

#[cfg(test)]
use super::fetch_command;
use super::{IDENTITY, git, output, real, run, succeeded};
use crate::config::Config;
use ensemblr_core::BranchName;
use ensemblr_core::branch::{Placement, WorktreeEntry};
use ensemblr_protocol::{Failure, GitCommand};
use std::ffi::OsStr;
use std::path::Path;

/// Every worktree of the repository at `repo`, its own checkout first.
pub(crate) async fn worktree_list(
    config: &Config,
    repo: &Path,
) -> Result<Vec<WorktreeEntry>, Failure> {
    let stdout = run(
        config,
        repo,
        ["worktree", "list", "--porcelain"],
        GitCommand::WorktreeList,
    )
    .await?;
    Ok(parse_worktrees(&String::from_utf8_lossy(&stdout)))
}

/// `git worktree list --porcelain`, read.
fn parse_worktrees(text: &str) -> Vec<WorktreeEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            entries.push(WorktreeEntry {
                path: real(path),
                branch: None,
            });
        } else if let Some(branch) = line.strip_prefix("branch ")
            && let Some(entry) = entries.last_mut()
        {
            entry.branch = Some(
                branch
                    .strip_prefix("refs/heads/")
                    .unwrap_or(branch)
                    .to_owned(),
            );
        }
    }
    entries
}

/// `git worktree add` of `branch` at `path`, placed as `placement` says.
pub(crate) async fn worktree_add(
    config: &Config,
    repo: &Path,
    path: &Path,
    branch: &BranchName,
    placement: &Placement,
) -> Result<(), Failure> {
    let mut args: Vec<&OsStr> = vec![
        OsStr::new("worktree"),
        OsStr::new("add"),
        OsStr::new("--quiet"),
    ];
    match placement {
        Placement::Create { fork_ref } => {
            args.extend(["--no-track", "-b", branch.as_str()].map(OsStr::new));
            args.extend([path.as_os_str(), OsStr::new(fork_ref)]);
        }
        Placement::Checkout => args.extend([path.as_os_str(), OsStr::new(branch.as_str())]),
        Placement::Track { remote_ref } => {
            args.extend(["--track", "-b", branch.as_str()].map(OsStr::new));
            args.extend([path.as_os_str(), OsStr::new(remote_ref)]);
        }
    }
    run(config, repo, args, GitCommand::WorktreeAdd)
        .await
        .map(|_| ())
}

/// `git worktree remove --force <path>`.
pub(crate) async fn worktree_remove(
    config: &Config,
    repo: &Path,
    path: &Path,
) -> Result<(), Failure> {
    run(
        config,
        repo,
        [
            OsStr::new("worktree"),
            OsStr::new("remove"),
            OsStr::new("--force"),
            path.as_os_str(),
        ],
        GitCommand::WorktreeRemove,
    )
    .await
    .map(|_| ())
}

/// `git worktree prune`: forgets worktrees whose folder is gone.
pub(crate) async fn worktree_prune(config: &Config, repo: &Path) -> Result<(), Failure> {
    run(
        config,
        repo,
        ["worktree", "prune"],
        GitCommand::WorktreePrune,
    )
    .await
    .map(|_| ())
}

/// `git worktree add --no-track -b <branch> <path> <start>` for a Child
/// worktree (ADR 0205). A refusal answers with git's own message, which the
/// app shows.
pub(crate) async fn worktree_add_child(
    config: &Config,
    repo: &Path,
    path: &Path,
    branch: &BranchName,
    start: &str,
) -> Result<(), Failure> {
    let mut command = git(config, repo, &[]);
    command
        .args(["worktree", "add", "--quiet", "--no-track", "-b"])
        .arg(branch.as_str())
        .arg(path)
        .arg(start);
    let ran = output(command, GitCommand::WorktreeAdd).await?;
    if ran.status == Some(0) {
        return Ok(());
    }
    tracing::warn!(status = ?ran.status, stderr = %ran.stderr.trim(), "git refused to cut a Child worktree");
    Err(Failure::WorktreeCutRefused {
        message: ran.stderr.trim().to_owned(),
    })
}

/// What `git merge-tree --write-tree` made of two commits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Merging {
    /// They merge cleanly into this tree.
    Clean(String),
    /// They conflict in these files; nothing was changed.
    Conflicts(Vec<String>),
}

/// `git merge-tree --write-tree --name-only -z <ours> <theirs>`: the merge
/// of two commits as a tree, or the files that conflict. It writes objects
/// only, never a ref or a checkout.
pub(crate) async fn merge_tree(
    config: &Config,
    repo: &Path,
    ours: &str,
    theirs: &str,
) -> Result<Merging, Failure> {
    let what = GitCommand::Read;
    // `C`: the conflict listing is read as git writes it in English.
    let mut command = git(config, repo, &[("LC_ALL", "C")]);
    command.args([
        "merge-tree",
        "--write-tree",
        "--name-only",
        "--no-messages",
        "-z",
        ours,
        theirs,
    ]);
    let ran = output(command, what).await?;
    match ran.status {
        Some(0 | 1) => Ok(parse_merge_tree(&ran.stdout, ran.status == Some(1))),
        status => {
            tracing::warn!(?status, stderr = %ran.stderr.trim(), "git merge-tree failed");
            Err(Failure::GitFailed {
                command: what,
                status,
            })
        }
    }
}

/// The tree and the conflicted files of `git merge-tree -z --name-only`'s
/// output: `<tree> NUL <file> NUL ... NUL`.
fn parse_merge_tree(stdout: &[u8], conflicted: bool) -> Merging {
    let text = String::from_utf8_lossy(stdout);
    let mut parts = text.split('\0');
    let tree = parts.next().unwrap_or_default().trim().to_owned();
    if !conflicted {
        return Merging::Clean(tree);
    }
    let mut files: Vec<String> = Vec::new();
    for file in parts.take_while(|part| !part.is_empty()) {
        if !files.iter().any(|seen| seen == file) {
            files.push(file.to_owned());
        }
    }
    Merging::Conflicts(files)
}

/// `git commit-tree <tree> -p <parent>...` with `message`, unsigned and by
/// Ensemblr: the commit's id. Writes an object, never a ref.
pub(crate) async fn commit_tree(
    config: &Config,
    repo: &Path,
    tree: &str,
    parents: &[&str],
    message: &str,
) -> Result<String, Failure> {
    let what = GitCommand::Snapshot;
    let mut command = git(config, repo, &IDENTITY);
    command.args(["commit-tree", "--no-gpg-sign"]);
    for parent in parents {
        command.args(["-p", parent]);
    }
    command.args(["-m", message, tree]);
    let made = succeeded(output(command, what).await?, what)?;
    Ok(String::from_utf8_lossy(&made).trim().to_owned())
}

/// How a fast-forward of the root worktree ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FastForward {
    /// The branch and the files moved.
    Done,
    /// git refused, with nothing changed, because the files it names would
    /// be overwritten: uncommitted changes, or untracked files in the way.
    Blocked(Vec<String>),
}

/// `git merge --ff-only <commit>` in `worktree`.
pub(crate) async fn fast_forward(
    config: &Config,
    worktree: &Path,
    commit: &str,
) -> Result<FastForward, Failure> {
    let what = GitCommand::UpdateRef;
    // `C`: `overwritten` reads git's English message. Ignored files in the
    // way block the merge too, as untracked ones do.
    let mut command = git(config, worktree, &[("LC_ALL", "C")]);
    command.args([
        "merge",
        "--ff-only",
        "--no-overwrite-ignore",
        "--quiet",
        commit,
    ]);
    let ran = output(command, what).await?;
    if ran.status == Some(0) {
        return Ok(FastForward::Done);
    }
    let files = overwritten(&ran.stderr);
    if files.is_empty() {
        tracing::warn!(status = ?ran.status, stderr = %ran.stderr.trim(), "git couldn't fast-forward the root");
        return Err(Failure::GitFailed {
            command: what,
            status: ran.status,
        });
    }
    Ok(FastForward::Blocked(files))
}

/// The files under a "would be overwritten" heading of git's message: the
/// tab-indented lines that follow it.
fn overwritten(stderr: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut listing = false;
    for line in stderr.lines() {
        if line.contains("would be overwritten") {
            listing = true;
        } else if listing && let Some(file) = line.strip_prefix('\t') {
            files.push(file.trim().to_owned());
        } else {
            listing = false;
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};

    use ensemblr_core::paths::Places;

    use super::{Merging, fetch_command, overwritten, parse_merge_tree, parse_worktrees};
    use crate::config::Config;

    #[test]
    fn a_background_fetch_never_opens_a_passphrase_dialog() {
        let config = Config::new(Places::under(&PathBuf::from("/nowhere"))).without_file_watching();
        let command = fetch_command(&config, Path::new("/nowhere/repo"), "origin", "main");
        let envs: Vec<_> = command.as_std().get_envs().collect();

        assert!(envs.contains(&(OsStr::new("GIT_ASKPASS"), Some(OsStr::new("")))));
        assert!(envs.contains(&(OsStr::new("SSH_ASKPASS_REQUIRE"), Some(OsStr::new("never")))));
        assert!(envs.contains(&(OsStr::new("GIT_TERMINAL_PROMPT"), Some(OsStr::new("0")))));
    }

    #[test]
    fn worktrees_are_read_with_their_branches() {
        let text = "worktree /nowhere/root\nHEAD 1234\nbranch refs/heads/work\n\n\
                    worktree /nowhere/bach\nHEAD 5678\ndetached\n\n";

        let entries = parse_worktrees(text);

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path, PathBuf::from("/nowhere/root"));
        assert_eq!(entries[0].branch.as_deref(), Some("work"));
        assert_eq!(entries[1].branch, None);
    }

    #[test]
    fn a_clean_merge_tree_is_just_its_tree() {
        let merged = parse_merge_tree(b"abc123\0", false);

        assert_eq!(merged, Merging::Clean("abc123".to_owned()));
    }

    #[test]
    fn a_conflicted_merge_tree_names_each_file_once() {
        let merged = parse_merge_tree(b"abc123\0src/a.rs\0b.txt\0src/a.rs\0\0", true);

        assert_eq!(
            merged,
            Merging::Conflicts(vec!["src/a.rs".to_owned(), "b.txt".to_owned()])
        );
    }

    #[test]
    fn the_files_a_merge_would_overwrite_are_read_from_gits_message() {
        let stderr = "error: Your local changes to the following files would be overwritten by merge:\n\ta.txt\n\tdir/b.txt\nPlease commit your changes or stash them before you merge.\nAborting\n";

        assert_eq!(overwritten(stderr), vec!["a.txt", "dir/b.txt"]);
        assert_eq!(
            overwritten("fatal: Not possible to fast-forward, aborting.\n"),
            Vec::<String>::new()
        );
    }
}
