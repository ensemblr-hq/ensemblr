//! How an app came to be on this machine, which both apps' About say.

use std::ffi::OsStr;
use std::path::Path;

/// How an app was installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Install {
    /// An AppImage.
    AppImage,
    /// A Nix package.
    Nix,
    /// The Mac app's bundle.
    MacApp,
    /// A build from a checkout.
    Source,
}

impl Install {
    /// How a process was installed that has `appimage` for `$APPIMAGE` and
    /// runs `executable`. An empty `$APPIMAGE` counts as unset.
    #[must_use]
    pub fn of(appimage: Option<&OsStr>, executable: Option<&Path>) -> Self {
        if appimage.is_some_and(|path| !path.is_empty()) {
            Self::AppImage
        } else if executable.is_some_and(|path| path.starts_with("/nix/store")) {
            Self::Nix
        } else if executable
            .is_some_and(|path| path.to_string_lossy().contains(".app/Contents/MacOS/"))
        {
            Self::MacApp
        } else {
            Self::Source
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use super::Install;

    #[test]
    fn the_appimage_variable_wins_then_the_nix_store_then_source() {
        let store = Path::new("/nix/store/abc-concierge/bin/concierge-app");
        let home = Path::new("/home/me/src/concierge/target/debug/concierge-app");

        assert_eq!(
            Install::of(Some(OsStr::new("/home/me/Concierge.AppImage")), Some(store)),
            Install::AppImage
        );
        assert_eq!(Install::of(None, Some(store)), Install::Nix);
        assert_eq!(Install::of(None, Some(home)), Install::Source);
        assert_eq!(Install::of(None, None), Install::Source);
    }

    #[test]
    fn an_empty_appimage_variable_counts_as_unset() {
        let store = Path::new("/nix/store/abc-ensemblr/bin/ensemblr-app");

        assert_eq!(Install::of(Some(OsStr::new("")), Some(store)), Install::Nix);
    }

    #[test]
    fn an_executable_inside_a_bundle_is_the_mac_app() {
        let bundled = Path::new("/Applications/Concierge.app/Contents/MacOS/concierge-app");

        assert_eq!(Install::of(None, Some(bundled)), Install::MacApp);
    }
}
