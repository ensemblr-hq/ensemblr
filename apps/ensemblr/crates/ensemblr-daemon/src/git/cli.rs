//! Git writes, through the `git` CLI and `spawn::command`: `worktree
//! add|remove|list|prune`, `branch`, `fetch`, `update-ref`, `ls-files`,
//! `check-ignore`, and the archive snapshot through a temporary index
//! (phase 4, Builder C).
//!
//! Every command runs with `Config::git_env` on top of the daemon's
//! environment, and without the variables that would point git at another
//! repository. Nothing here merges, resets, stashes or moves a checkout's
//! `HEAD`: the root clone's base branch only moves by `update-ref` with its
//! old value (`update_ref`), and the snapshot never touches the
//! Workspace's own index.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_core::BranchName;
use ensemblr_core::branch::{Placement, WorktreeEntry};
use ensemblr_protocol::{Failure, GitCommand};
use tokio::io::AsyncWriteExt as _;
use tokio::process::Command;

use crate::config::Config;
use crate::spawn;

/// Variables that would point git somewhere other than the directory it
/// runs in, which the daemon may have inherited from a hook.
const ELSEWHERE: [&str; 8] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_PREFIX",
    "GIT_NAMESPACE",
];

/// Who Ensemblr's own commits are by (archive snapshots, child worktree
/// merges, checkpoints), unless `Config::git_env` says.
///
/// `howdy@ensemblr.dev` is Ensemblr's GitHub account, so a pushed commit
/// links to it instead of showing an unknown `localhost` author.
pub(crate) const IDENTITY: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Ensemblr"),
    ("GIT_AUTHOR_EMAIL", "howdy@ensemblr.dev"),
    ("GIT_COMMITTER_NAME", "Ensemblr"),
    ("GIT_COMMITTER_EMAIL", "howdy@ensemblr.dev"),
];

/// How a command ended.
struct Ran {
    status: Option<i32>,
    stdout: Vec<u8>,
    stderr: String,
}

/// `git` in `dir`, with `defaults` under `Config::git_env` (phase 10's
/// commands start here too, through `review::run`).
pub(crate) fn git(config: &Config, dir: &Path, defaults: &[(&str, &str)]) -> Command {
    let mut command = spawn::command(config, &config.git);
    for name in ELSEWHERE {
        command.env_remove(name);
    }
    command
        .current_dir(dir)
        .envs(defaults.iter().copied())
        .envs(config.git_env.iter().map(|(name, value)| (name, value)));
    command
}

async fn output(mut command: Command, what: GitCommand) -> Result<Ran, Failure> {
    let output = command.output().await.map_err(|error| {
        tracing::warn!(%error, ?what, "couldn't start git");
        Failure::GitFailed {
            command: what,
            status: None,
        }
    })?;
    Ok(Ran {
        status: output.status.code(),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Its output, if `ran` exited 0; else `what` failed.
fn succeeded(ran: Ran, what: GitCommand) -> Result<Vec<u8>, Failure> {
    if ran.status == Some(0) {
        Ok(ran.stdout)
    } else {
        tracing::warn!(?what, status = ?ran.status, stderr = %ran.stderr.trim(), "git failed");
        Err(Failure::GitFailed {
            command: what,
            status: ran.status,
        })
    }
}

/// Runs `git args` in `dir`; its output when it exits 0.
async fn run<I, S>(
    config: &Config,
    dir: &Path,
    args: I,
    what: GitCommand,
) -> Result<Vec<u8>, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = git(config, dir, &[]);
    command.args(args);
    succeeded(output(command, what).await?, what)
}

/// Runs a read whose failure means "no such thing": its first line, or
/// `None` when it exits non-zero.
async fn read_line<I, S>(config: &Config, dir: &Path, args: I) -> Result<Option<String>, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = git(config, dir, &[]);
    command.args(args);
    let ran = output(command, GitCommand::Read).await?;
    Ok((ran.status == Some(0)).then(|| {
        String::from_utf8_lossy(&ran.stdout)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    }))
}

/// A path git printed, canonicalised when it exists.
fn real(path: &str) -> PathBuf {
    let path = PathBuf::from(path);
    fs::canonicalize(&path).unwrap_or(path)
}

/// Where a path's repository is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Discovered {
    /// The checkout's root, unless the repository is bare.
    pub(crate) toplevel: Option<PathBuf>,
    /// This checkout's git directory.
    pub(crate) git_dir: PathBuf,
    /// The repository's git directory, shared by its worktrees.
    pub(crate) common_dir: PathBuf,
}

