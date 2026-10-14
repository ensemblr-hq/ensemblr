//! Linux: the AppImage's login autostart entry, which `install` writes and
//! keeps (ADR 0024, 0081). Concierge that isn't the AppImage is the Nix
//! package or a build from source. home-manager's module starts the app with
//! the graphical session as `concierge-ui.service`, as
//! `programs.concierge.ui.autostart` says, and only home-manager changes
//! that.

use std::path::Path;

use super::LoginItems;
use crate::install::autostart::{self, Autostart};
use crate::install::{AppImage, Dirs};
use crate::model::open_at_login::{DecidedBy, OpenAtLogin};

/// The link home-manager makes under `XDG_CONFIG_HOME` for the app's unit
/// while `programs.concierge.ui.autostart` is on (`nix/home-manager.nix`).
const HOME_MANAGER_LINK: &str = "systemd/user/graphical-session.target.wants/concierge-ui.service";

/// The AppImage's autostart entry, or home-manager's unit.
pub(super) struct System;

impl LoginItems for System {
    fn read(&self) -> Result<OpenAtLogin, String> {
        let dirs = Dirs::from_env().map_err(|error| error.to_string())?;
        match AppImage::from_env().map_err(|error| error.to_string())? {
            Some(_) => autostart::state(&dirs)
                .map(|state| from_autostart(state, &dirs))
                .map_err(|error| error.to_string()),
            None => Ok(home_manager(dirs.config())),
        }
    }

    fn set(&self, on: bool) -> Result<OpenAtLogin, String> {
        let dirs = Dirs::from_env().map_err(|error| error.to_string())?;
        match AppImage::from_env().map_err(|error| error.to_string())? {
            Some(appimage) => autostart::set(&appimage, &dirs, on)
                .map(|state| from_autostart(state, &dirs))
                .map_err(|error| error.to_string()),
            None => Ok(home_manager(dirs.config())),
        }
    }
}

/// What the AppImage's autostart entry says. An installation made another
/// way opens the app at login through its entry or home-manager's unit.
fn from_autostart(state: Autostart, dirs: &Dirs) -> OpenAtLogin {
    match state {
        Autostart::On => OpenAtLogin::ON,
        Autostart::Off => OpenAtLogin::OFF,
        Autostart::Elsewhere { on } => OpenAtLogin {
            on: on || home_manager(dirs.config()).on,
            decided_by: DecidedBy::OtherInstallation,
        },
    }
}

/// What home-manager's unit says, under the XDG config directory `config`.
fn home_manager(config: &Path) -> OpenAtLogin {
    OpenAtLogin {
        on: config.join(HOME_MANAGER_LINK).exists(),
        decided_by: DecidedBy::HomeManager,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::{HOME_MANAGER_LINK, home_manager};

    #[test]
    fn home_managers_link_to_the_app_unit_says_it_opens_at_login() {
        let config = tempfile::tempdir().unwrap();
        assert!(!home_manager(config.path()).on);

        let unit = config.path().join("concierge-ui.service");
        fs::write(&unit, "[Service]\n").unwrap();
        let link = config.path().join(HOME_MANAGER_LINK);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(&unit, &link).unwrap();

        assert!(home_manager(config.path()).on);
    }
}
