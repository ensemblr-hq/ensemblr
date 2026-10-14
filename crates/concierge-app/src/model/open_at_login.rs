//! Whether the app opens at login, as Settings' General pane shows it: what
//! the system's own list of what starts at login says, and who changes it
//! (ADR 0081).

/// Where on macOS the user turns the app, or the daemon, back on once they
/// turned it off.
pub(crate) const LOGIN_ITEMS: &str = "System Settings › General › Login Items & Extensions";

/// The home-manager option that decides it for the Nix package.
pub(crate) const HOME_MANAGER_OPTION: &str = "programs.concierge.ui.autostart";

/// Whether the app opens at login, and who decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OpenAtLogin {
    /// The app starts, with no window open, when the user logs in.
    pub(crate) on: bool,
    /// Who changes it.
    pub(crate) decided_by: DecidedBy,
}

/// Who changes whether the app opens at login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecidedBy {
    /// Settings' switch: the Mac app's login item, or the AppImage's
    /// autostart entry.
    Concierge,
    /// The user turned the Mac app off in System Settings, where it has to
    /// be turned back on.
    #[cfg_attr(
        all(target_os = "linux", not(test)),
        expect(dead_code, reason = "only macOS has System Settings")
    )]
    SystemSettings,
    /// Concierge isn't an AppImage on Linux: the Nix package, whose
    /// home-manager module decides, or a build from source.
    #[cfg_attr(
        all(target_os = "macos", not(test)),
        expect(dead_code, reason = "only Linux has home-manager's module")
    )]
    HomeManager,
    /// The AppImage leaves the autostart entry to another installation of
    /// Concierge, such as home-manager's, or to the dotfiles that link the
    /// autostart folder.
    #[cfg_attr(
        all(target_os = "macos", not(test)),
        expect(dead_code, reason = "only Linux has the AppImage")
    )]
    OtherInstallation,
    /// Nothing opens this build at login: the Mac app's binary run outside
    /// its bundle.
    #[cfg_attr(
        all(target_os = "linux", not(test)),
        expect(dead_code, reason = "only macOS has an app bundle")
    )]
    Nothing,
}

impl OpenAtLogin {
    /// Opens at login, and the switch changes that.
    pub(crate) const ON: Self = Self {
        on: true,
        decided_by: DecidedBy::Concierge,
    };

    /// Doesn't open at login, and the switch changes that.
    pub(crate) const OFF: Self = Self {
        on: false,
        decided_by: DecidedBy::Concierge,
    };

    /// Settings' switch changes it.
    pub(crate) const fn switchable(self) -> bool {
        matches!(self.decided_by, DecidedBy::Concierge)
    }

    /// What the switch looks like after the user flips it to `on`, before
    /// the system answers.
    pub(crate) const fn switched(self, on: bool) -> Self {
        Self { on, ..self }
    }

    /// Where it is changed instead, when the switch can't change it, with
    /// each command or option in backticks.
    pub(crate) fn elsewhere(self) -> Option<String> {
        match self.decided_by {
            DecidedBy::Concierge => None,
            DecidedBy::SystemSettings => Some(format!(
                "Concierge is turned off in {LOGIN_ITEMS}. Turn it back on there."
            )),
            DecidedBy::HomeManager => Some(format!(
                "This Concierge isn't the AppImage, so the way it was installed decides. With \
                 home-manager, set `{HOME_MANAGER_OPTION}`."
            )),
            DecidedBy::OtherInstallation => Some(
                "Concierge is also installed another way here, such as with home-manager, \
                 and the AppImage leaves that installation alone. Change it where that \
                 installation is set up."
                    .to_owned(),
            ),
            DecidedBy::Nothing => Some(
                "Only Concierge.app in Applications opens at login. This build runs outside \
                 the app bundle."
                    .to_owned(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DecidedBy, HOME_MANAGER_OPTION, OpenAtLogin};

    #[test]
    fn only_concierge_decides_with_the_switch() {
        assert!(OpenAtLogin::ON.switchable());
        assert_eq!(OpenAtLogin::OFF.elsewhere(), None);
        for decided_by in [
            DecidedBy::SystemSettings,
            DecidedBy::HomeManager,
            DecidedBy::OtherInstallation,
            DecidedBy::Nothing,
        ] {
            let state = OpenAtLogin {
                on: false,
                decided_by,
            };
            assert!(!state.switchable());
            assert!(state.elsewhere().is_some());
        }
    }

    #[test]
    fn a_nix_install_names_the_home_manager_option() {
        let state = OpenAtLogin {
            on: true,
            decided_by: DecidedBy::HomeManager,
        };

        assert!(
            state
                .elsewhere()
                .unwrap()
                .contains(&format!("`{HOME_MANAGER_OPTION}`"))
        );
    }
}
