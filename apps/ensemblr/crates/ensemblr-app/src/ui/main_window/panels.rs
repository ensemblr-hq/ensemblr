//! The hairlines between the Main window's regions (the design language,
//! §3.1). The right panel is phase 10's `ui::review::RightPanel`; the
//! dock is `ui::dock`'s.

use gpui::{App, Div, Styled as _, Window, px};
use gpui_component::ActiveTheme as _;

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
