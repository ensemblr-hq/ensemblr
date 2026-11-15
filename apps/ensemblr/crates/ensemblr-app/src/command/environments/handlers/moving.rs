//! C4's handler: Move to… opens the dialog of the Workspace the command acts
//! on, the Board's selection on the Board and the selected one elsewhere.

use gpui::{App, Entity, Window};

use crate::state::app::AppState;
use crate::ui::move_to;

/// Opens the Move dialog of the Workspace the command acts on.
pub(super) fn move_to(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    if let Some(workspace) = app.read(cx).target() {
        let _view = move_to::open(app, workspace, window, cx);
    }
}
