//! The context window's ring both composers show beside the microphone
//! (Concierge's, ADR 0042): a whole muted track with the share used drawn
//! over it, so it reads as a gauge at every level and never as a
//! spinner's lone arc, in the accent once the window is mostly full, with
//! the percentage beside it then.

use gpui::prelude::FluentBuilder as _;
use gpui::{App, Div, Hsla, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_component::progress::ProgressCircle;
use gpui_component::{ActiveTheme as _, h_flex};

use crate::type_ramp::TypeRamp as _;

/// How wide the ring is: a little under the toolbar's icons, so it reads
/// as a gauge beside them rather than another button.
pub const RING: f32 = 15.;

/// Past this share of the window the ring takes the accent, so the user
/// sees it coming before the Harness compacts the conversation.
pub const MOSTLY_FULL: f64 = 0.8;

/// How strongly the ring's empty track shows, against the muted text
/// colour. The arc's own circle tints the track a little more on top.
const TRACK_OPACITY: f32 = 0.18;

/// Whether a window `share` used (0 to 1) is mostly full.
#[must_use]
pub fn is_mostly_full(share: f64) -> bool {
    share > MOSTLY_FULL
}

/// The ring's colour for a window `share` used: the muted text colour
/// while there is room, the accent once it is mostly full.
#[must_use]
pub fn color(share: f64, cx: &App) -> Hsla {
    if is_mostly_full(share) {
        crate::theme::accent_mark(cx)
    } else {
        cx.theme().muted_foreground
    }
}

/// What a trigger shows for a window `share` used: the ring, labelled
/// `label` for a screen reader, and once the window is mostly full,
/// `percent` beside it in words, so it reads as a gauge.
#[must_use]
pub fn meter(share: f64, percent: impl Into<SharedString>, label: SharedString, cx: &App) -> Div {
    h_flex()
        .gap_1()
        .child(ring(share, label, cx))
        .when(is_mostly_full(share), |meter| {
            meter.child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(percent.into()),
            )
        })
}

/// The ring alone. `ProgressCircle` tints its own track from the arc's
/// colour, too faint to see at this size, so the track is a full circle
/// of its own underneath.
#[must_use]
pub fn ring(share: f64, label: SharedString, cx: &App) -> Div {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a share from 0 to 1, as a percent"
    )]
    let value = (share.clamp(0., 1.) * 100.) as f32;
    div()
        .relative()
        .flex_none()
        .size(px(RING))
        .child(
            ProgressCircle::new("context-ring-track")
                .value(100.)
                .color(cx.theme().muted_foreground.opacity(TRACK_OPACITY))
                .absolute()
                .size(px(RING)),
        )
        .child(
            ProgressCircle::new("context-ring-fill")
                .value(value)
                .color(color(share, cx))
                .accessibility_label(label)
                .absolute()
                .size(px(RING)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_turns_only_past_four_fifths() {
        assert!(!is_mostly_full(0.5));
        assert!(!is_mostly_full(MOSTLY_FULL));
        assert!(is_mostly_full(0.81));
    }
}
