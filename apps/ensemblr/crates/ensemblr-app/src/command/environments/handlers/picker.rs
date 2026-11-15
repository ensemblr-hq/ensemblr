//! B7's handler: Switch Environment opens the Environment picker of the
//! selected Workspace's draft, which is where the choice is made.

use gpui::{App, Entity};

use crate::state::app::{AppState, Ask};

pub(super) fn switch(app: &Entity<AppState>, cx: &mut App) {
    app.update(cx, |_, cx| cx.emit(Ask::OpenEnvironmentPicker));
}