/// The repository `path` is in, or `None` when it is in none.
pub(crate) async fn discover(config: &Config, path: &Path) -> Result<Option<Discovered>, Failure> {
    let mut command = git(config, path, &[]);
    command.args([
        "rev-parse",
        "--path-format=absolute",
        "--git-dir",
        "--git-common-dir",
        "--is-bare-repository",
    ]);
    let ran = output(command, GitCommand::Read).await?;
    if ran.status != Some(0) {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&ran.stdout).into_owned();
    let mut lines = text.lines();
    let (Some(git_dir), Some(common_dir), Some(bare)) = (lines.next(), lines.next(), lines.next())
    else {
        return Ok(None);
    };
    let toplevel = if bare == "true" {
        None
    } else {
        read_line(config, path, ["rev-parse", "--show-toplevel"])
            .await?
            .map(|line| real(&line))
    };
    Ok(Some(Discovered {
        toplevel,
        git_dir: real(git_dir),
        common_dir: real(common_dir),
    }))
}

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

/// The first line `git --version` prints.
pub(crate) async fn version(config: &Config) -> Option<String> {
    let mut command = git(config, Path::new("."), &[]);
    command.arg("--version");
    let ran = output(command, GitCommand::Read).await.ok()?;
    (ran.status == Some(0))
        .then(|| {
            String::from_utf8_lossy(&ran.stdout)
                .lines()
                .next()
                .map(str::to_owned)
        })
        .flatten()
}

/// `git branch -m <old> <new>`, which moves every worktree on it too.
pub(crate) async fn branch_rename(
    config: &Config,
    repo: &Path,
    old: &BranchName,
    new: &BranchName,
) -> Result<(), Failure> {
    run(
        config,
        repo,
        ["branch", "-m", "--", old.as_str(), new.as_str()],
        GitCommand::Branch,
    )
    .await
    .map(|_| ())
}

/// `git branch -D <branch>`.
pub(crate) async fn branch_delete(
    config: &Config,
    repo: &Path,
    branch: &BranchName,
) -> Result<(), Failure> {
    run(
        config,
        repo,
        ["branch", "-D", "--", branch.as_str()],
        GitCommand::Branch,
    )
    .await
    .map(|_| ())
}

/// Why a fetch didn't happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FetchFailed {
    /// It took longer than allowed: the remote is out of reach.
    TimedOut,
    /// Git failed.
    Failed,
}

/// What a fetch runs with on top of the daemon's quiet environment: no
/// askpass helper, git's or ssh's, so a key the agent doesn't hold fails
/// the fetch instead of opening a passphrase dialog. Every fetch runs in
/// the background, for a base refresh or a bundle, never because the
/// user asked for one. Not in `spawn::QUIET`: terminals strip those, and a
/// terminal keeps the user's own `GIT_ASKPASS`. An agent's own dialog,
/// such as gpg-agent's pinentry, isn't ssh's to stop: what keeps git off
/// that one is `spawn::adopt_login_environment`.
const NO_ASKPASS: [(&str, &str); 2] = [("GIT_ASKPASS", ""), ("SSH_ASKPASS_REQUIRE", "never")];

/// The `git fetch` of `refspec` from `remote`.
fn fetch_command(config: &Config, repo: &Path, remote: &str, refspec: &str) -> Command {
    let mut command = git(config, repo, &[]);
    command.envs(NO_ASKPASS).args([
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-write-fetch-head",
        "--",
        remote,
        refspec,
    ]);
    command
}

