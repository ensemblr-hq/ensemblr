//! Installing Codex on macOS, for the user, without an administrator
//! password (ADR 0199): the vendor's own script, or the `codex` cask.
//!
//! The script puts `codex` in `~/.local/bin` and adds a block to the user's
//! shell profile; with `CODEX_NON_INTERACTIVE=1` it asks nothing. The daemon
//! adds `~/.local/bin` to the `PATH` of what it starts, so nothing here
//! depends on the profile.

use ensemblr_harness::{
    ChildRun, InstallContext, InstallError, InstallPlan, InstallWay, LineSink, start_install,
};

/// What differs for Codex: `curl -fsSL https://chatgpt.com/codex/install.sh |
/// sh` with `CODEX_NON_INTERACTIVE=1`, or `brew install --cask codex`.
pub const INSTALL_PLAN: InstallPlan = InstallPlan {
    script_url: "https://chatgpt.com/codex/install.sh",
    interpreter: "/bin/sh",
    script_env: &[("CODEX_NON_INTERACTIVE", "1")],
    cask: "codex",
};

/// Starts Codex's Install the way `way` says, in `context`, and returns the
/// run, which ends when the installer does. `on_line` hears what it prints.
///
/// # Errors
///
/// [`InstallError::NoHomebrew`] for [`InstallWay::Homebrew`] without a
/// `brew` in `context`; [`InstallError::Start`] when the program can't start.
pub fn install(
    way: InstallWay,
    context: &InstallContext,
    on_line: Option<LineSink>,
) -> Result<ChildRun, InstallError> {
    start_install(&INSTALL_PLAN, way, context, on_line)
}

/// Codex's Install. The script's run is tested on macOS alone, where
/// Installs run (ADR 0199): the pipeline leans on its `/bin/bash`, which
/// NixOS doesn't have.
#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use ensemblr_harness::{InstallContext, InstallWay};

    use super::{INSTALL_PLAN, install};

    fn executable(path: &Path, script: &str) {
        fs::write(path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn the_two_ways_are_the_ones_openai_documents() {
        assert_eq!(
            INSTALL_PLAN.command_line(InstallWay::Script),
            "curl -fsSL https://chatgpt.com/codex/install.sh | sh"
        );
        assert_eq!(
            INSTALL_PLAN.command_line(InstallWay::Homebrew),
            "brew install --cask codex"
        );
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn the_script_runs_non_interactive_in_the_given_home() {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path().join("home");
        fs::create_dir_all(&home).unwrap();
        // The script asks nothing when it is told not to; this one reports
        // what it was told and where it would put `codex`.
        executable(
            &directory.path().join("curl"),
            r#"echo 'echo "non-interactive=$CODEX_NON_INTERACTIVE home=$HOME"'"#,
        );
        let context =
            InstallContext::new(&home, "/usr/bin:/bin").with_curl(directory.path().join("curl"));

        let ended = install(InstallWay::Script, &context, None)
            .unwrap()
            .end()
            .await;

        assert!(ended.succeeded(), "{ended:?}");
        assert_eq!(
            ended.lines,
            [format!("non-interactive=1 home={}", home.display())]
        );
    }

    #[tokio::test]
    async fn the_cask_way_runs_brew_install_cask_codex() {
        let directory = tempfile::tempdir().unwrap();
        executable(&directory.path().join("brew"), r#"echo "$@""#);
        let context = InstallContext::new(directory.path(), "/usr/bin:/bin")
            .with_brew(directory.path().join("brew"));

        let ended = install(InstallWay::Homebrew, &context, None)
            .unwrap()
            .end()
            .await;

        assert!(ended.succeeded(), "{ended:?}");
        assert_eq!(ended.lines, ["install --cask codex"]);
    }
}
