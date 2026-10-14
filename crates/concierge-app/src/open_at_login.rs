//! Whether the app opens at login (ADR 0081), read from and written to the
//! system's own list of what starts at login, so Settings and the system
//! never disagree: the Mac app's login item through `SMAppService`, the
//! AppImage's XDG autostart entry, and for the Nix package the home-manager
//! unit, which only home-manager changes. The daemon starts at login either
//! way; this is the app alone.

use std::sync::Arc;

use crate::model::open_at_login::OpenAtLogin;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

/// The system's list of what starts at login. Each call may block for a
/// moment, so none runs on the main thread.
pub(crate) trait LoginItems: Send + Sync {
    /// Whether the app opens at login now. `Err` says why that couldn't be
    /// read.
    fn read(&self) -> Result<OpenAtLogin, String>;

    /// Makes the app open at login, or not, where Concierge decides that,
    /// and says where that left it. Where something else decides, it
    /// changes nothing. `Err` says what the system refused.
    fn set(&self, on: bool) -> Result<OpenAtLogin, String>;
}

/// This machine's list.
pub(crate) fn system() -> Arc<dyn LoginItems> {
    Arc::new(platform::System)
}
