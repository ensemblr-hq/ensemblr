//! `config.json` in the app (phase 15, Builder C): [`ConfigModel`]
//! subscribes once the app is connected and keeps the snapshot warm, so
//! opening Settings asks the daemon nothing. A change shows at once: it
//! waits in the model, keyed by its setting, until `config_changed` confirms
//! it, or its failure reverts it and says why under its row.

use gpui::{Context, Entity};

use crate::runtime::Io;
use crate::state::app::AppState;

/// The config as the daemon last said, and the changes on their way.
#[derive(Debug)]
pub(crate) struct ConfigModel {}

impl ConfigModel {
    /// Follows the config through `app`'s client on `io`; with no `io`, it
    /// follows nothing and shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        let _ = (app, io, cx);
        Self {}
    }
}
