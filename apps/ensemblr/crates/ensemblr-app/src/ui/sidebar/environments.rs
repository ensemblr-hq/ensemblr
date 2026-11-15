//! Several Environments in the sidebar (phase 19, ADR 0189): the mark that
//! says which Machine a Workspace runs on. The Environments themselves are
//! the footer's globe popover (`globe`). Nothing here shows for someone with
//! only their own Environment.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::ActiveTheme as _;

use crate::state::app::AppState;
use crate::strings::picker as words;

/// The mark's height: a step under a status pill, which stands in a taller
/// line.
const CHIP_HEIGHT: f32 = 16.;

/// The Machine's name for a Workspace's row or card, while the app has more
/// than one Environment in its list; `None` for someone with one.
pub(crate) fn mark_text(app: &AppState, workspace: WorkspaceId) -> Option<String> {
    app.environment_mark(workspace)
}

/// The mark itself: the Machine's name in a small muted pill, its tip saying
/// what it is.
pub(crate) fn chip(id: ElementId, name: &str, cx: &App) -> impl IntoElement + use<> {
    div()
        .id(id)
        .flex_none()
        .max_w(px(110.))
        .tip(words::mark_tip(name))
        .child(
            div()
                .h(px(CHIP_HEIGHT))
                .px(px(6.))
                .flex()
                .items_center()
                .rounded_full()
                .bg(cx.theme().foreground.opacity(0.06))
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .whitespace_nowrap()
                .truncate()
                .child(name.to_owned()),
        )
}
