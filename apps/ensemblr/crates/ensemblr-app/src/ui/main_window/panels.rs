//! The hairlines between the Main window's regions (the design language,
//! §3.1), and the right panel's and the dock's edges, which the pointer
//! drags to set the one's width and the other's height. The right panel is
//! phase 10's `ui::review::RightPanel`; the dock is `ui::dock`'s.

use ensemblr_core::WorkspaceId;
use gpui::{
    App, AppContext as _, Context, Div, DragMoveEvent, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use gpui_component::ActiveTheme as _;

use crate::model::layout::{RIGHT_MAX, RIGHT_MIN, dock_dragged};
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

/// What dragging the dock's top edge carries; the dock follows the pointer.
pub(super) struct DockEdge;

impl Render for DockEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}

/// The dock's handle on its top edge.
const HANDLE: (f32, f32) = (32., 4.);

/// The dock's top edge, a small handle at its middle: dragging it sets the
/// dock's height, which the layout keeps for the next start, and opens a
/// collapsed dock; dragged to the bottom, it collapses the dock, keeping
/// the height for when it opens. A double click gives it its share again.
/// The dock is `workspace`'s; its parent is positioned.
pub(super) fn dock_edge(
    layout: Entity<Layout>,
    workspace: Option<WorkspaceId>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let (handle, hover) = (theme.border, theme.muted_foreground);
    let reset = layout.clone();
    div()
        .id("dock-edge")
        .group("dock-edge")
        .absolute()
        .top(px(-GRIP / 2.))
        .left_0()
        .w_full()
        .h(px(GRIP))
        .flex()
        .justify_center()
        .items_center()
        .cursor_row_resize()
        .child(
            div()
                .w(px(HANDLE.0))
                .h(px(HANDLE.1))
                .rounded_full()
                .bg(handle)
                .group_hover("dock-edge", move |style| style.bg(hover)),
        )
        .on_click(move |event, _, cx| {
            if event.click_count() == 2 {
                reset.update(cx, |layout, cx| {
                    layout.update(|saved| saved.dock_height = None, cx);
                });
            }
        })
        .on_drag(DockEdge, |_, _, _, cx| cx.new(|_| DockEdge))
        .on_drag_move(move |event: &DragMoveEvent<DockEdge>, window, cx| {
            let height = dock_dragged(
                window.viewport_size().height.as_f32(),
                event.event.position.y.as_f32(),
            );
            layout.update(cx, |layout, cx| {
                layout.update(
                    |saved| {
                        if let Some(height) = height {
                            saved.dock_height = Some(height);
                        }
                        if let Some(workspace) = workspace {
                            saved.set_dock_open(workspace, height.is_some());
                        }
                    },
                    cx,
                );
            });
        })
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