/// Fetches `branch` from `remote` into `refs/remotes/<remote>/<branch>`,
/// giving up after `timeout`.
pub(crate) async fn fetch(
    config: &Config,
    repo: &Path,
    remote: &str,
    branch: &str,
    timeout: Duration,
) -> Result<(), FetchFailed> {
    let refspec = format!("+refs/heads/{branch}:refs/remotes/{remote}/{branch}");
    fetched(fetch_command(config, repo, remote, &refspec), timeout).await
}

/// Fetches what `reference` names on `remote` without writing a ref for it,
/// giving up after `timeout`.
///
/// # Errors
///
/// [`FetchFailed`].
pub(crate) async fn fetch_unreferenced(
    config: &Config,
    repo: &Path,
    remote: &str,
    reference: &str,
    timeout: Duration,
) -> Result<(), FetchFailed> {
    fetched(fetch_command(config, repo, remote, reference), timeout).await
}

/// Runs the fetch `command`, giving up after `timeout`.
///
/// # Errors
///
/// [`FetchFailed`].
async fn fetched(command: Command, timeout: Duration) -> Result<(), FetchFailed> {
    match tokio::time::timeout(timeout, output(command, GitCommand::Fetch)).await {
        Err(_) => Err(FetchFailed::TimedOut),
        Ok(Err(_)) => Err(FetchFailed::Failed),
        Ok(Ok(ran)) => succeeded(ran, GitCommand::Fetch)
            .map(|_| ())
            .map_err(|_| FetchFailed::Failed),
    }
}

/// `git update-ref <name> <new> [<old>]`: with `old`, only while `name`
/// still points there.
pub(crate) async fn update_ref(
    config: &Config,
    repo: &Path,
    name: &str,
    new: &str,
    old: Option<&str>,
) -> Result<(), Failure> {
    let mut args = vec!["update-ref", "--no-deref", name, new];
    args.extend(old);
    run(config, repo, args, GitCommand::UpdateRef)
        .await
        .map(|_| ())
}

/// `git update-ref -d <name>`.
pub(crate) async fn delete_ref(config: &Config, repo: &Path, name: &str) -> Result<(), Failure> {
    run(
        config,
        repo,
        ["update-ref", "-d", name],
        GitCommand::UpdateRef,
    )
    .await
    .map(|_| ())
}

/// The commit `revision` names, if it names one.
pub(crate) async fn rev_parse(
    config: &Config,
    dir: &Path,
    revision: &str,
) -> Result<Option<String>, Failure> {
    let commit = format!("{revision}^{{commit}}");
    read_line(
        config,
        dir,
        [
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &commit,
        ],
    )
    .await
}

/// The URL of `remote`, if it has one: `None` only when git says the key is
/// unset (exit 1); any other failure is an error, so a fatal read is never
/// mistaken for a missing remote.
pub(crate) async fn remote_url(
    config: &Config,
    repo: &Path,
    remote: &str,
) -> Result<Option<String>, Failure> {
    let key = format!("remote.{remote}.url");
    let mut command = git(config, repo, &[]);
    command.args(["config", "--get", &key]);
    let ran = output(command, GitCommand::Read).await?;
    match ran.status {
        Some(0) => Ok(Some(
            String::from_utf8_lossy(&ran.stdout)
                .lines()
                .next()
                .unwrap_or_default()
                .to_owned(),
        )),
        Some(1) => Ok(None),
        status => Err(Failure::GitFailed {
            command: GitCommand::Read,
            status,
        }),
    }
}

/// Removes `key` from the config of the repository at `repo`; `false` when it
/// wasn't set.
///
/// # Errors
///
/// `GitFailed` when git can't remove it.
pub(crate) async fn config_unset(config: &Config, repo: &Path, key: &str) -> Result<bool, Failure> {
    let mut command = git(config, repo, &[]);
    command.args(["config", "--unset-all", key]);
    let ran = output(command, GitCommand::Read).await?;
    if ran.status == Some(5) {
        return Ok(false);
    }
    succeeded(ran, GitCommand::Read).map(|_| true)
}

