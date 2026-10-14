//! macOS: the app's login item, `SMAppService.mainApp` (ADR 0067). Only
//! the app started from its bundle has one.

use super::LoginItems;
use crate::app_service::{SystemService, from_bundle};
use crate::login_item;
use crate::model::open_at_login::{DecidedBy, OpenAtLogin};

/// What the binary `just app` builds says: it has no login item.
const UNBUNDLED: OpenAtLogin = OpenAtLogin {
    on: false,
    decided_by: DecidedBy::Nothing,
};

/// The app's login item.
pub(super) struct System;

impl LoginItems for System {
    fn read(&self) -> Result<OpenAtLogin, String> {
        if !from_bundle() {
            return Ok(UNBUNDLED);
        }
        Ok(login_item::open_at_login(&SystemService::main_app()))
    }

    fn set(&self, on: bool) -> Result<OpenAtLogin, String> {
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
        login_item::set_open_at_login(&SystemService::main_app(), registered.as_ref(), on)
    }
}
