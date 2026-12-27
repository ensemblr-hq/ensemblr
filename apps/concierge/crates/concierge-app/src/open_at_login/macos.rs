//! macOS: the app's login item, `SMAppService.mainApp` (ADR 0067). Only
//! the app started from its bundle has one. A Nix configuration's launchd
//! agent that starts the app decides instead (ADR 0143).

use ensemblr_desktop::login::main_app::MainApp;
use ensemblr_desktop::login::nix::NixAutostart;

use super::LoginItems;
use crate::app_service::from_bundle;
use crate::login_item;
use crate::model::open_at_login::{DecidedBy, OpenAtLogin};

/// What the binary `just app` builds says: it has no login item.
const UNBUNDLED: OpenAtLogin = OpenAtLogin {
    on: false,
    decided_by: DecidedBy::Nothing,
};

/// The app's login item.
pub(super) struct System;

/// What a Nix configuration's launchd agent decides, if one starts the app.
fn nix() -> Option<OpenAtLogin> {
    NixAutostart::new("concierge-ui.service")
        .read()
        .map(|on| OpenAtLogin {
            on,
            decided_by: DecidedBy::Nix,
        })
}

impl LoginItems for System {
    /// Whether the app opens at login, as Nix or the system says.
    ///
    /// # Errors
    ///
    /// None on macOS.
    fn read(&self) -> Result<OpenAtLogin, String> {
        if let Some(nix) = nix() {
            return Ok(nix);
        }
        if !from_bundle() {
            return Ok(UNBUNDLED);
        }
        Ok(login_item::open_at_login(&MainApp::new()))
    }

    /// Turns the login item `on` or off, unless Nix decides it or the app
    /// has none, and answers where that left it.
    ///
    /// # Errors
    ///
    /// What the system refused, in words for the user.
    fn set(&self, on: bool) -> Result<OpenAtLogin, String> {
        if let Some(nix) = nix() {
            return Ok(nix);
        }
        if !from_bundle() {
            return Ok(UNBUNDLED);
        }
        let registered = login_item::registered_file();
        if registered.is_none() {
            tracing::warn!(
                "neither XDG_STATE_HOME nor HOME is set; the next start may register Concierge \
                 as a login item again"
            );
        }
        login_item::set_open_at_login(&MainApp::new(), registered.as_ref(), on)
    }
}
