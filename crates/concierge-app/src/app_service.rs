//! `SMAppService`, through which the Mac app registers what starts at login:
//! the daemon's launchd agent, which the app carries, and the app itself as
//! a login item (ADR 0067). Only the app started from its bundle has either;
//! the binary `just app` builds uses the agent `just daemon-start` installs.
//!
//! The rules built on it, in `service` and `login_item`, build on Linux too
//! for their tests. Only the `macos` half talks to the system.

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub(crate) use macos::{SystemService, from_bundle};

/// The daemon's launchd agent, by the name of the plist the app carries in
/// `Contents/Library/LaunchAgents`, and `just daemon-start` installs in
/// `~/Library/LaunchAgents`.
pub(crate) const DAEMON_AGENT: &str = "dev.soldunov.concierge.daemon.plist";

/// Where the user turns either back on once they turned it off.
pub(crate) const LOGIN_ITEMS: &str = "System Settings › General › Login Items & Extensions";

/// What the system says about something the app registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    /// It isn't registered, so it doesn't start at login.
    NotRegistered,
    /// It is registered and may run.
    Enabled,
    /// It is registered, but the user turned it off in System Settings.
    RequiresApproval,
    /// The app doesn't carry it.
    NotFound,
}

/// Something the app registers with `SMAppService`. Each call asks the
/// system and may block for a moment, so none of them runs on the main
/// thread.
pub(crate) trait Registration: std::fmt::Debug {
    /// What the system says about it now.
    fn status(&self) -> Status;

    /// Registers it, which starts an agent at once. Registering what is
    /// registered already succeeds. `Err` says what the system refused.
    fn register(&self) -> Result<(), String>;

    /// Unregisters it, which stops an agent.
    fn unregister(&self) -> Result<(), String>;
}
