//! What the live GitHub and GitLab review tests share: the programs they run
//! and what they leave behind on the remote.

use std::path::Path;
use std::process::Command;

/// `program` in `dir`, without the `ENSEMBLR_*` this process inherited.
fn clean(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    command.current_dir(dir);
    command
}

/// Runs `program` with `args` in `dir` and `env` added, without the
/// `ENSEMBLR_*` this process inherited. Returns its trimmed standard output;
/// panics when it fails.
pub(crate) fn command_with(
    program: &str,
    dir: &Path,
    args: &[&str],
    env: &[(&str, &str)],
) -> String {
    let output = clean(program, dir)
        .args(args)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{program} {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// [`command_with`] `program`, `dir` and `args`, and nothing added.
pub(crate) fn command(program: &str, dir: &Path, args: &[&str]) -> String {
    command_with(program, dir, args, &[])
}

/// Deletes `branch` from the origin of the checkout at `root`, if it is still
/// there: the forge may have taken it with the merge.
pub(crate) fn delete_remote_branch(root: &Path, branch: &str) {
    let _deleted = clean("git", root)
        .args(["push", "--quiet", "origin", "--delete", branch])
        .status();
}

/// Fails the test unless the branch `default` of the checkout at `root` is
/// where its origin's is.
pub(crate) fn assert_fast_forwarded(root: &Path, default: &str) {
    let at = |reference: String| command("git", root, &["rev-parse", &reference]);
    assert_eq!(
        at(format!("refs/heads/{default}")),
        at(format!("refs/remotes/origin/{default}"))
    );
}
