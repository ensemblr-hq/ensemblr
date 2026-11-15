//! D6's handlers: Add to My Fleet, Remove from Fleet and Fleet…, which act on
//! what the user picked in the Environments pane.

use gpui::{App, Entity, Window};

use crate::state::app::AppState;
use crate::ui::fleet::remove;

/// Runs "Add to My Fleet" for the picked Environment.
pub(super) fn add(app: &Entity<AppState>, cx: &mut App) {
    app.update(cx, |app, cx| {
        if let Some(slot) = app.fleet_add_candidate() {
            app.add_to_fleet(slot, cx);
        }
    });
}

/// Asks before removing the picked member.
pub(super) fn remove(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let picked = {
        let state = app.read(cx);
        state
            .fleet_remove_candidate()
            .and_then(|key| state.fleet_members().into_iter().find(|row| row.key == key))
    };
    if let Some(row) = picked {
        remove::confirm(app, row.key, &row.name, &row.added, window, cx);
    }
}
