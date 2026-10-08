//! The Linux UI: GPUI with `gpui-component` (ADR 0005, 0015).
//!
//! A thin client of the daemon through `concierge-client` (ADR 0003). It
//! starts at login with its windows hidden, owns the tray icon and shows
//! the Main window. Everything it shows comes from the daemon; it decides
//! nothing the Mac app would have to decide again (ADR 0002).
//!
//! - `model`: what the UI shows, as plain data folded from the daemon's
//!   answers.
//! - `state`: GPUI entities that keep the model current and send the user's
//!   requests to the daemon.
//! - `ui`: the views.
//! - `runtime` and `tray`: the tokio runtime the client and the tray run
//!   on.
//!
//! On macOS this is a stub, so the workspace builds there; the Mac app is
//! SwiftUI (ADR 0002).

#[cfg(target_os = "linux")]
mod app;
#[cfg(target_os = "linux")]
mod model;
#[cfg(target_os = "linux")]
mod runtime;
#[cfg(target_os = "linux")]
mod state;
#[cfg(target_os = "linux")]
mod tray;
#[cfg(target_os = "linux")]
mod ui;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    app::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