/// Sets `key` to `value` in the config of the repository at `repo`.
///
/// # Errors
///
/// `GitFailed` when git can't write it.
pub(crate) async fn config_set(
    config: &Config,
    repo: &Path,
    key: &str,
    value: &str,
) -> Result<(), Failure> {
    run(config, repo, ["config", key, value], GitCommand::Read)
        .await
        .map(drop)
}

/// Whether `branch` tracks a branch on a remote, as a pushed one does.
pub(crate) async fn has_upstream(
    config: &Config,
    repo: &Path,
    branch: &str,
) -> Result<bool, Failure> {
    let key = format!("branch.{branch}.merge");
    Ok(read_line(config, repo, ["config", "--get", &key])
        .await?
        .is_some())
}

/// The branch `refs/remotes/<remote>/HEAD` points at, without `<remote>/`.
pub(crate) async fn remote_head(
    config: &Config,
    repo: &Path,
    remote: &str,
) -> Result<Option<String>, Failure> {
    let name = format!("refs/remotes/{remote}/HEAD");
    let prefix = format!("{remote}/");
    Ok(
        read_line(config, repo, ["symbolic-ref", "--quiet", "--short", &name])
            .await?
            .map(|target| target.strip_prefix(&prefix).unwrap_or(&target).to_owned()),
    )
}

/// One ref, as [`branch_tips`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BranchTip {
    /// Its full name: `refs/heads/x`, `refs/remotes/origin/x`.
    pub(crate) name: String,
    /// Its tip's committer date, Unix seconds.
    pub(crate) updated: i64,
    /// A worktree has it checked out.
    pub(crate) checked_out: bool,
}

/// The names of the refs `pattern` matches, as `git for-each-ref` matches
/// it: a glob, or a prefix up to a slash.
pub(crate) async fn ref_names(
    config: &Config,
    repo: &Path,
    pattern: &str,
) -> Result<Vec<String>, Failure> {
    let stdout = run(
        config,
        repo,
        ["for-each-ref", "--format=%(refname)", pattern],
        GitCommand::Read,
    )
    .await?;
    Ok(String::from_utf8_lossy(&stdout)
        .lines()
        .map(str::to_owned)
        .collect())
}

/// Every local branch and every one of `remote`'s remote-tracking refs, its
/// symbolic `HEAD` too, with their tip's committer date and whether a
/// worktree has them checked out, from one `git for-each-ref`.
pub(crate) async fn branch_tips(
    config: &Config,
    repo: &Path,
    remote: &str,
) -> Result<Vec<BranchTip>, Failure> {
    let remotes = format!("refs/remotes/{remote}/");
    let stdout = run(
        config,
        repo,
        [
            "for-each-ref",
            "--format=%(committerdate:unix) %(refname) %(worktreepath)",
            "refs/heads/",
            &remotes,
        ],
        GitCommand::Read,
    )
    .await?;
    // A ref name never holds a space (git-check-ref-format); the worktree's
    // path, last, may.
    Ok(String::from_utf8_lossy(&stdout)
        .lines()
        .filter_map(|line| {
            let (date, rest) = line.split_once(' ')?;
            let (name, worktree) = rest.split_once(' ').unwrap_or((rest, ""));
            Some(BranchTip {
                name: name.to_owned(),
                updated: date.parse().unwrap_or_default(),
                checked_out: !worktree.is_empty(),
            })
        })
        .collect())
}

