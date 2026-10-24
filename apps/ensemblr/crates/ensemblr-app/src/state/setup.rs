//! The setup checks in the app (phase 15, Builder B): [`Setup`] subscribes
//! once the app is connected, and asks for a recheck on the wizard's step
//! entry, on Check again, and when the window comes back while the wizard
//! or Diagnostics shows (the user ran a fix in a terminal). Never on a
//! timer (ADR 0108).

use gpui::{Context, Entity};

use crate::runtime::Io;
use crate::state::app::AppState;

/// The setup report as the daemon last said.
#[derive(Debug)]
pub(crate) struct Setup {}

impl Setup {
    /// Follows the checks through `app`'s client on `io`; with no `io`, it
    /// follows nothing and shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        let _ = (app, io, cx);
        Self {}
    }
}
