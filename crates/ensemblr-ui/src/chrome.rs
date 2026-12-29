//! The content panel and the raised controls on the chrome, Concierge's
//! (`concierge-app`'s `ui/main_window.rs`), shared so both apps look like
//! one family (the design language, §3.1; ADR 0119).
//!
//! The frame paints the chrome behind the title band and the sidebar; the
//! work sits on one panel inset from it, which lets a little of the blur
//! through. Controls on the chrome are raised off it.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, BoxShadow, Hsla, IntoElement, ParentElement as _, Styled, div, hsla, point, px,
};
use gpui_component::ActiveTheme as _;
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};

use crate::window_frame;

/// The gap between the content panel and the frame's right and bottom
/// edges, so the panel's corners clear the frame's.
pub const PANEL_INSET: f32 = 6.;

/// How round the content panel's corners are.
pub const PANEL_RADIUS: f32 = 9.;

/// How opaque the content panel is. It lets a little of the blurred
/// desktop through the chrome; what sits on it stays solid.
pub const PANEL_OPACITY: f32 = 0.78;

/// The panel the window's content sits on: `content`, filled with the
/// theme's background at [`PANEL_OPACITY`] where something blurs behind the
/// chrome and opaque where nothing does. With `sidebar_hidden`, it clears
/// the frame's left edge as it clears the right.
pub fn panel(sidebar_hidden: bool, content: AnyElement, cx: &App) -> impl IntoElement {
    div()
        .flex_1()
        .h_full()
        .min_w_0()
        .when(sidebar_hidden, |panel| panel.pl(px(PANEL_INSET)))
        .pr(px(PANEL_INSET))
        .pb(px(PANEL_INSET))
        .child(
            div()
                .size_full()
                .overflow_hidden()
                .rounded(px(PANEL_RADIUS))
                .border_1()
                .border_color(cx.theme().sidebar_border)
                .bg(window_frame::see_through(
                    cx.theme().background.opacity(PANEL_OPACITY),
                    cx,
                ))
                .child(content),
        )
}

/// The fill of a control that sits on the translucent chrome, such as a
/// New button and the search box: lighter than the chrome in both modes,
/// so it stands out whatever the blur behind it shows.
#[must_use]
pub fn raised_fill_color(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        hsla(0., 0., 1., 0.08)
    } else {
        hsla(0., 0., 1., 0.62)
    }
}

/// `button` raised off the chrome like the search box: the same fill and
/// edge, lighter under the pointer, and pressed a step past that: in the
/// light look a shade darker than the chrome, since a lighter one reads as
/// rest against white.
///
/// The fill and the border are set on the button itself: a custom variant
/// mixes its colour towards black and draws no border.
/// How much ink a pressed raised control takes in the light look.
const PRESSED_INK_LIGHT: f32 = 0.08;

#[must_use]
pub fn raised(button: Button, cx: &App) -> Button {
    let fill = raised_fill_color(cx);
    let step = if cx.theme().is_dark() { 0.05 } else { 0.2 };
    let variant = ButtonCustomVariant::new(cx)
        .color(fill)
        .hover(Hsla {
            a: fill.a + step,
            ..fill
        })
        .active(if cx.theme().is_dark() {
            Hsla {
                a: fill.a + 2. * step,
                ..fill
            }
        } else {
            hsla(0., 0., 0., PRESSED_INK_LIGHT)
        })
        .foreground(cx.theme().sidebar_foreground);
    button
        .custom(variant)
        .bg(fill)
        .border_1()
        .border_color(raised_edge(cx))
}

/// The edge of a raised control: a clear line against the chrome, and a
/// control's 3:1 edge under increased contrast (phase 15 §1.9).
#[must_use]
pub fn raised_edge(cx: &App) -> Hsla {
    if crate::theme::contrast(cx) == crate::theme::Contrast::Increased {
        cx.theme().input
    } else if cx.theme().is_dark() {
        hsla(0., 0., 1., 0.13)
    } else {
        hsla(0., 0., 0., 0.12)
    }
}

