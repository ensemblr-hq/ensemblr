//! B5's handlers: Add, Manage and Reconnect.

use gpui::{App, Entity, Window};

use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::ui::environments::add;

/// Opens the Add Environment dialog.
pub(super) fn add(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let _view = add::open(app, None, window, cx);
}

/// Opens Settings on its Environments pane.
pub(super) fn manage(app: &Entity<AppState>, cx: &mut App) {
    app.update(cx, |app, cx| {
        let route = Route::opened_from(app.view(), Pane::Environments);
        app.show(View::Settings(route), cx);
    });
}

/// Opens Settings on its Environments pane, scrolled to the Fleet section.
pub(super) fn manage_fleet(app: &Entity<AppState>, cx: &mut App) {
    app.update(cx, |app, cx| {
        let route = Route::opened_from(app.view(), Pane::Environments);
        app.show(View::Settings(route), cx);
        app.request_fleet_in_view(cx);
    });
}

/// Dials every Environment that isn't Ready again.
pub(super) fn reconnect(app: &Entity<AppState>, cx: &mut App) {
    app.update(cx, AppState::reconnect_environments);
}
