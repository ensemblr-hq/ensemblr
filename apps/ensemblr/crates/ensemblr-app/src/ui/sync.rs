//! Phase 16's views (Builder C's, from step 0): the lease badge on a
//! sidebar row and a Board card, the Workspace header's lease pill and
//! Move here, the composer's banner while the lease is elsewhere, the
//! Orphaned-ref notice, the Collaborators sheet, Settings → Account, and
//! the sync status in the sidebar footer. Each enters the views other
//! phases own through one call there, which C adds beside its view.

use gpui::{App, Entity, Window};

use crate::command::sync::SyncCommand;
use crate::state::app::AppState;

/// Runs `id`.
pub(crate) fn run(id: SyncCommand, _app: &Entity<AppState>, _window: &mut Window, _cx: &mut App) {
    tracing::info!(?id, "phase 16's command isn't built yet");
}
