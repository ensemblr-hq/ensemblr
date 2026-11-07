//! Whether an app opens at login (Concierge ADR 0081), read from and
//! written to the system's own list, so the app and the system never
//! disagree. The mechanisms: an XDG autostart entry on Linux ([`xdg`]),
//! and the main app's `SMAppService` login item on macOS (`main_app`). A
//! Nix configuration that starts the app at login decides instead, on
//! either platform ([`nix`], ADR 0143). Concierge keeps its AppImage and
//! daemon-agent rules.

#[cfg(target_os = "macos")]
pub mod main_app;
pub mod nix;
#[cfg(target_os = "linux")]
pub mod xdg;

/// Whether the app opens at login, and who changes that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenAtLogin {
    /// The app starts, with no window open, when the user logs in.
    pub on: bool,
    /// Who changes it.
    pub decided_by: DecidedBy,
}

impl OpenAtLogin {
    /// Off, and nothing changes that: a build that can't open at login.
    pub const NOTHING: Self = Self {
        on: false,
        decided_by: DecidedBy::Nothing,
    };

    /// The app's own switch changes it.
    #[must_use]
    pub const fn switchable(self) -> bool {
        matches!(self.decided_by, DecidedBy::App)
    }
}

/// Who changes whether the app opens at login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecidedBy {
    /// The app's own switch.
    App,
    /// The user turned the Mac app off in System Settings, where it has to
    /// be turned back on.
    SystemSettings,
    /// A Nix configuration starts the app at login, or installs its unit
    /// and leaves it off: home-manager's `ui.autostart` decides.
    Nix,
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
