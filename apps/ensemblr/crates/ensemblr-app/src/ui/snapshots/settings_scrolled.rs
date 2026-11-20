//! Settings panes scrolled down to a group the window's first screen
//! doesn't reach, light and dark, in both chromes: Appearance's Timeline,
//! where *Load images from the web* is (ADR 0132), at 1440×900, and
//! Models' Text generation with Advanced open (ADR 0147) at the smallest
//! size.

use ensemblr_ui::snapshots::SIZES;

use super::Chromes;
use super::surface::Surface;

/// 1440×900, alone.
const AT_1440: [(&str, f32, f32); 1] = [("1440x900", 1440., 900.)];

/// The smallest window, alone.
const MIN: [(&str, f32, f32); 1] = [SIZES[0]];

/// Both scenes, each turning the wheel over the pane once it has drawn
/// until its group lies wholly in view, wherever the groups above put it.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        Surface {
            name: "settings-appearance-timeline",
            sizes: &AT_1440,
            chromes: Chromes::Both,
            build: super::settings::appearance,
            act: Some(|d| d.scroll_into_view("settings-timeline", "settings-pane")),
        },
        Surface {
            name: "settings-models-text-generation-scrolled",
            sizes: &MIN,
            chromes: Chromes::Both,
            build: super::settings::models_text_generation,
            act: Some(|d| d.scroll_into_view("settings-text-generation", "settings-pane")),
        },
    ]
}
