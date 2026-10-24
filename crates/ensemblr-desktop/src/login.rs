//! Whether an app opens at login (Concierge ADR 0081), read from and
//! written to the system's own list, so the app and the system never
//! disagree. The mechanisms: an XDG autostart entry on Linux, and the main
//! app's `SMAppService` login item on macOS. Who decides, a packager or
//! the app, is each app's (Concierge keeps its AppImage, home-manager and
//! daemon-agent rules).
//!
//! Phase 7, Builder C moves Concierge's `install/autostart.rs` and the
//! main-app half of `app_service/macos.rs` here.

/// Whether the app opens at login, and who changes that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenAtLogin {
    /// The app starts, with no window open, when the user logs in.
    pub on: bool,
    /// Who changes it.
    pub decided_by: DecidedBy,
}

/// Who changes whether the app opens at login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecidedBy {
    /// The app's own switch.
    App,
    /// The user turned the Mac app off in System Settings, where it has to
    /// be turned back on.
    SystemSettings,
    /// A package manager decides, such as home-manager's option, named.
    Packager(&'static str),
    /// Another installation of the app keeps the entry.
    OtherInstallation,
    /// Nothing opens this build at login: a binary outside its bundle.
    Nothing,
}

/// The system's list of what starts at login. Each call may block for a
/// moment, so none runs on the main thread.
pub trait LoginItems: Send + Sync {
    /// Whether the app opens at login now.
    ///
    /// # Errors
    ///
    /// Why that couldn't be read, in words for a log.
    fn read(&self) -> Result<OpenAtLogin, String>;

    /// Makes the app open at login, or not, where the app decides, and
    /// says where that left it. Where something else decides, it changes
    /// nothing.
    ///
    /// # Errors
    ///
    /// What the system refused, in words for a log.
    fn set(&self, on: bool) -> Result<OpenAtLogin, String>;
}
