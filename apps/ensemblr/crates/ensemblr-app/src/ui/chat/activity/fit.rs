//! Whether the goal's usage fits in the strip after everything that matters
//! more: the complete objective, the status and the background trigger. The
//! objective is the information that identifies the goal, so the usage
//! shows only where it costs the objective nothing; the goal's popover
//! keeps the exact usage. Text is measured in the strip's own type, so the
//! answer follows the words, not a fixed width.

use ensemblr_ui::type_ramp::SMALL;
use gpui::{App, FontWeight, font, px};
use gpui_component::ActiveTheme as _;

/// What a dense ghost trigger spends beside its line: the padding on both
/// sides.
const TRIGGER_PAD: f32 = 16.;

/// A 12 px mark or chevron.
const MARK: f32 = 12.;

/// The gap between a trigger's parts.
const GAP: f32 = 8.;

/// The tight gap between a trigger's line and its chevron, and between the
/// strip's two halves.
const TIGHT: f32 = 4.;

/// What shaping and rounding take past the sum of the letters' advances.
const SLACK: f32 = 16.;

/// The widths, in px, that decide whether the usage fits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Widths {
    /// The strip's own width.
    pub(super) strip: f32,
    /// The goal's objective on one line, whole.
    pub(super) objective: f32,
    /// The goal's status as the strip draws it, mark included.
    pub(super) status: f32,
    /// The usage with its separator.
    pub(super) usage: f32,
    /// The background trigger's line, or none when it doesn't show.
    pub(super) background: Option<f32>,
}

/// Whether the objective, the status, the usage and the background
/// trigger all fit in the strip, with the triggers' own padding, marks and
/// chevrons.
pub(super) fn usage_fits(widths: Widths) -> bool {
    let goal = TRIGGER_PAD + MARK + GAP + widths.objective + GAP + widths.status + TIGHT + MARK;
    let background = widths.background.map_or(0., |line| {
        TIGHT + TRIGGER_PAD + MARK + TIGHT + line + TIGHT + MARK
    });
    goal + GAP + widths.usage + background + SLACK <= widths.strip
}

/// How wide `text` draws in the strip's small step, in px. Where the font
/// can't be found, a letter is taken as half the step's size.
pub(super) fn text_width(text: &str, cx: &App) -> f32 {
    let face = font(cx.theme().font_family.clone());
    let face = gpui::Font {
        weight: FontWeight::NORMAL,
        ..face
    };
    let system = cx.text_system();
    let id = system.resolve_font(&face);
    let size = px(SMALL.size);
    let advances: Option<f32> = text
        .chars()
        .map(|ch| {
            system
                .advance(id, size, ch)
                .ok()
                .map(|advance| f32::from(advance.width))
        })
        .sum();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count of letters, far under f32's integers"
    )]
    let estimate = text.chars().count() as f32 * SMALL.size / 2.;
    advances.unwrap_or(estimate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(strip: f32) -> Widths {
        Widths {
            strip,
            objective: 200.,
            status: 60.,
            usage: 120.,
            background: Some(110.),
        }
    }

    #[test]
    fn the_usage_shows_only_where_everything_before_it_fits() {
        assert!(usage_fits(widths(900.)));
        assert!(!usage_fits(widths(500.)));
    }

    #[test]
    fn a_long_objective_takes_the_room_before_the_usage_does() {
        let long = Widths {
            objective: 420.,
            ..widths(700.)
        };
        assert!(!usage_fits(long));
        assert!(usage_fits(Widths {
            objective: 200.,
            ..long
        }));
    }

    #[test]
    fn no_background_trigger_leaves_its_room_to_the_usage() {
        let with = widths(540.);
        let without = Widths {
            background: None,
            ..with
        };
        assert!(!usage_fits(with));
        assert!(usage_fits(without));
    }
}
