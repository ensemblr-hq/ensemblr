//! Installing Claude Code on macOS, for the user, without an administrator
//! password (ADR 0196): Anthropic's own script, or the `claude-code` cask.
//!
//! The script puts `claude` in `~/.local/bin` and may set up shell
//! integration with `claude install`; the daemon adds `~/.local/bin` to the
//! `PATH` of what it starts, so nothing here depends on that.

use ensemblr_harness::{
    ChildRun, InstallContext, InstallError, InstallPlan, InstallWay, LineSink, start_install,
};

/// What differs for Claude Code: `curl -fsSL https://claude.ai/install.sh |
/// bash` (the page Anthropic recommends), or `brew install --cask
/// claude-code`.
pub const INSTALL_PLAN: InstallPlan = InstallPlan {
    script_url: "https://claude.ai/install.sh",
    interpreter: "/bin/bash",
    script_env: &[],
    cask: "claude-code",
};

/// Starts Claude Code's Install the way `way` says, in `context`, and
/// returns the run, which ends when the installer does. `on_line` hears
/// what it prints.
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
    use ensemblr_harness::InstallWay;

    use super::INSTALL_PLAN;

    #[test]
    fn the_two_ways_are_the_ones_anthropic_documents() {
        assert_eq!(
            INSTALL_PLAN.command_line(InstallWay::Script),
            "curl -fsSL https://claude.ai/install.sh | bash"
        );
        assert_eq!(
            INSTALL_PLAN.command_line(InstallWay::Homebrew),
            "brew install --cask claude-code"
        );
    }
}
