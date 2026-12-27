//! Whether the app opens at login, as Settings' General pane shows it: what
//! the system's own list of what starts at login says, and who changes it
//! (ADR 0081).

pub(crate) use ensemblr_desktop::login::{DecidedBy, OpenAtLogin};
use ensemblr_lang::Msg;

use crate::words::{msg, tr, tr_with};

/// Where on macOS the user turns the app, or the daemon, back on once they
/// turned it off.
pub(crate) const LOGIN_ITEMS: Msg = msg("settings-m-open-at-login-login-items");

/// The home-manager option that decides it for the Nix package.
pub(crate) const HOME_MANAGER_OPTION: &str = "programs.concierge.ui.autostart";

/// What the row says where a Nix configuration decides (ADR 0143).
pub(crate) const MANAGED_BY_NIX: Msg = msg("settings-m-open-at-login-managed-by-nix");

/// Opens at login, and the switch changes that.
pub(crate) const ON: OpenAtLogin = OpenAtLogin {
    on: true,
    decided_by: DecidedBy::App,
};

/// Doesn't open at login, and the switch changes that.
pub(crate) const OFF: OpenAtLogin = OpenAtLogin {
    on: false,
    decided_by: DecidedBy::App,
};

/// Returns what the switch looks like after the user flips `state` to `on`,
/// before the system answers.
pub(crate) const fn switched(state: OpenAtLogin, on: bool) -> OpenAtLogin {
    OpenAtLogin { on, ..state }
}

/// Returns where `state` is changed instead, when the switch can't change it,
/// with each command or option in backticks.
pub(crate) fn elsewhere(state: OpenAtLogin) -> Option<String> {
    match state.decided_by {
        DecidedBy::App => None,
        DecidedBy::SystemSettings => Some(tr_with(
            "settings-m-open-at-login-system-settings",
            &[("where", LOGIN_ITEMS.into())],
        )),
        DecidedBy::Nix if cfg!(target_os = "linux") => Some(tr_with(
            "settings-m-open-at-login-nix-linux",
            &[("option", HOME_MANAGER_OPTION.into())],
        )),
        DecidedBy::Nix => Some(tr("settings-m-open-at-login-nix-mac").to_owned()),
        DecidedBy::OtherInstallation => {
            Some(tr("settings-m-open-at-login-other-installation").to_owned())
        }
        DecidedBy::Nothing if cfg!(target_os = "linux") => {
            Some(tr("settings-m-open-at-login-nothing-linux").to_owned())
        }
        DecidedBy::Nothing => Some(tr("settings-m-open-at-login-nothing-mac").to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{DecidedBy, OFF, ON, OpenAtLogin, elsewhere};

    #[test]
    fn only_concierge_decides_with_the_switch() {
        assert!(ON.switchable());
        assert_eq!(elsewhere(OFF), None);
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
            assert!(elsewhere(state).is_some());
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
            elsewhere(state)
                .unwrap()
                .contains(&format!("`{HOME_MANAGER_OPTION}`"))
        );
    }
}
