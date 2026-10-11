//! What a Settings pane's model has in common with the others: it loads
//! what it shows from the daemon, and says when that failed.

use gpui::{Context, Entity};

use crate::state::app::AppState;

/// A model that loads what its pane shows from the daemon.
pub(crate) trait Loading: Sized + 'static {
    /// The app, whose connection says whether the daemon can answer.
    fn app(&self) -> &Entity<AppState>;

    /// Why the last load failed, if it did.
    fn load_failed(&self) -> Option<&str>;

    /// Asks the daemon again.
    fn load(&mut self, cx: &mut Context<'_, Self>);
}
