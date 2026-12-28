//! Settings panes scrolled down to a group the window's first screen
//! doesn't reach, light and dark, in both chromes, at every size:
//! Appearance's Timeline, where *Load images from the web* is (ADR 0132),
//! Models' Text generation with Advanced open (ADR 0147), and Models'
//! Visibility with its filter in use, at one size.

use ensemblr_ui::snapshots::SIZES;

use super::Chromes;
use super::surface::Surface;

/// Returns the scenes, each turning the wheel over the pane once it has
/// drawn until its group lies in view, wherever the groups above put it.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        Surface {
            name: "settings-appearance-timeline",
            sizes: &SIZES,
            chromes: Chromes::Both,
            build: super::settings::appearance,
            act: Some(|d| d.scroll_into_view("settings-timeline", "settings-pane")),
        },
        Surface {
            name: "settings-models-text-generation-scrolled",
            sizes: &SIZES,
            chromes: Chromes::Both,
            build: super::settings::models_text_generation,
            act: Some(|d| d.scroll_into_view("settings-text-generation", "settings-pane")),
        },
        Surface {
            name: "settings-models-visibility-scrolled",
            sizes: &[SIZES[2]],
            chromes: Chromes::Both,
            build: super::settings::models_visibility,
            act: Some(|d| {
                d.scroll_down("settings-pane", 2000.);
                d.scroll_down("settings-pane", -260.);
            }),
        },
    ]
}
