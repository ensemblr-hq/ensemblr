//! Concierge's app for Linux and macOS: GPUI with `gpui-component` (ADR
//! 0005, 0015, 0063).
//!
//! A thin client of the daemon through `concierge-client` (ADR 0003). It
//! starts at login with its windows hidden, owns the tray or menu-bar icon
//! and shows the Main window. Everything it shows comes from the daemon; it
//! decides nothing itself.
//!
//! The same views run on both platforms. What differs lives in modules with
//! a `linux` and a `macos` half behind one API: `clipboard`, `control`,
//! `desktop`, `hotkey`, `service`, `tray`, and in `state::motion`. macOS shows the
//! system's traffic lights in the Main window's title bar and sets UI text
//! in the system font; Linux draws its own window frame and controls.
//!
//! - `model`: what the UI shows, as plain data folded from the daemon's
//!   answers.
//! - `state`: GPUI entities that keep the model current and send the user's
//!   requests to the daemon.
//! - `ui`: the views.
//! - `runtime` and `tray`: the tokio runtime the client and the tray run
//!   on, and the tray icon, or on macOS the menu-bar icon.
//! - `command`, `control`, `hotkey` and `launch`: what the tray, the global
//!   hotkey and a second launch ask the running UI to do, and how they
//!   reach it.
//! - `install` (Linux): the AppImage installing itself: the daemon's unit
//!   and the login autostart entry.
//! - `login_item` and `app_service` (macOS): the Mac app registering the
//!   daemon's launchd agent and itself as a login item with `SMAppService`,
//!   and knowing a start at login (ADR 0067).
//! - `open_at_login`: whether the app opens at login, read from and written
//!   to the system's own list, for Settings' General pane (ADR 0081).
//! - `latency`: the log the Quick panel's latency budget is measured from.
//! - `layer_shell` (Linux): whether the compositor offers wlr-layer-shell,
//!   for Settings' Diagnostics.
//! - `layout`: the Main window's layout, kept between runs: the sidebar and
//!   each Task's Outputs panel, shown or hidden.
//! - `mark`: the geometry of the mark the tray icon and the views draw.
//! - `menus` (macOS): the menu bar's menus: the app menu, File, Edit,
//!   View, Window and Help.
//! - `service`: the service manager that runs the daemon, its systemd user
//!   unit or launchd agent, which the app asks to start a daemon that
//!   doesn't answer and to restart one too old to be asked.
//! - `shortcuts`: the in-app shortcuts and the composers' send key, kept
//!   between runs, like the layout, in a `saved_file`.
//! - `test_bus` (Linux tests only): a private session bus for the D-Bus
//!   tests.

mod app;
#[cfg(any(target_os = "macos", test))]
mod app_service;
mod clipboard;
mod command;
mod control;
mod desktop;
mod hotkey;
#[cfg(target_os = "linux")]
mod install;
mod language;
mod latency;
mod launch;
#[cfg(target_os = "linux")]
mod layer_shell;
mod layout;
#[cfg(any(target_os = "macos", test))]
mod login_item;
mod mark;
#[cfg(any(target_os = "macos", test))]
mod menus;
mod model;
mod open_at_login;
mod runtime;
mod saved_file;
mod service;
mod shortcuts;
mod state;
#[cfg(all(target_os = "linux", test))]
mod test_bus;
mod tray;
mod ui;
mod words;

fn main() -> std::process::ExitCode {
    #[cfg(feature = "ui-snapshots")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--ui-snapshots")
    {
        ui::snapshots::render_all();
        return std::process::ExitCode::SUCCESS;
    }
    app::run()
}
