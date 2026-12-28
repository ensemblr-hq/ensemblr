//! The Share extension's executable. macOS starts it when the user picks
//! Concierge in a Share menu.

use std::process::ExitCode;

/// Serves the Share that macOS started the extension for.
///
/// Returns failure when macOS didn't start it as an extension.
#[cfg(target_os = "macos")]
fn main() -> ExitCode {
    concierge_share::extension::run()
}

/// Returns failure: only macOS has Share extensions.
#[cfg(not(target_os = "macos"))]
fn main() -> ExitCode {
    eprintln!("concierge-share: only macOS has Share extensions");
    ExitCode::FAILURE
}
