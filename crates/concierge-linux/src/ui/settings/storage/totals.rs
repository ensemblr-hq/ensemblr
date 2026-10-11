//! The Storage pane's totals: everything added up, a bar split by kind of
//! file, and a legend with each kind's size.

use concierge_client::StorageTotals;
use gpui::{
    AnyElement, App, FontWeight, Hsla, IntoElement, ParentElement as _, Styled as _, div, hsla, px,
    relative,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::super::parts::{group, note, section};
use crate::model::previews::size;
use crate::model::storage::{Share, fraction, shares};
use crate::ui::parts::brand;

/// How tall the bar is.
const BAR_HEIGHT: f32 = 10.;

/// How wide a legend dot is.
const DOT_SIZE: f32 = 8.;

/// How wide a legend entry is, so the entries line up in columns.
const LEGEND_ENTRY_WIDTH: f32 = 220.;

/// The colour of each kind, in the order of [`shares`]: hues apart enough
/// to tell in light and dark, the brand's orange for Scratch, and the
/// database in grey as the part no one cleans up.
fn colors(cx: &App) -> [Hsla; 6] {
    [
        brand(),
        hsla(44. / 360., 0.78, 0.55, 1.),
        cx.theme().info,
        hsla(162. / 360., 0.48, 0.42, 1.),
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
            .child(
                h_flex()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(size(whole)),
                    )
                    .child(note("in total", cx)),
            )
            .child(bar(&shares, &colors, whole, cx))
            .child(legend(&shares, &colors, cx))
            .into_any_element(),
    ];
    section("On disk", None, group(rows, cx), cx).into_any_element()
}

/// The bar, each kind as wide as its share of `whole`.
fn bar(shares: &[Share; 6], colors: &[Hsla; 6], whole: u64, cx: &App) -> impl IntoElement {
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
fn legend(shares: &[Share; 6], colors: &[Hsla; 6], cx: &App) -> impl IntoElement {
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
