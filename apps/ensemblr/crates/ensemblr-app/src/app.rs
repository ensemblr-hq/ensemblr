//! The start (phase 7, Builder C): logging, the single instance beside the
//! daemon's socket, the I/O runtime, GPUI with an explicit quit, the theme
//! in Ensemblr's look, the menu bar and the keys from the command table,
//! the tray, notifications, the App-scope handlers and the Main window.
//! Closing the window leaves the app in the tray; quitting leaves the
//! daemon and its agents running (ADR 0105).

mod quit;
pub(crate) mod window;

use std::process::ExitCode;

/// Runs the app until the user quits, or hands this launch to the app
/// already running.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder C implements")]
pub(crate) fn run() -> ExitCode {
    unimplemented!("phase 7, Builder C")
}
