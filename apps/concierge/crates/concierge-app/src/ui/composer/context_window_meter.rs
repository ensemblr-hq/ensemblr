//! The context window meter in the composer's row of buttons: a small ring
//! that fills as the conversation grows and turns the brand's orange once
//! the window is mostly full, so the user sees it coming before Claude Code
//! compacts. Clicking it opens a panel with the tokens used, a bar and the
//! percentage (ADR 0042). A Task with no reading yet shows no meter.

use concierge_client::ContextWindowUsage;
use concierge_core::Harness;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, Div, FontWeight, Hsla, ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::progress::{Progress, ProgressCircle};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::context_window::{
    fraction, is_mostly_full, nearly_full, percent, summary, tokens,
};
use crate::ui::parts::brand;

/// How wide the ring is: a little under the toolbar's icons, so it reads as
/// a gauge beside them rather than another button.
const RING: f32 = 15.;

/// How strongly the ring's empty track shows, against the muted text
/// colour. The arc's own circle tints the track a little more on top.
const TRACK_OPACITY: f32 = 0.18;

/// How wide the panel is.
const PANEL_WIDTH: f32 = 248.;

/// The meter for `usage`: the ring, which opens the panel.
pub(crate) fn meter(usage: ContextWindowUsage, harness: Harness, cx: &App) -> Popover {
    let label = summary(usage);
    ensemblr_ui::chrome::overlay(Popover::new("context-window-meter"), cx)
        .anchor(Anchor::BottomRight)
        .trigger(
            Button::new("context-window-meter-ring")
                .dense()
                .ghost()
                .compact()
                .tip(label.clone())
                .child(h_flex()
                        .gap_1()
                        .child(ring(usage, label.into(), cx))
                        // Mostly full, it says how full in words too, so
                        // the ring reads as a gauge and not as a spinner.
                        .when(is_mostly_full(usage), |meter| {
                            meter.child(
                                div()
                                    .text_small()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{}%", percent(usage))),
                            )
                        })),
        )
        .content(move |_, _, cx| panel(usage, harness, cx))
}

/// The ring: a whole, muted track with the share used drawn over it, so it
/// reads as a gauge at every level and never as a spinner's lone arc.
/// `ProgressCircle` tints its own track from the arc's colour, too faint to
/// see at this size, so the track is a full circle of its own underneath.
fn ring(usage: ContextWindowUsage, label: SharedString, cx: &App) -> Div {
    div()
        .relative()
        .size(px(RING))
        .child(
            ProgressCircle::new("context-window-meter-track")
                .value(100.)
                .color(track_color(cx))
                .absolute()
                .size(px(RING)),
        )
        .child(
            ProgressCircle::new("context-window-meter-fill")
                .value(fraction(usage) * 100.)
                .color(meter_color(usage, cx))
                .accessibility_label(label)
                .absolute()
                .size(px(RING)),
        )
}

/// The ring's empty track: the muted text colour, faded enough that the
/// share used stands out on it in light and dark themes alike.
fn track_color(cx: &App) -> Hsla {
    cx.theme().muted_foreground.opacity(TRACK_OPACITY)
}

/// The details: "Context window", the tokens used of the window's, a bar
/// and the share used.
pub(crate) fn panel(usage: ContextWindowUsage, harness: Harness, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .w(px(PANEL_WIDTH))
        .gap_2()
        .child(
            h_flex()
                .justify_between()
                .items_baseline()
                .gap_3()
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child("Context window"),
                )
                .child(
                    div()
                        .text_small()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(muted)
                        .child(tokens(usage)),
                ),
        )
        .child(
            Progress::new("context-window-meter-bar")
                .value(fraction(usage) * 100.)
                .color(meter_color(usage, cx)),
        )
        .child(
            div()
                .text_small()
                .text_color(muted)
                .child(format!("{}% used", percent(usage))),
        )
        .when(is_mostly_full(usage), |panel| {
            panel.child(
                div()
                    .text_small()
                    .text_color(muted)
                    .child(nearly_full(harness)),
            )
        })
}

/// The meter's colour: the muted text colour while there is room, the
/// brand's orange once the window is mostly full.
fn meter_color(usage: ContextWindowUsage, cx: &App) -> Hsla {
    if is_mostly_full(usage) {
        brand(cx)
    } else {
        cx.theme().muted_foreground
    }
}
