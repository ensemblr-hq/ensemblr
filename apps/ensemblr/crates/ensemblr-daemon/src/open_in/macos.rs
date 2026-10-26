//! Open in on macOS: nothing yet. Phase 18 finds the apps through Launch
//! Services; until then the menu offers Copy path alone.

use std::ffi::OsStr;
use std::path::Path;

use ensemblr_protocol::Failure;
use ensemblr_protocol::settings::SettingsFailure;

use super::Found;
use crate::config::Config;

/// None yet.
pub(super) fn discover(path: &OsStr) -> Vec<Found> {
    let _ = path;
    Vec::new()
}

/// Nothing to run: there are no targets.
pub(super) fn argv(found: &Found, folder: &Path) -> Vec<String> {
    let _ = (found, folder);
    Vec::new()
}

/// Nothing to run: there are no targets.
pub(super) fn in_terminal(terminal: &Found, found: &Found, folder: &Path) -> Vec<String> {
    let _ = (terminal, found, folder);
    Vec::new()
}

/// Never reached: there are no targets.
///
/// # Errors
///
/// `launch_failed`, always.
#[expect(clippy::unused_async, reason = "Linux's launch awaits setsid")]
pub(super) async fn launch(
    config: &Config,
    argv: &[String],
    folder: &Path,
    env: &[(String, String)],
) -> Result<(), Failure> {
    let _ = (config, argv, folder, env);
    Err(Failure::Settings(SettingsFailure::LaunchFailed {
        status: None,
    }))
}
