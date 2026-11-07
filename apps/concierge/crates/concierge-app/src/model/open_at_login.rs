//! Whether the app opens at login, as Settings' General pane shows it: what
//! the system's own list of what starts at login says, and who changes it
//! (ADR 0081).

/// Where on macOS the user turns the app, or the daemon, back on once they
/// turned it off.
pub(crate) const LOGIN_ITEMS: &str = "System Settings › General › Login Items & Extensions";

/// The home-manager option that decides it for the Nix package.
pub(crate) const HOME_MANAGER_OPTION: &str = "programs.concierge.ui.autostart";

/// What the row says where a Nix configuration decides (ADR 0143).
pub(crate) const MANAGED_BY_NIX: &str = "Managed by your Nix configuration.";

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
    /// A Nix configuration starts the app at login, or installs its unit
    /// and leaves it off, as home-manager's module does (ADR 0143).
    Nix,
    /// The AppImage leaves the autostart entry to another installation of
    /// Concierge, such as home-manager's, or to the dotfiles that link the
    /// autostart folder.
    #[cfg_attr(
        all(target_os = "macos", not(test)),
        expect(dead_code, reason = "only Linux has the AppImage")
    )]
    OtherInstallation,
    /// Nothing opens this build at login: the Mac app's binary run outside
    /// its bundle, or on Linux a build that is neither the AppImage nor
    /// started by Nix.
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
            DecidedBy::Nix if cfg!(target_os = "linux") => {
                Some(format!("Change it with `{HOME_MANAGER_OPTION}`."))
            }
            DecidedBy::Nix => {
                Some("Change it where your Nix configuration starts Concierge.".to_owned())
            }
            DecidedBy::OtherInstallation => Some(
                "Concierge is also installed another way here, such as with home-manager, \
                 and the AppImage leaves that installation alone. Change it where that \
                 installation is set up."
                    .to_owned(),
            ),
            DecidedBy::Nothing if cfg!(target_os = "linux") => Some(
                "Only the AppImage or Concierge from Nix opens at login. This build is neither."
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
    use super::{DecidedBy, OpenAtLogin};

    #[test]
    fn only_concierge_decides_with_the_switch() {
        assert!(OpenAtLogin::ON.switchable());
        assert_eq!(OpenAtLogin::OFF.elsewhere(), None);
        for decided_by in [
            DecidedBy::SystemSettings,
            DecidedBy::Nix,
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
    #[cfg(target_os = "linux")]
    fn a_nix_install_names_the_home_manager_option() {
        use super::HOME_MANAGER_OPTION;
        let state = OpenAtLogin {
            on: true,
            decided_by: DecidedBy::Nix,
        };

        assert!(
            state
                .elsewhere()
                .unwrap()
                .contains(&format!("`{HOME_MANAGER_OPTION}`"))
        );
    }
}
