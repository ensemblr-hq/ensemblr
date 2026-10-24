//! What a tab with nothing in it yet shows (phase 8, Builder B): a draft
//! tab's one sentence over its composer, at the bottom, where the
//! conversation will start (DL §3.1, bottom anchored).

use ensemblr_core::WorkspaceId;
use gpui::{AnyElement, App, IntoElement as _};

use crate::state::app::AppState;

/// The empty state of `workspace`'s draft tab.
pub(crate) fn empty_state(app: &AppState, workspace: WorkspaceId, cx: &App) -> AnyElement {
    let _ = (app, workspace, cx);
    gpui::Empty.into_any_element()
}
