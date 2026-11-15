//! A running Move on a sidebar row or a Board card: where it goes and a thin
//! bar that fills as the package moves. A row has one line, so it says where
//! and keeps the step in its tooltip; a card says both and offers Cancel
//! until the Move reaches its commit point.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, Div, ElementId, Entity, InteractiveElement as _, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::progress::Progress;
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use crate::model::moving::MoveProgress;
use crate::state::app::AppState;
use crate::strings::moving as words;

/// How wide a row's bar is.
const ROW_BAR: f32 = 40.;

fn bar(progress: &MoveProgress, id: String, cx: &App) -> Progress {
    Progress::new(SharedString::from(id))
        .value(progress.fraction() * 100.)
        .color(cx.theme().foreground)
        .xsmall()
}

/// A sidebar row's second line for `workspace`'s Move, or `None` while none
/// runs.
pub(crate) fn row_line(state: &AppState, workspace: WorkspaceId, cx: &App) -> Option<Div> {
    let progress = state.move_progress(workspace)?;
    let line = h_flex()
        .id(ElementId::from(SharedString::from(format!(
            "move-row-{workspace}"
        ))))
        .w_full()
        .min_w_0()
        .gap_2()
        .items_center()
        .tip(progress.line())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(progress.short()),
        )
        .child(div().flex_none().w(px(ROW_BAR)).child(bar(
            progress,
            format!("move-bar-row-{workspace}"),
            cx,
        )));
    Some(div().w_full().min_w_0().child(line))
}

/// A Board card's second line for `workspace`'s Move: the step, Cancel
/// while it can be stopped, and the bar under them.
pub(crate) fn card_line(app: &Entity<AppState>, workspace: WorkspaceId, cx: &App) -> Option<Div> {
    let state = app.read(cx);
    let progress = state.move_progress(workspace)?;
    let stop = progress.can_cancel().then(|| {
        let app = app.clone();
        Button::new(SharedString::from(format!("move-cancel-{workspace}")))
            .ghost()
            .dense()
            .icon(IconName::Close)
            .tip(words::CANCEL_TIP)
            .on_click(move |_, window, cx| {
                let handle = Some(window.window_handle());
                app.update(cx, |app, cx| app.cancel_move(workspace, handle, cx));
            })
    });
    Some(
        v_flex()
            .w_full()
            .min_w_0()
            .gap_1()
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(progress.line()),
                    )
                    .children(stop),
            )
            .child(bar(progress, format!("move-bar-card-{workspace}"), cx)),
    )
}
