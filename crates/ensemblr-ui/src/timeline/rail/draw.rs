//! How the rail draws: its ticks, and the card a tick previews its prompt
//! in.

use std::ops::Range;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnchoredPositionMode, AnyElement, ClickEvent, Context, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, anchored, canvas, deferred, div, point, px,
};
use gpui_component::{ActiveTheme as _, v_flex};

use super::Rail;
use super::model::{
    EDGE, PITCH, RAIL_PAD, RAIL_WIDTH, RailPrompt, falloff, shows, slots, span, strength,
};
use crate::theme::{self, Contrast};
use crate::type_ramp::TypeRamp as _;

/// Where a tick starts, from the rail's left edge, in px.
const TICK_INSET: f32 = 4.;

/// A tick's length at rest, in px.
const TICK: f32 = 9.;

/// A tick's length under the pointer, in px.
const HOVERED_TICK: f32 = 12.;

/// The current prompt's tick's length, in px: it ends 4 px inside the rail.
const CURRENT_TICK: f32 = 16.;

/// A tick's thickness, in px.
const THICKNESS: f32 = 2.;

/// The preview card's width, in px.
const CARD_WIDTH: f32 = 320.;

/// The room between the rail and its card, in px.
const CARD_GAP: f32 = crate::space::INLINE;

/// How far above its tick's row the card starts, in px, so its title sits
/// about level with the tick.
const CARD_LIFT: f32 = 14.;

/// The least room the card keeps from the window's edges, in px.
const CARD_MARGIN: f32 = crate::space::INLINE;

/// How many lines of the reply the card shows.
const REPLY_LINES: usize = 3;

/// The rail of `rail`'s prompts, or nothing where it doesn't show. It lies
/// against the history's left edge over the full height, so its ticks centre
/// level with the middle of what the reader is reading. The view it sits in
/// puts [`watch`] beside it, which redraws it once the probe has measured a
/// new frame.
pub(super) fn rail(rail: &Rail, cx: &mut Context<'_, Rail>) -> AnyElement {
    let root = div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(EDGE))
        .w(px(RAIL_WIDTH));
    let count = rail.prompts.len();
    let Some((_, height)) = rail.drawn.size.filter(|(width, _)| shows(count, *width)) else {
        return root.into_any_element();
    };
    let at = rail.drawn.at;
    let shown = span(count, at, slots(height));
    root.child(
        v_flex()
            .id("timeline-rail")
            .debug_selector(|| "timeline-rail".to_owned())
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| this.wake(*hovered, cx)))
            .size_full()
            .justify_center()
            .py(px(RAIL_PAD))
            .children(shown.clone().map(|index| tick(rail, index, at, &shown, cx))),
    )
    .into_any_element()
}

