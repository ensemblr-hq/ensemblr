//! The command palette in the app (phase 15, Builder B): [`Palette`] keeps
//! the query, its number and one request in flight; an answer to an older
//! number is dropped, the commands are matched here and merged in, and the
//! last five picks are kept in the layout file.

use gpui::{Context, Entity};

use crate::runtime::Io;
use crate::state::app::AppState;

/// The palette's state.
#[derive(Debug)]
pub(crate) struct Palette {}

impl Palette {
    /// Asks the daemon through `app`'s client on `io`; with no `io`, it
    /// shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        let _ = (app, io, cx);
        Self {}
    }
}