/// A surface that floats over the window (a tooltip, a popover, a dialog)
/// in dark: its edge in the input's stronger grey and a deeper shadow,
/// since the border and light's faint shadow vanish between two
/// near-blacks. Light keeps what the surface set, so it can't change.
#[must_use]
pub fn floating<E: Styled>(surface: E, cx: &App) -> E {
    if cx.theme().is_dark() {
        surface
            .border_color(cx.theme().input)
            .shadow(dark_float_shadow())
    } else {
        surface
    }
}

/// A gpui-component `Popover` (or anything drawn with its
/// `popover_style`) raised like every other overlay in dark: a crisp ring
/// in the input's stronger edge where gpui-component draws its 10% ink ring
/// (about 1.3:1, lost over cards), and the deeper shadow. The ring sits
/// outside the surface, as gpui-component's does, so nothing moves. Light
/// keeps gpui-component's ring and shadow.
///
/// gpui-component's `PopupMenu` can't be styled from outside; it gets the
/// raised dark `popover.background` only.
#[must_use]
pub fn overlay<E: Styled>(popover: E, cx: &App) -> E {
    if cx.theme().is_dark() {
        popover.shadow(overlay_shadow(cx))
    } else {
        popover
    }
}

/// How tall the fade is where a list ends above what covers its foot, or
/// starts below what covers its head.
pub const OVERLAY_FADE: f32 = crate::space::CARD;

/// A fade into `background` over the last [`OVERLAY_FADE`] of a list that
/// ends on that surface, such as the sidebar's chrome, laid at the list's
/// bottom edge above whatever covers its foot, so a line running under it
/// dissolves instead of being sliced. It takes no clicks.
#[must_use]
pub fn fade_into(background: Hsla) -> gpui::Div {
    fade(background.opacity(0.), background)
}

/// [`fade_into`] turned over: out of `background` across the first
/// [`OVERLAY_FADE`] of a list scrolled under that surface, laid at the
/// list's top edge, so a row scrolled up under what sits above dissolves
/// instead of being sliced. It takes no clicks.
#[must_use]
pub fn fade_from(background: Hsla) -> gpui::Div {
    fade(background, background.opacity(0.))
}

/// An [`OVERLAY_FADE`]-tall band across its parent, `top` at its top
/// edge running to `bottom` at its bottom edge.
fn fade(top: Hsla, bottom: Hsla) -> gpui::Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(OVERLAY_FADE))
        .bg(downward(top, bottom))
}

/// [`fade_into`]'s fill, for a fade that is painted rather than laid out.
pub(crate) fn fade_fill(background: Hsla) -> gpui::Background {
    downward(background.opacity(0.), background)
}

/// A gradient from `top` at the top edge to `bottom` at the bottom edge.
fn downward(top: Hsla, bottom: Hsla) -> gpui::Background {
    gpui::linear_gradient(
        180.,
        gpui::linear_color_stop(top, 0.),
        gpui::linear_color_stop(bottom, 1.),
    )
}

/// [`overlay`]'s shadow: the ring, then [`dark_float_shadow`].
fn overlay_shadow(cx: &App) -> Vec<BoxShadow> {
    let ring = BoxShadow {
        color: cx.theme().input,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.),
        inset: false,
    };
    std::iter::once(ring).chain(dark_float_shadow()).collect()
}

/// The shadow under an open dialog, in both modes: deep in dark, where
/// the dimmed window is near black; a soft lift in light.
#[must_use]
pub fn dialog_shadow(dark: bool) -> Vec<BoxShadow> {
    if dark {
        return dark_float_shadow()
            .into_iter()
            .chain(std::iter::once(BoxShadow {
                color: hsla(0., 0., 0., 0.4),
                offset: point(px(0.), px(16.)),
                blur_radius: px(32.),
                spread_radius: px(0.),
                inset: false,
            }))
            .collect();
    }
    vec![
        BoxShadow {
            color: hsla(0., 0., 0., 0.12),
            offset: point(px(0.), px(12.)),
            blur_radius: px(24.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: hsla(0., 0., 0., 0.08),
            offset: point(px(0.), px(2.)),
            blur_radius: px(4.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

/// The shadow under a floating surface in dark: black strong enough to
/// show on a near-black page, as light's soft grey shows on white.
fn dark_float_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: hsla(0., 0., 0., 0.5),
            offset: point(px(0.), px(6.)),
            blur_radius: px(16.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: hsla(0., 0., 0., 0.35),
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}
