//! What Linear's Work on issue asks the window for (phase 26): the app in
//! front, then the Workspace opened, or the reason the issue was refused.
//! Unlike an agent's focus request, it moves the user: they picked the
//! menu item in Linear to be taken here.
use ensemblr_client::WorkOnIssue;
use gpui::{App, Entity};

use crate::state::app::AppState;

/// Raises the Main window, opening it when none is, then shows what
/// `update` says.
///
/// `app` is the app's state, `update` what the daemon sent, `cx` the app.
pub(super) fn bring(app: &Entity<AppState>, update: &WorkOnIssue, cx: &mut App) {
    let window = crate::app::raise_main(cx);
    match update {
        WorkOnIssue::Opened { workspace, seed } => {
            crate::state::work_on_issue::opened(app, *workspace, *seed, window, cx);
        }
        WorkOnIssue::Refused {
            identifier,
            failure,
        } => crate::state::work_on_issue::refused(app, identifier, failure, window, cx),
    }
}
