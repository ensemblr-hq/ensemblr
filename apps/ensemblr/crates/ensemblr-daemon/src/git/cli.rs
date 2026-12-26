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
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_core::BranchName;
use ensemblr_core::env::GIT_ELSEWHERE;
mod worktrees;
use ensemblr_protocol::{Failure, GitCommand};
use tokio::io::AsyncWriteExt as _;
use tokio::process::Command;
pub(crate) use worktrees::{
    FastForward, Merging, commit_tree, fast_forward, merge_tree, worktree_add, worktree_add_child,
    worktree_list, worktree_prune, worktree_remove,
};

use crate::config::Config;
use crate::spawn;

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

/// Returns `config`'s `git` in `dir`, with `defaults` under `Config::git_env`
/// (phase 10's commands start here too, through `review::run`).
pub(crate) fn git(config: &Config, dir: &Path, defaults: &[(&str, &str)]) -> Command {
    let mut command = spawn::command(config, &config.git);
    for name in GIT_ELSEWHERE {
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

/// The first line `git --version` prints, run as `config` says; `None` when it
/// can't be had.
pub(crate) async fn version(config: &Config) -> Option<String> {
    read_line(config, Path::new("."), ["--version"])
        .await
        .ok()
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

/// Deletes `branch` of the repository at `repo`, and its config section, only
/// while its tip is still `tip`: the comparison and the delete are one ref
/// transaction, so a commit made after the caller looked is never lost. A
/// symbolic `branch` goes itself, never the branch it points at. A branch a
/// worktree has checked out, rebases or bisects stays, as `git branch -D`
/// keeps it, and so does one of a repository that can't be discovered.
/// `config` names the `git` to run.
///
/// # Errors
///
/// A `git` that didn't run, or a tip that moved.
pub(crate) async fn branch_delete_at(
    config: &Config,
    repo: &Path,
    branch: &BranchName,
    tip: &str,
) -> Result<(), Failure> {
    let name = format!("refs/heads/{branch}");
    let checked_out = run(
        config,
        repo,
        ["for-each-ref", "--format=%(worktreepath)", &name],
        GitCommand::Read,
    )
    .await?;
    let busy = discover(config, repo)
        .await?
        .is_none_or(|found| rebased_or_bisected(&found.common_dir, branch));
    if busy || !checked_out.trim_ascii().is_empty() {
        tracing::warn!(%branch, "a worktree may use the branch; it stays");
        return Ok(());
    }
    run(
        config,
        repo,
        ["update-ref", "--no-deref", "-d", &name, tip],
        GitCommand::UpdateRef,
    )
    .await?;
    remove_branch_config(config, repo, branch).await;
    Ok(())
}

/// Whether a worktree of the repository whose git directory is `common` is
/// rebasing or bisecting `branch`. Its HEAD is detached then, so only git's
/// state files name the branch. A state file that can't be read counts as
/// naming it, so the branch stays.
fn rebased_or_bisected(common: &Path, branch: &BranchName) -> bool {
    let linked = match fs::read_dir(common.join("worktrees")) {
        Ok(entries) => entries
            .map(|entry| entry.map(|entry| entry.path()))
            .collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    };
    let Ok::<Vec<PathBuf>, _>(linked) = linked else {
        return true;
    };
    let name = format!("refs/heads/{branch}");
    linked
        .iter()
        .map(PathBuf::as_path)
        .chain([common])
        .any(|dir| {
            [
                "rebase-merge/head-name",
                "rebase-merge/update-refs",
                "rebase-apply/head-name",
                "BISECT_START",
            ]
            .iter()
            .any(|state| match fs::read_to_string(dir.join(state)) {
                Ok(text) => text
                    .lines()
                    .any(|line| line == name || line == branch.as_str()),
                Err(error) => error.kind() != io::ErrorKind::NotFound,
            })
        })
}

/// Drops the `branch.<name>` section of the config of the repository at
/// `repo` for `branch`, when it has one; most child branches have none.
/// `config` names the `git` to run, which logs its own failure: the branch is
/// gone already, so there is nothing to answer.
async fn remove_branch_config(config: &Config, repo: &Path, branch: &BranchName) {
    let listed = run(
        config,
        repo,
        ["config", "--local", "--name-only", "--list"],
        GitCommand::Read,
    )
    .await;
    let section = format!("branch.{branch}");
    let has_section = listed.is_ok_and(|names| {
        String::from_utf8_lossy(&names)
            .lines()
            .any(|name| name.rsplit_once('.').is_some_and(|(of, _)| of == section))
    });
    if has_section {
        let _logged = run(
            config,
            repo,
            ["config", "--remove-section", &section],
            GitCommand::Branch,
        )
        .await;
    }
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
/// that one is `spawn::refresh_login_environment`.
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
pub(crate) async fn fed(mut command: Command, input: Vec<u8>) -> io::Result<std::process::Output> {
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

/// The git commands that, run in order on a temporary index, leave it holding
/// a worktree's tracked changes and untracked files, but no ignored file and
/// nothing in `.context/`, then write its tree; the last one prints the tree's
/// id.
///
/// `.context/` is removed after the add, not excluded from it: git fails a
/// pathspec that names a path .gitignore ignores, and many repositories
/// ignore `.context/`.
pub(crate) const TREE_STEPS: [&[&str]; 3] = [
    &["add", "--all", "--", "."],
    &[
        "rm",
        "--cached",
        "-r",
        "-q",
        "--ignore-unmatch",
        "--",
        ".context",
    ],
    &["write-tree"],
];

/// Commits everything in `worktree`, tracked changes and untracked files
/// but not `.context/`, onto its `HEAD`, without touching its index: the
/// work goes through `index`, a copy of `git_dir`'s, then a tree and a
/// commit with `message`, on the git `config` names. The commit's id.
///
/// The copied index has the files' stat data, so the add hashes only what
/// changed; with no index to copy it starts from `HEAD`'s tree.
pub(crate) async fn snapshot(
    config: &Config,
    worktree: &Path,
    git_dir: &Path,
    index: &Path,
    message: &str,
) -> Result<String, Failure> {
    let what = GitCommand::Snapshot;
    let failed = |error: io::Error| {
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
    match fs::copy(git_dir.join("index"), index) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            succeeded(output(indexed(&["read-tree", "HEAD"]), what).await?, what)?;
        }
        Err(error) => return Err(failed(error)),
    }
    let mut tree = Vec::new();
    for step in TREE_STEPS {
        tree = succeeded(output(indexed(step), what).await?, what)?;
    }
    let tree = String::from_utf8_lossy(&tree).trim().to_owned();
    commit_tree(config, worktree, &tree, &["HEAD"], message).await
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
    use std::os::unix::fs::PermissionsExt as _;

    use ensemblr_core::BranchName;
    use ensemblr_core::paths::Places;

    use super::branch_delete_at;
    use crate::config::Config;
    use crate::git::read::tests::git;

    /// The names of `repo`'s branches, one a line.
    fn branches(repo: &std::path::Path) -> String {
        git(
            repo,
            &["for-each-ref", "--format=%(refname:short)", "refs/heads"],
        )
    }

    #[tokio::test]
    async fn a_symbolic_branch_is_deleted_without_its_target() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        let config = Config::new(Places::under(repo));
        git(repo, &["init", "--quiet", "--initial-branch", "main"]);
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "one"]);
        let tip = git(repo, &["rev-parse", "HEAD"]);
        git(repo, &["branch", "target"]);
        git(
            repo,
            &["symbolic-ref", "refs/heads/alias", "refs/heads/target"],
        );

        branch_delete_at(&config, repo, &BranchName::new("alias").unwrap(), &tip)
            .await
            .unwrap();

        assert_eq!(branches(repo), "main\ntarget");
    }

    #[tokio::test]
    async fn a_branch_a_detached_worktree_rebases_or_bisects_stays() {
        let dir = tempfile::tempdir().unwrap();
        let repo = &dir.path().join("repo");
        std::fs::create_dir(repo).unwrap();
        let config = Config::new(Places::under(dir.path()));
        git(repo, &["init", "--quiet", "--initial-branch", "main"]);
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "one"]);
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "two"]);
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "three"]);
        let tip = git(repo, &["rev-parse", "HEAD"]);
        for name in ["rebased", "bisected"] {
            let folder = dir.path().join(name);
            let folder = folder.to_str().unwrap();
            git(repo, &["worktree", "add", "--quiet", "-b", name, folder]);
        }
        git(
            &dir.path().join("rebased"),
            &[
                "-c",
                "sequence.editor=echo break >",
                "rebase",
                "-i",
                "HEAD~1",
            ],
        );
        git(
            &dir.path().join("bisected"),
            &["bisect", "start", "HEAD", "HEAD~2"],
        );

        for name in ["rebased", "bisected"] {
            let branch = BranchName::new(name).unwrap();
            branch_delete_at(&config, repo, &branch, &tip)
                .await
                .unwrap();
        }

        assert_eq!(branches(repo), "bisected\nmain\nrebased");

        let wrapper = dir.path().join("git-without-discovery");
        std::fs::write(
            &wrapper,
            "#!/bin/sh\ncase \" $* \" in *\" --git-common-dir \"*) exit 128 ;; esac\nexec git \"$@\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut blind = Config::new(Places::under(dir.path()));
        blind.git = wrapper;
        let rebased = BranchName::new("rebased").unwrap();
        branch_delete_at(&blind, repo, &rebased, &tip)
            .await
            .unwrap();

        assert_eq!(branches(repo), "bisected\nmain\nrebased");
    }

    #[tokio::test]
    async fn a_branch_is_deleted_only_at_the_tip_it_was_seen_at_and_never_checked_out() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        let config = Config::new(Places::under(repo));
        git(repo, &["init", "--quiet", "--initial-branch", "main"]);
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "one"]);
        let seen = git(repo, &["rev-parse", "HEAD"]);
        git(repo, &["commit", "--quiet", "--allow-empty", "-m", "two"]);
        git(repo, &["branch", "moved"]);
        git(repo, &["branch", "held", &seen]);
        git(repo, &["config", "branch.held.remote", "origin"]);
        let branch = |name| BranchName::new(name).unwrap();
        let tip = git(repo, &["rev-parse", "HEAD"]);

        let moved = branch_delete_at(&config, repo, &branch("moved"), &seen).await;
        let checked_out = branch_delete_at(&config, repo, &branch("main"), &tip).await;
        let held = branch_delete_at(&config, repo, &branch("held"), &seen).await;

        assert!(moved.is_err(), "{moved:?}");
        checked_out.unwrap();
        held.unwrap();
        assert_eq!(branches(repo), "main\nmoved");
        assert!(!git(repo, &["config", "--list", "--local"]).contains("branch.held."));
    }
}
