//! The 12 px mark a row, a card, a tab and the landing card show (phase 7,
//! Builder B; the design language, §2.3): a shape per state, so colour is
//! never the only cue, and the working arc, synced at 8 frames a second so
//! fifty marks cost one redraw (ADR 0108). It honours reduced motion: the
//! arc then rests at the top.

use std::time::Duration;

use ensemblr_core::activity::{Mark, NeedsYou};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Hsla, IntoElement, ParentElement as _,
    Styled as _, Transformation, div, percentage, px, rgb,
};
use gpui_component::{ActiveTheme as _, Icon, IconName};

use crate::model::status::{Shape, TabGlyph, Tone, shape, tab_glyph, tone};

/// The mark's box.
pub(crate) const SIZE: f32 = 12.;

/// One turn of the working arc.
const TURN: Duration = Duration::from_millis(1200);

/// How often the arc redraws.
const FPS: f32 = 8.;

/// The five shapes and the arc, as 12 px masks the text colour fills.
const RING: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><circle cx="6" cy="6" r="3.5" fill="none" stroke="#000" stroke-width="1.5"/></svg>"##;
const DOT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><circle cx="6" cy="6" r="2.5" fill="#000"/></svg>"##;
const ARC: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M6 1A5 5 0 0 1 11 6" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round"/></svg>"##;
const DIAMOND: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M6 1.2 10.8 6 6 10.8 1.2 6Z" fill="#000" stroke="#000" stroke-width="0.6" stroke-linejoin="round"/></svg>"##;
const TRIANGLE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M6 1.8 10.8 10.2H1.2Z" fill="#000" stroke="#000" stroke-width="1" stroke-linejoin="round"/></svg>"##;
const CHECK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M2.4 6.3 4.9 8.7 9.6 3.6" fill="none" stroke="#000" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

thread_local! {
    /// The icons, built once: a clone shares its bytes.
    static ICONS: [Icon; 6] = [RING, DOT, ARC, DIAMOND, TRIANGLE, CHECK]
        .map(|svg| Icon::default().data(svg));
}

/// Which icon of [`ICONS`].
#[derive(Clone, Copy)]
enum Glyph {
    Ring = 0,
    Dot = 1,
    Arc = 2,
    Diamond = 3,
    Triangle = 4,
    Check = 5,
}

fn icon(glyph: Glyph) -> Icon {
    ICONS.with(|icons| icons.get(glyph as usize).cloned().unwrap_or_default())
}

/// `hex` (`0xrrggbb`) as a colour.
fn hex(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// A tone's colour in the theme's mode (the design language, §2.3), in
/// the colour-blind palette Appearance picked (§2.5, phase 15).
pub(crate) fn color(tone: Tone, cx: &App) -> Hsla {
    let dark = cx.theme().is_dark();
    let hues = ensemblr_ui::theme::hues(cx);
    match (tone, dark) {
        (Tone::Ink, _) => cx.theme().foreground,
        (Tone::Idle, false) => hex(0x006e_6a63),
        (Tone::Idle, true) => hex(0x008f_8b84),
        (Tone::Needs, _) => hues.needs,
        (Tone::Failed, _) => hues.failed,
        (Tone::Finished, _) => hues.finished,
    }
}

/// A tab's icon (the dock's, the chat strip's).
pub(crate) const TAB_ICON: f32 = 14.;

/// The spinner a working tab shows in place of its icon: Lucide's
/// loader-circle turning on the marks' synced 8 frames a second, so every
/// spinner and arc on screen costs one redraw.
pub(crate) fn spinner(size: f32, color: Hsla) -> impl IntoElement {
    Icon::new(IconName::LoaderCircle)
        .size(px(size))
        .text_color(color)
        .with_animation(
            "spinner",
            Animation::new(TURN).repeat_synced().with_max_fps(FPS),
            |icon, turned| icon.transform(Transformation::rotate(percentage(turned))),
        )
}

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
    let color = color(tone(&mark), cx);
    let glyph = |glyph: Glyph| icon(glyph).size(px(SIZE)).text_color(color);
    div()
        .relative()
        .flex_none()
        .size(px(SIZE))
        .map(|mark_box| match shape(&mark) {
            Shape::Ring => mark_box.child(glyph(Glyph::Ring)),
            Shape::Diamond => mark_box.child(glyph(Glyph::Diamond)),
            Shape::Triangle => mark_box.child(glyph(Glyph::Triangle)),
            Shape::Check => mark_box.child(glyph(Glyph::Check)),
            Shape::Working => {
                mark_box
                    .child(glyph(Glyph::Dot))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(glyph(Glyph::Arc).with_animation(
                                "working",
                                Animation::new(TURN).repeat_synced().with_max_fps(FPS),
                                |arc, turned| {
                                    arc.transform(Transformation::rotate(percentage(turned)))
                                },
                            )),
                    )
            }
        })
}
