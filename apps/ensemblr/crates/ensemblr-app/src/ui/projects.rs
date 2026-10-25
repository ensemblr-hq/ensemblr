//! The two dialogs behind the wizard's Welcome and Ready, and File's Open
//! GitHub Project… and Quick Start… (phase 15 §1.6, Builder B): a filtered,
//! virtualized list of `gh` repositories with a Location, and a new private
//! repository with its Parent folder and GitHub owner. Each ends with the
//! Project's first Workspace open. Their bodies go in `projects/`,
//! declared here.
#![expect(dead_code, reason = "phase 15 step 0: its Builders reach these")]

use gpui::{App, Entity, Window};

use crate::state::app::AppState;

/// Opens the GitHub repositories dialog.
pub(crate) fn open_github(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let _ = (app, window, cx);
}

/// Opens the Quick start dialog.
pub(crate) fn quick_start(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let _ = (app, window, cx);
}
