//! The Settings nav both apps draw in the sidebar's place, as Linear's
//! preferences do: ← Back with its Esc cap, then each group's heading over
//! its pages, a 28 px row each with a 16 px icon. It sits on the chrome as
//! the sidebar does, with no background of its own. Each app says what the
//! rows are and what a click does; the shape is here.

pub mod icons;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Stateful, Styled, div, px,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use crate::focus::{Reach as _, Reachable};
use crate::icon_size::Row as _;
use crate::type_ramp::TypeRamp as _;

/// A nav row's height, the sidebar's.
pub const ROW_HEIGHT: f32 = 28.;

/// A group heading's height: its words sit at the bottom, a step over the
/// first row.
const HEADING_HEIGHT: f32 = 24.;

/// The nav: `back` pinned at the top, `items` (headings, rows, and
/// [`gap`]s between groups) scrolling under it at the minimum height.
#[must_use]
pub fn column(back: AnyElement, items: Vec<AnyElement>) -> Stateful<Div> {
    crate::parts::no_text_selection(v_flex())
        .id("settings-nav")
        .size_full()
        .min_w_0()
        .child(v_flex().flex_none().px_2().pt_1().pb_1().child(back))
        .child(
            v_flex()
                .id("settings-nav-panes")
                .flex_1()
                .min_h_0()
                .px_2()
                .pb_3()
                .overflow_y_scrollbar()
                .children(items),
        )
}

/// The room between one group and the next heading.
#[must_use]
pub fn gap() -> AnyElement {
    div().h_3().flex_none().into_any_element()
}

/// A group's heading: small, medium, muted.
pub fn heading(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .h(px(HEADING_HEIGHT))
        .flex_none()
        .px_2()
        .pb_1()
        .flex()
        .items_end()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
        .into_any_element()
}

/// ← Back, with the Esc cap that does the same; the keyboard reaches it.
/// The app adds the click.
pub fn back(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Reachable {
    frame(id.into(), false, true, cx)
        .reachable()
        .child(
            Icon::new(IconName::ArrowLeft)
                .medium()
                .text_color(cx.theme().muted_foreground),
        )
        .child(div().flex_1().child(label.into()))
        .child(crate::parts::keycap("Esc", cx))
}

/// A page's row: its icon and name, the selection's fill when it shows,
/// its name muted when it can't be opened; the keyboard reaches it. The
/// app adds the click.
pub fn item(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    active: bool,
    enabled: bool,
    cx: &App,
) -> Reachable {
    frame(id.into(), active, enabled, cx)
        .reachable()
        .child(icon.medium().text_color(cx.theme().muted_foreground))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(!enabled, |label| {
                    label.text_color(cx.theme().muted_foreground)
                })
                .child(label.into()),
        )
}

/// An icon the default bundle leaves out, from its SVG in [`icons`].
#[must_use]
pub fn svg_icon(svg: &'static [u8]) -> Icon {
    Icon::default().data(svg)
}

/// How much stronger the selection's accent is laid on in Dark.
const DARK_BOOST: f32 = 2.5;

/// The accent at `strength`, laid on the chrome's colour as one opaque
/// fill. Dark's accent, a faint white, drew nothing over the translucent
/// chrome on macOS, so there it is laid on stronger.
fn fill(strength: f32, cx: &App) -> gpui::Hsla {
    let theme = cx.theme();
    let boost = if theme.mode.is_dark() { DARK_BOOST } else { 1. };
    let accent = gpui::Hsla {
        a: (theme.sidebar_accent.a * strength * boost).min(1.),
        ..theme.sidebar_accent
    };
    gpui::Hsla {
        a: 1.,
        ..theme.sidebar
    }
    .blend(accent)
}

/// A nav row's frame: the sidebar's nav row.
fn frame(id: ElementId, active: bool, enabled: bool, cx: &App) -> Stateful<Div> {
    h_flex()
        .id(id)
        .h(px(ROW_HEIGHT))
        .flex_none()
        .gap_2()
        .px_2()
        .rounded_md()
        .text_body()
        .text_color(cx.theme().sidebar_foreground)
        .when(enabled, Styled::cursor_pointer)
        .when(active, |row| {
            row.bg(fill(1., cx)).font_weight(FontWeight::MEDIUM)
        })
        .when(!active && enabled, |row| {
            row.hover(|style| style.bg(fill(0.6, cx)))
        })
}
