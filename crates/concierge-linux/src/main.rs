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
//! - `command`, `control`, `hotkey` and `launch`: what the tray, the global
//!   hotkey and a second launch ask the running UI to do, and how they
//!   reach it.
//! - `install`: the AppImage installing itself: the daemon's unit and the
//!   login autostart entry.
//! - `latency`: the log the Quick panel's latency budget is measured from.
//! - `layer_shell`: whether the compositor offers wlr-layer-shell, for
//!   Settings' Diagnostics.
//! - `layout`: the Main window's layout, kept between runs: the sidebar and
//!   each Task's Outputs panel, shown or hidden.
//! - `mark`: the geometry of the mark the tray icon and the views draw.
//! - `shortcuts`: the in-app shortcuts and the composers' send key, kept
//!   between runs, like the layout, in a `saved_file`.
//! - `test_bus` (tests only): a private session bus for the D-Bus tests.
//!
//! On macOS this is a stub, so the workspace builds there; the Mac app is
//! SwiftUI (ADR 0002).

#[cfg(target_os = "linux")]
mod app;
#[cfg(target_os = "linux")]
mod clipboard;
#[cfg(target_os = "linux")]
mod command;
#[cfg(target_os = "linux")]
mod control;
#[cfg(target_os = "linux")]
mod desktop;
#[cfg(target_os = "linux")]
mod hotkey;
#[cfg(target_os = "linux")]
mod install;
#[cfg(target_os = "linux")]
mod latency;
#[cfg(target_os = "linux")]
mod launch;
#[cfg(target_os = "linux")]
mod layer_shell;
#[cfg(target_os = "linux")]
mod layout;
#[cfg(target_os = "linux")]
mod mark;
#[cfg(target_os = "linux")]
mod model;
#[cfg(target_os = "linux")]
mod runtime;
#[cfg(target_os = "linux")]
mod saved_file;
#[cfg(target_os = "linux")]
mod shortcuts;
#[cfg(target_os = "linux")]
mod state;
#[cfg(all(target_os = "linux", test))]
mod test_bus;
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
