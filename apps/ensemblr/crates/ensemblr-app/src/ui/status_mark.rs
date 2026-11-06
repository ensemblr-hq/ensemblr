//! The 12 px mark a row, a card, a tab and the landing card show (phase 7,
//! Builder B; the design language, §2.3), drawn by `ensemblr_ui`'s marks,
//! which Concierge shares (ADR 0129): a shape per state, the working arc
//! synced at 8 frames a second.

use ensemblr_core::activity::{Mark, NeedsYou};
use gpui::{AnyElement, App, Hsla, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_component::{Icon, IconName};

pub(crate) use ensemblr_ui::status_mark::{SIZE, spinner, tone_color as color};

use crate::model::status::{TabGlyph, Tone, shape, tab_glyph, tone};

/// A tab's icon (the dock's, the chat strip's).
pub(crate) const TAB_ICON: f32 = 14.;

/// A tab's icon for `mark`: `identity` in `ink` at rest, the spinner while
/// it works, a key or an alert in the needs hue while it waits for the
/// user, a crossed circle in the failed hue when it failed.
pub(crate) fn tab_icon(identity: Icon, mark: Mark, ink: Hsla, cx: &App) -> AnyElement {
    let glyph = |icon: Icon, color: Hsla| {
        icon.size(px(TAB_ICON))
            .text_color(color)
            .flex_none()
            .into_any_element()
    };
    match tab_glyph(&mark) {
        TabGlyph::Identity => glyph(identity, ink),
        TabGlyph::Spinner => div()
            .flex_none()
            .size(px(TAB_ICON))
            .child(spinner(TAB_ICON, ink))
            .into_any_element(),
        TabGlyph::Needs(NeedsYou::Password) => glyph(
            Icon::default().path("icons/key.svg"),
            color(Tone::Needs, cx),
        ),
        TabGlyph::Needs(_) => glyph(Icon::new(IconName::CircleAlert), color(Tone::Needs, cx)),
        TabGlyph::Failed => glyph(Icon::new(IconName::CircleX), color(Tone::Failed, cx)),
    }
}

/// `mark`, drawn.
pub(crate) fn status_mark(mark: Mark, cx: &App) -> impl IntoElement {
    ensemblr_ui::status_mark::mark(shape(&mark), tone(&mark), cx)
}
