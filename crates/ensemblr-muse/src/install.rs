//! Installing Muse Code on macOS: the vendor's own script, or the `muse-code`
//! cask.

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

    use super::{INSTALL_PLAN, install};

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
