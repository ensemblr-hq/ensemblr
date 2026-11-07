//! Linux: the AppImage's login autostart entry, which `install` writes and
//! keeps (ADR 0024, 0081). Concierge that isn't the AppImage is the Nix
//! package or a build from source. home-manager's module installs
//! `concierge-ui.service` and has the graphical session want it while
//! `programs.concierge.ui.autostart` is on; then only Nix changes it
//! (ADR 0143). A build from source opens at login through nothing.

use ensemblr_desktop::login::nix::NixAutostart;

use super::LoginItems;
use crate::install::autostart::{self, Autostart};
use crate::install::{AppImage, Dirs};
use crate::model::open_at_login::{DecidedBy, OpenAtLogin};

/// The unit home-manager's module installs (`nix/home-manager.nix`).
const UNIT: &str = "concierge-ui.service";

/// The AppImage's autostart entry, or Nix's unit.
pub(super) struct System;

impl LoginItems for System {
    fn read(&self) -> Result<OpenAtLogin, String> {
        let dirs = Dirs::from_env().map_err(|error| error.to_string())?;
        match AppImage::from_env().map_err(|error| error.to_string())? {
            Some(_) => autostart::state(&dirs)
                .map(from_autostart)
                .map_err(|error| error.to_string()),
            None => Ok(not_the_appimage()),
        }
    }

    fn set(&self, on: bool) -> Result<OpenAtLogin, String> {
        let dirs = Dirs::from_env().map_err(|error| error.to_string())?;
        match AppImage::from_env().map_err(|error| error.to_string())? {
            Some(appimage) => autostart::set(&appimage, &dirs, on)
                .map(from_autostart)
                .map_err(|error| error.to_string()),
            None => Ok(not_the_appimage()),
        }
    }
}

/// What the AppImage's autostart entry says. An installation made another
/// way opens the app at login through its entry or Nix's unit.
fn from_autostart(state: Autostart) -> OpenAtLogin {
    match state {
        Autostart::On => OpenAtLogin::ON,
        Autostart::Off => OpenAtLogin::OFF,
        Autostart::Elsewhere { on } => OpenAtLogin {
            on: on || NixAutostart::new(UNIT).read() == Some(true),
            decided_by: DecidedBy::OtherInstallation,
        },
    }
}

/// Concierge from Nix, as its unit says, or a build that nothing opens at
/// login.
fn not_the_appimage() -> OpenAtLogin {
    match NixAutostart::new(UNIT).read() {
        Some(on) => OpenAtLogin {
            on,
            decided_by: DecidedBy::Nix,
        },
        None => OpenAtLogin {
            on: false,
            decided_by: DecidedBy::Nothing,
        },
    }
}
