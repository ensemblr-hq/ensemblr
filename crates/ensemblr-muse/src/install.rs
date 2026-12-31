//! Installing Muse Code on macOS: the vendor's own script, or the `muse-code`
//! cask.

use std::path::Path;

use ensemblr_harness::{
    ChildRun, InstallContext, InstallError, InstallPlan, InstallWay, LineSink, start_install,
};

/// What differs for Muse: `curl -fsSL https://dev.meta.ai/install.sh | bash`,
/// or `brew install --cask muse-code`.
pub const INSTALL_PLAN: InstallPlan = InstallPlan {
    script_url: "https://dev.meta.ai/install.sh",
    interpreter: "/bin/bash",
    script_env: &[],
    cask: "muse-code",
};

/// Returns the update way for `program`, its resolved executable path:
/// Homebrew's cask under `Caskroom/muse-code`, otherwise Meta's installer.
#[must_use]
pub fn update_way(program: &Path) -> InstallWay {
    if program.ancestors().any(|path| {
        path.file_name().is_some_and(|name| name == "muse-code")
            && path
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name == "Caskroom")
    }) {
        InstallWay::Homebrew
    } else {
        InstallWay::Script
    }
}

/// Starts Muse's Install the way `way` says, in `context`, and returns the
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use ensemblr_harness::{InstallContext, InstallWay};

    use super::{INSTALL_PLAN, install, update_way};

    #[test]
    fn the_two_ways_are_the_ones_meta_documents() {
        assert_eq!(
            INSTALL_PLAN.command_line(InstallWay::Script),
            "curl -fsSL https://dev.meta.ai/install.sh | bash"
        );
        assert_eq!(
            INSTALL_PLAN.command_line(InstallWay::Homebrew),
            "brew install --cask muse-code"
        );
    }

    #[test]
    fn updates_follow_the_resolved_programs_installer() {
        for path in [
            "/opt/homebrew/Caskroom/muse-code/1.4.0/muse",
            "/usr/local/Caskroom/muse-code/1.4.0/muse",
        ] {
            assert_eq!(update_way(std::path::Path::new(path)), InstallWay::Homebrew);
        }
        for path in [
            "/home/user/.local/bin/muse",
            "/opt/homebrew/bin/muse",
            "/x/Caskroom/other/muse",
        ] {
            assert_eq!(update_way(std::path::Path::new(path)), InstallWay::Script);
        }
    }

    #[tokio::test]
    async fn the_cask_way_runs_brew_install_cask_muse_code() {
        let directory = tempfile::tempdir().unwrap();
        let brew = directory.path().join("brew");
        fs::write(&brew, "#!/bin/sh\necho \"$@\"\n").unwrap();
        fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
        let context = InstallContext::new(directory.path(), "/usr/bin:/bin").with_brew(brew);

        let ended = install(InstallWay::Homebrew, &context, None)
            .unwrap()
            .end()
            .await;

        assert!(ended.succeeded(), "{ended:?}");
        assert_eq!(ended.lines, ["install --cask muse-code"]);
    }
}
