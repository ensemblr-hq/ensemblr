//! The right panel and the dock (the design language, §3.1). Their tabs,
//! All files, Changes and Checks, and Setup, Run and Terminal, arrive with
//! phases 10 and 9: until then they show where they will be, disabled with
//! the reason (ADR 0116: disabled, never hidden).

use gpui::{App, Div, IntoElement, ParentElement as _, Pixels, Styled as _, Window, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};

use crate::command::DisabledReason;
use crate::strings::{commands, shell};

/// The height of the right panel's tab strip.
const TAB_STRIP: f32 = 36.;

/// The height of the dock's tab bar, collapsed.
pub(super) const DOCK_BAR: f32 = 28.;

/// Which edge a hairline runs along.
#[derive(Debug, Clone, Copy)]
pub(super) enum Side {
    Left,
    Top,
    Bottom,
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
        Side::Bottom => widths.bottom = width,
    }
    element.border_color(cx.theme().border)
}

/// A tab whose view hasn't arrived yet.
fn waiting_tab(id: &'static str, label: &'static str, height: Pixels) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .h(height)
        .label(label)
        .disabled(true)
        .tooltip(commands::reason(DisabledReason::NotYet))
}

/// The right panel: its tabs, and nothing under them yet.
pub(super) fn right_panel(window: &Window, cx: &App) -> impl IntoElement {
    let [files, changes, checks] = shell::RIGHT_PANEL_TABS;
    v_flex().size_full().child(
        hairline(h_flex(), Side::Bottom, window, cx)
            .h(px(TAB_STRIP))
            .flex_none()
            .gap_1()
            .px_2()
            .child(waiting_tab("right-files", files, px(24.)))
            .child(waiting_tab("right-changes", changes, px(24.)))
            .child(waiting_tab("right-checks", checks, px(24.))),
    )
}

/// The dock, collapsed to its tab bar.
pub(super) fn dock_bar(_: &App) -> impl IntoElement {
    let [setup, run, terminal] = shell::DOCK_TABS;
    h_flex()
        .h(px(DOCK_BAR))
        .gap_1()
        .px_2()
        .child(waiting_tab("dock-setup", setup, px(22.)))
        .child(waiting_tab("dock-run", run, px(22.)))
        .child(waiting_tab("dock-terminal", terminal, px(22.)))
}
