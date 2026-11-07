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

/// This machine's list, or in a scene the one it shows.
pub(crate) fn system() -> Arc<dyn LoginItems> {
    #[cfg(any(test, feature = "ui-snapshots"))]
    if let Some(shown) = scene::SHOWN.get() {
        return Arc::new(scene::Fixed(shown));
    }
    Arc::new(platform::System)
}

/// What Settings shows in a scene, which mustn't ask this machine.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod scene {
    use std::cell::Cell;

    use super::LoginItems;
    use crate::model::open_at_login::OpenAtLogin;

    thread_local! {
        /// The answer every read and change gets, while a scene sets one.
        pub(crate) static SHOWN: Cell<Option<OpenAtLogin>> = const { Cell::new(None) };
    }

    /// A list that always says `.0`.
    pub(super) struct Fixed(pub(super) OpenAtLogin);

    impl LoginItems for Fixed {
        fn read(&self) -> Result<OpenAtLogin, String> {
            Ok(self.0)
        }

        fn set(&self, _: bool) -> Result<OpenAtLogin, String> {
            Ok(self.0)
        }
    }
}
