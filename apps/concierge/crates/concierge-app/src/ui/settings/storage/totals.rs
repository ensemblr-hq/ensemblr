//! The Storage pane's totals: everything added up, a bar split by kind of
//! file, and a legend with each kind's size.

use concierge_client::StorageTotals;
use ensemblr_ui::parts::SmallText as _;
use gpui::{
    AnyElement, App, Font, FontWeight, Hsla, IntoElement, ParentElement as _, Pixels, Styled as _,
    div, font, hsla, px, relative, rems,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::super::parts::{group, section};
use crate::model::previews::size;
use crate::model::storage::{Share, fraction, shares};
use crate::ui::parts::brand;

/// How big the total is, in rems: `text_xl`.
const TOTAL_SIZE: f32 = 1.25;

/// How big the "in total" after it is, in rems: the small text.
const NOTE_SIZE: f32 = ensemblr_ui::parts::SMALL_TEXT;

/// How tall the line the total and its note share is, in rems: Tailwind's
/// for `text_xl`.
const TOTAL_LINE_HEIGHT: f32 = 1.75;

/// How tall the bar is.
const BAR_HEIGHT: f32 = 10.;

/// How wide a legend dot is.
const DOT_SIZE: f32 = 8.;

/// How wide a legend entry is, so the entries line up in columns.
const LEGEND_ENTRY_WIDTH: f32 = 220.;

/// The colour of each kind, in the order of [`shares`]: hues apart enough
/// to tell in light and dark, the brand's orange for Scratch, and the
/// database in grey as the part no one cleans up.
fn colors(cx: &App) -> [Hsla; 8] {
    [
        brand(cx),
        hsla(44. / 360., 0.78, 0.55, 1.),
        cx.theme().info,
        hsla(162. / 360., 0.48, 0.42, 1.),
        hsla(340. / 360., 0.62, 0.58, 1.),
        // Pi sessions: the widest gap on the hue wheel, between the amber
        // and the teal, and far from the brand's orange.
        hsla(100. / 360., 0.5, 0.42, 1.),
        hsla(266. / 360., 0.48, 0.62, 1.),
        cx.theme().muted_foreground.opacity(0.55),
    ]
}

/// The totals' section.
pub(super) fn totals(totals: &StorageTotals, cx: &App) -> AnyElement {
    let whole = totals.sum();
    let shares = shares(totals);
    let colors = colors(cx);
    let rows = vec![
        v_flex()
            .gap_3()
            .px_3()
            .py_3()
            .child(sum(whole, cx))
            .child(bar(&shares, &colors, whole, cx))
            .child(legend(&shares, &colors, cx))
            .into_any_element(),
    ];
    section("On disk", None, group(rows, cx), cx).into_any_element()
}

/// The total, with "in total" after it on the same baseline.
///
/// GPUI's text tells Taffy no baseline, so `items_baseline` lines up the
/// bottoms of the two lines instead, and the smaller note sits low. Both
/// share one line height here, and the note moves down by [`note_drop`].
fn sum(whole: u64, cx: &App) -> impl IntoElement {
    h_flex()
        .gap_2()
        .line_height(rems(TOTAL_LINE_HEIGHT))
        .child(
            div()
                .text_size(rems(TOTAL_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(size(whole)),
        )
        .child(
            div()
                .relative()
                .top(note_drop(cx))
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child("in total"),
        )
}

/// How far the note's baseline sits above the total's on lines of the same
/// height. GPUI centres a line's ascent and descent in its height, so a
/// baseline sits half of ascent less descent below the line's middle.
fn note_drop(cx: &App) -> Pixels {
    let theme = cx.theme();
    let text = cx.text_system();
    let rise = |weight: FontWeight, rem_size: f32| {
        let font_id = text.resolve_font(&Font {
            weight,
            ..font(theme.font_family.clone())
        });
        let font_size = theme.font_size * rem_size;
        // Linux's font metrics give the descent as negative.
        text.ascent(font_id, font_size) - text.descent(font_id, font_size).abs()
    };
    (rise(FontWeight::SEMIBOLD, TOTAL_SIZE) - rise(FontWeight::NORMAL, NOTE_SIZE)) / 2.
}

/// The bar, each kind as wide as its share of `whole`.
fn bar(shares: &[Share; 8], colors: &[Hsla; 8], whole: u64, cx: &App) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(px(BAR_HEIGHT))
        .gap(px(2.))
        .rounded_full()
        .overflow_hidden()
        .bg(cx.theme().muted)
        .children(
            shares
                .iter()
                .zip(colors)
                .filter(|(share, _)| share.bytes > 0)
                .map(|(share, color)| {
                    div()
                        .h_full()
                        // At least a sliver, so a small kind still shows.
                        .min_w(px(3.))
                        .w(relative(fraction(share.bytes, whole)))
                        .bg(*color)
                }),
        )
}

/// Each kind's dot, name and size, wrapping into columns.
fn legend(shares: &[Share; 8], colors: &[Hsla; 8], cx: &App) -> impl IntoElement {
    h_flex()
        .flex_wrap()
        .gap_x_4()
        .gap_y_1p5()
        .children(shares.iter().zip(colors).map(|(share, color)| {
            h_flex()
                .w(px(LEGEND_ENTRY_WIDTH))
                .gap_2()
                .text_sm()
                .child(
                    div()
                        .size(px(DOT_SIZE))
                        .flex_none()
                        .rounded_full()
                        .bg(*color),
                )
                .child(div().child(share.label))
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(size(share.bytes)),
                )
        }))
}
