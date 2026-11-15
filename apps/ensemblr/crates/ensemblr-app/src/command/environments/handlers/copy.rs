//! B8's handlers: Copy Settings to… and Copy Sign-in to….

use gpui::{App, Entity, Window};

use crate::state::app::AppState;
use crate::ui::integrations::copy_sign_in;
use crate::ui::settings::copy_settings;

/// Opens the dialog that copies settings.
pub(super) fn copy_settings(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let _view = copy_settings::open(app, window, cx);
}

/// Opens the dialog that copies a sign-in.
pub(super) fn copy_sign_in(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let _view = copy_sign_in::open(app, window, cx);
}