/// A zero-size canvas, painted after the list, that redraws `rail` when
/// its probe moved the current prompt or its size from what the rail last
/// drew from, and not for every row scrolled past: the frame that redraw
/// costs ends the run of scrolled frames gpui-fast moves a layer for.
///
/// The rail renders before the list lays out, so on its own it would be a
/// frame behind. The view the list is in puts this canvas after the list,
/// not the rail itself: that view draws again whenever the list moves, while
/// gpui-fast draws the rail from the last frame until something it read
/// changes, and the probe isn't an entity.
#[must_use]
pub fn watch(rail: &Entity<Rail>) -> impl IntoElement {
    let this = rail.downgrade();
    canvas(
        move |_, _, cx| {
            let moved = this
                .upgrade()
                .map(|rail| rail.read(cx))
                .is_some_and(|rail| rail.measured() != rail.drawn);
            if moved {
                cx.defer(move |cx| {
                    let _gone = this.update(cx, |_, cx| cx.notify());
                });
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
}

/// The tick of the prompt at `index`, with its card when it shows.
fn tick(
    rail: &Rail,
    index: usize,
    at: Option<usize>,
    shown: &Range<usize>,
    cx: &mut Context<'_, Rail>,
) -> AnyElement {
    let hovered = rail.hovered == Some(index);
    let near = at.and_then(|at| falloff(at.abs_diff(index)));
    let resting = resting(rail.lit(), cx);
    let (length, color) = if at == Some(index) {
        (CURRENT_TICK, theme::accent_mark(cx))
    } else if hovered {
        (HOVERED_TICK, cx.theme().foreground.opacity(0.7))
    } else if let Some((length, lift)) = near {
        (length, mix(resting, cx.theme().foreground, lift))
    } else {
        (TICK, resting)
    };
    let color = color.opacity(strength(index, shown, rail.prompts.len()));
    let card = (rail.carded() == Some(index))
        .then(|| rail.prompts.get(index).map(|prompt| card(prompt, cx)))
        .flatten();
    div()
        .id(("timeline-rail-tick", index))
        .debug_selector(|| format!("rail-tick-{index}"))
        .relative()
        .flex_none()
        .h(px(PITCH))
        .w(px(RAIL_WIDTH))
        .flex()
        .items_center()
        .pl(px(TICK_INSET))
        .cursor_pointer()
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            this.hover(index, *hovered, cx);
        }))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.jump_to(index, window, cx);
        }))
        .child(
            div()
                .flex_none()
                .h(px(THICKNESS))
                .w(px(length))
                .rounded_full()
                .bg(color),
        )
        .children(card)
        .into_any_element()
}

/// How much of the secondary ink a tick keeps at rest, when the rail isn't
/// [`Rail::lit`]: enough to see, soft enough to stay out of the reading.
const RESTING_INK: f32 = 0.5;

/// A tick's colour when it isn't current, hovered or near the current one:
/// the secondary ink, softened at rest, and whole when the rail is `lit` or
/// under increased contrast, where it holds 7:1.
fn resting(lit: bool, cx: &Context<'_, Rail>) -> Hsla {
    let muted = cx.theme().muted_foreground;
    if lit || theme::contrast(cx) == Contrast::Increased {
        muted
    } else {
        muted.opacity(RESTING_INK)
    }
}

/// `from` taken `by` (0 to 1) of the way to `to`: its lightness, saturation
/// and opacity. The rail's inks are neutral, so the hue stays `from`'s.
fn mix(from: Hsla, to: Hsla, by: f32) -> Hsla {
    let step = |a: f32, b: f32| a + (b - a) * by;
    Hsla {
        h: from.h,
        s: step(from.s, to.s),
        l: step(from.l, to.l),
        a: step(from.a, to.a),
    }
}

/// The card that previews `prompt` beside its tick: the prompt's first
/// line, then the reply's opening lines, muted. It floats over the history
/// and stays inside the window.
fn card(prompt: &RailPrompt, cx: &Context<'_, Rail>) -> AnyElement {
    let theme = cx.theme();
    let body = crate::tooltip::surface(cx)
        .debug_selector(|| "rail-card".to_owned())
        .flex()
        .flex_col()
        .w(px(CARD_WIDTH))
        .gap_1()
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.popover_foreground)
                .truncate()
                .child(prompt.title.clone()),
        )
        .when(!prompt.reply.is_empty(), |card| {
            card.child(
                div()
                    .text_body()
                    .text_color(theme.muted_foreground)
                    .line_clamp(REPLY_LINES)
                    .text_ellipsis()
                    .child(prompt.reply.clone()),
            )
        });
    // Out of the row's flow, so the card is placed from the row's corner.
    div()
        .absolute()
        .top_0()
        .left_0()
        .child(
            deferred(
                anchored()
                    .position_mode(AnchoredPositionMode::Local)
                    .position(point(px(RAIL_WIDTH + CARD_GAP), px(-CARD_LIFT)))
                    .snap_to_window_with_margin(px(CARD_MARGIN))
                    .child(body),
            )
            .with_priority(1),
        )
        .into_any_element()
}
