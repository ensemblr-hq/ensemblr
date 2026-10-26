//! `FakeConfig::exec_bash`: an allowed `Bash` call really runs, `sh -c` in
//! the session's working directory, and its output is the call's result.
//! The one thing the player does that isn't pure, and it blocks while the
//! command runs: it exists for the daemon's AFK-to-pull-request test, whose
//! commands (`git`, a fake `gh`) are quick and never wait on the daemon.

use std::ffi::OsString;
use std::process::{Command, Stdio};

/// What a command prints, and whether it failed: its standard output, then
/// its standard error, as Claude Code's `Bash` shows both. `environment`
/// changes its environment as the Harness's process would have it.
pub(crate) fn run(
    cwd: &str,
    command: &str,
    environment: &[(OsString, Option<OsString>)],
) -> (String, bool) {
    let mut shell = Command::new("sh");
    shell
        .args(["-c", command])
        .current_dir(cwd)
        .stdin(Stdio::null());
    // Never Ensemblr 0.2's control token, nor the daemon's own switches.
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            shell.env_remove(name);
        }
    }
    for (name, value) in environment {
        match value {
            Some(value) => shell.env(name, value),
            None => shell.env_remove(name),
        };
    }
    match shell.output() {
        Ok(output) => {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            (text, !output.status.success())
        }
        Err(error) => (format!("couldn't run sh: {error}"), true),
    }
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn a_command_runs_in_the_directory_and_says_whether_it_failed() {
        let directory = tempfile::tempdir().unwrap();
        let cwd = directory.path().to_str().unwrap();

        let set = [("FAKE_EXEC_WORD".into(), Some("set".into()))];

        let (made, failed) = run(cwd, "echo made > made.txt && echo $FAKE_EXEC_WORD", &set);
        let (_, broke) = run(cwd, "echo nope >&2; exit 3", &[]);

        assert_eq!((made.as_str(), failed), ("set\n", false));
        assert!(directory.path().join("made.txt").exists());
        assert!(broke);
        assert_eq!(run(cwd, "echo nope >&2; exit 3", &[]).0, "nope\n");
    }
}
