//! Installing Muse Code on macOS: the vendor's own script, or the `muse-code`
//! cask.

use ensemblr_harness::{ChildRun, InstallContext, InstallError, InstallPlan, InstallWay, LineSink};

/// What differs for Muse: `curl -fsSL https://dev.meta.ai/install.sh | bash`,
/// or `brew install --cask muse-code`.
pub const INSTALL_PLAN: InstallPlan = InstallPlan {
    script_url: "https://dev.meta.ai/install.sh",
    interpreter: "/bin/bash",
    script_env: &[],
    cask: "muse-code",
};

/// Refuses installation by `way` in `context`, without calling `on_line`.
///
/// # Errors
///
/// [`InstallError::Start`] until Muse support is built.
pub fn install(
    way: InstallWay,
    context: &InstallContext,
    on_line: Option<LineSink>,
) -> Result<ChildRun, InstallError> {
    let _ = (way, context, on_line);
    Err(InstallError::Start(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Muse Code support isn't built yet",
    )))
}