/// The untracked files under `dir` that match `patterns`, gitignore style,
/// and that the repository itself ignores, relative to `dir`: never a
/// tracked file, never an ignored file no pattern names.
pub(crate) async fn ignored_matching(
    config: &Config,
    dir: &Path,
    patterns: &[String],
) -> Result<Vec<PathBuf>, Failure> {
    if patterns.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec![
        "ls-files".to_owned(),
        "-z".to_owned(),
        "--others".to_owned(),
        "--ignored".to_owned(),
    ];
    args.extend(
        patterns
            .iter()
            .map(|pattern| format!("--exclude={pattern}")),
    );
    let listed = run(config, dir, args, GitCommand::LsFiles).await?;
    if listed.is_empty() {
        return Ok(Vec::new());
    }
    let mut command = git(config, dir, &[]);
    command.args(["check-ignore", "-z", "--stdin"]);
    let output = fed(command, listed).await.map_err(|error| {
        tracing::warn!(%error, "couldn't run git check-ignore");
        Failure::GitFailed {
            command: GitCommand::CheckIgnore,
            status: None,
        }
    })?;
    // 1 means none of them is ignored.
    if !matches!(output.status.code(), Some(0 | 1)) {
        return Err(Failure::GitFailed {
            command: GitCommand::CheckIgnore,
            status: output.status.code(),
        });
    }
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| PathBuf::from(String::from_utf8_lossy(path).into_owned()))
        .collect())
}

/// Runs `command` with `input` on its standard input and collects its
/// output. A program that stops reading early is left to its exit status
/// to explain, so the write's own error isn't looked at.
pub(crate) async fn fed(
    mut command: Command,
    input: Vec<u8>,
) -> std::io::Result<std::process::Output> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let mut stdin = child.stdin.take();
    let feed = async move {
        if let Some(stdin) = stdin.as_mut() {
            let _closed = stdin.write_all(&input).await;
        }
        drop(stdin);
    };
    let ((), output) = tokio::join!(feed, child.wait_with_output());
    output
}

/// Commits everything in `worktree`, tracked changes and untracked files
/// but not `.context/`, onto its `HEAD`, without touching its index: the
/// work goes through `index`, a copy of `git_dir`'s, then a tree and a
/// commit with `message`. The commit's id.
pub(crate) async fn snapshot(
    config: &Config,
    worktree: &Path,
    git_dir: &Path,
    index: &Path,
    message: &str,
) -> Result<String, Failure> {
    let what = GitCommand::Snapshot;
    let failed = |error: std::io::Error| {
        tracing::warn!(%error, "couldn't prepare the snapshot's index");
        Failure::GitFailed {
            command: what,
            status: None,
        }
    };
    if let Some(parent) = index.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    let indexed = |args: &[&str]| {
        let mut command = git(config, worktree, &[]);
        command.env("GIT_INDEX_FILE", index).args(args);
        command
    };
    // The Workspace's index has the files' stat data, so `add` hashes only
    // what changed; without one, start from HEAD's tree.
    match fs::copy(git_dir.join("index"), index) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            succeeded(output(indexed(&["read-tree", "HEAD"]), what).await?, what)?;
        }
        Err(error) => return Err(failed(error)),
    }
    succeeded(
        output(indexed(&["add", "--all", "--", "."]), what).await?,
        what,
    )?;
    // Not `:(exclude).context` on the add: git fails a pathspec that names a
    // path .gitignore ignores, and many repositories ignore `.context/`.
    succeeded(
        output(
            indexed(&[
                "rm",
                "--cached",
                "-r",
                "-q",
                "--ignore-unmatch",
                "--",
                ".context",
            ]),
            what,
        )
        .await?,
        what,
    )?;
    let tree = succeeded(output(indexed(&["write-tree"]), what).await?, what)?;
    let tree = String::from_utf8_lossy(&tree).trim().to_owned();
    let mut commit = git(config, worktree, &IDENTITY);
    commit.args([
        "commit-tree",
        "--no-gpg-sign",
        "-p",
        "HEAD",
        "-m",
        message,
        &tree,
    ]);
    let commit = succeeded(output(commit, what).await?, what)?;
    Ok(String::from_utf8_lossy(&commit).trim().to_owned())
}

/// Puts `revision`'s tree into `worktree`'s files, unstaged: changed
/// files show as changes, new ones as untracked.
pub(crate) async fn restore_snapshot(
    config: &Config,
    worktree: &Path,
    revision: &str,
) -> Result<(), Failure> {
    let source = format!("--source={revision}");
    run(
        config,
        worktree,
        ["restore", &source, "--worktree", "--", ":/"],
        GitCommand::Restore,
    )
    .await
    .map(|_| ())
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
