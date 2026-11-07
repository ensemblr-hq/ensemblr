use gpui::TestAppContext;
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

use super::{DISABLED_OPACITY, Fill, QUIET_ALPHA, danger_hover, focus_ring};
use crate::theme::{self, HOVER_ALPHA, Look};

/// The fills are Concierge's: its Task list's selected ink, 60% of it
/// under the pointer, and its timeline's and Settings' quiet hover, in
/// both looks and both modes.
#[gpui::test]
fn the_fills_are_concierges(cx: &mut TestAppContext) {
    for look in [Look::Concierge, Look::Ensemblr] {
        cx.update(|cx| theme::init_with(look, cx));
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let ink = cx.theme().sidebar_accent;
                let at = |strength: f32| ink.opacity(strength);
                assert_eq!(Fill::Selected.color(cx), ink, "{look:?} {mode:?}");
                assert_eq!(Fill::SelectedHover.color(cx), ink);
                assert_eq!(Fill::Pressed.color(cx), ink);
                assert_eq!(Fill::Hover.color(cx), at(HOVER_ALPHA));
                assert_eq!(Fill::QuietPressed.color(cx), at(HOVER_ALPHA));
                assert_eq!(Fill::Quiet.color(cx), at(QUIET_ALPHA));
                assert_eq!(focus_ring(cx), cx.theme().ring);
                assert_eq!(
                    danger_hover(cx),
                    (cx.theme().danger, cx.theme().danger_foreground)
                );
            });
        }
    }
}

/// Each state is a step past the one before it: quiet, hover, selected.
#[test]
fn each_state_is_stronger_than_the_last() {
    let strengths: Vec<f32> = [Fill::Quiet, Fill::Hover, Fill::Selected]
        .into_iter()
        .map(Fill::strength)
        .collect();
    assert!(strengths.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(strengths.iter().all(|strength| *strength > 0.));
    const { assert!(DISABLED_OPACITY > 0. && DISABLED_OPACITY < 1.) };
}

/// A fill laid opaque on a surface is the see-through fill over it.
#[gpui::test]
fn a_fill_laid_on_a_surface_is_opaque(cx: &mut TestAppContext) {
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    cx.update(|cx| {
        let base = cx.theme().background;
        for fill in Fill::ALL {
            let on = fill.on(base, cx);
            assert!((on.a - 1.).abs() < f32::EPSILON, "{fill:?}");
            assert_eq!(on, base.blend(fill.color(cx)));
        }
    });
}
