//! The hairlines between the Main window's regions (the design language,
//! §3.1), and the right panel's edge, which the pointer drags to set its
//! width. The right panel is phase 10's `ui::review::RightPanel`; the
//! dock is `ui::dock`'s.

use gpui::{
    App, AppContext as _, Context, Div, DragMoveEvent, Entity, InteractiveElement as _,
    IntoElement, Render, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::ActiveTheme as _;

use crate::model::layout::{RIGHT_MAX, RIGHT_MIN};
use crate::state::layout::Layout;

/// How wide the strip the pointer grabs is, centred on the hairline.
const GRIP: f32 = 6.;

/// Which edge a hairline runs along.
#[derive(Debug, Clone, Copy)]
pub(super) enum Side {
    Left,
    Top,
}

/// `element` with a line one device pixel wide along `side`, in the
/// panel's border colour: GPUI's borders come in whole logical pixels,
/// which a fractional scale blurs (`docs/gpui.md` §Borders).
pub(super) fn hairline(mut element: Div, side: Side, window: &Window, cx: &App) -> Div {
    let width = Some(px(1. / window.scale_factor()).into());
    let widths = &mut element.style().border_widths;
    match side {
        Side::Left => widths.left = width,
        Side::Top => widths.top = width,
    }
    element.border_color(cx.theme().border)
}

/// What dragging the right panel's edge carries: nothing to draw, the
/// panel itself follows the pointer.
pub(super) struct RightEdge;

impl Render for RightEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}

/// The right panel's left edge: dragging it sets the panel's width, which
/// the layout keeps for the next start. Its parent is positioned.
pub(super) fn right_edge(layout: Entity<Layout>) -> impl IntoElement {
    div()
        .id("right-panel-edge")
        .absolute()
        .top_0()
        .left(px(-GRIP / 2.))
        .w(px(GRIP))
        .h_full()
        .cursor_col_resize()
        .on_drag(RightEdge, |_, _, _, cx| cx.new(|_| RightEdge))
        .on_drag_move(move |event: &DragMoveEvent<RightEdge>, window, cx| {
            // The panel's right side sits the content panel's inset and
            // edge in from the window's.
            let right =
                window.viewport_size().width.as_f32() - ensemblr_ui::chrome::PANEL_INSET - 1.;
            let width = (right - event.event.position.x.as_f32()).clamp(RIGHT_MIN, RIGHT_MAX);
            layout.update(cx, |layout, cx| {
                layout.update(|saved| saved.right_panel_width = Some(width), cx);
            });
        })
}
