//! Open in in the app (phase 15, Builder B): [`OpenIn`] loads the targets
//! once at the start and on the menu's Refresh, and launches one with the
//! app's display and activation token.

use gpui::{Context, Entity};

use crate::runtime::Io;
use crate::state::app::AppState;

/// The targets and the primary.
#[derive(Debug)]
pub(crate) struct OpenIn {}

impl OpenIn {
    /// Asks the daemon through `app`'s client on `io`; with no `io`, it
    /// shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        let _ = (app, io, cx);
        Self {}
    }
}
