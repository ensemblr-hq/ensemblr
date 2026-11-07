use gpui::TestAppContext;
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

use super::{
    DISABLED_OPACITY, Fill, QUIET_ALPHA, danger_hover, danger_tint, disabled_primary, focus_ring,
    primary_fills,
};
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

/// A fill laid opaque on a surface is the see-through fill over it:
/// Concierge's exactly, Ensemblr's as a grey of the same lightness.
#[gpui::test]
fn a_fill_laid_on_a_surface_is_opaque(cx: &mut TestAppContext) {
    for look in [Look::Concierge, Look::Ensemblr] {
        cx.update(|cx| theme::init_with(look, cx));
        cx.update(|cx| {
            let base = cx.theme().background;
            for fill in Fill::ALL {
                let on = fill.on(base, cx);
                let over = base.blend(fill.color(cx));
                assert!((on.a - 1.).abs() < f32::EPSILON, "{look:?} {fill:?}");
                match look {
                    Look::Concierge => assert_eq!(on, over),
                    Look::Ensemblr => {
                        assert!(on.s.abs() < f32::EPSILON, "{fill:?}: neutral");
                        assert!((on.l - over.l).abs() < f32::EPSILON, "{fill:?}");
                    }
                }
            }
        });
    }
}

/// A primary under the pointer or held down keeps the accent and its
/// label, a step off its rest, in both looks and modes: it never takes a
/// quiet fill and never nears the neutral off primary (the states sheet's
/// Hover and Pressed cells draw these fills).
#[gpui::test]
fn a_hovered_or_pressed_primary_never_looks_off(cx: &mut TestAppContext) {
    for look in [Look::Concierge, Look::Ensemblr] {
        cx.update(|cx| theme::init_with(look, cx));
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let fills = primary_fills(cx);
                let (off, off_ink) = disabled_primary(cx);
                let quiet = [Fill::Quiet, Fill::QuietPressed, Fill::Hover, Fill::Pressed]
                    .map(|fill| fill.color(cx));
                assert_eq!(
                    fills.ink,
                    cx.theme().primary_foreground,
                    "{look:?} {mode:?}"
                );
                assert_ne!(fills.ink, off_ink, "{look:?} {mode:?}: the label");
                for (state, fill) in [("hover", fills.hover), ("pressed", fills.pressed)] {
                    let at = format!("{look:?} {mode:?} {state}");
                    assert!((fill.a - 1.).abs() < f32::EPSILON, "{at}: opaque");
                    assert_ne!(fill, fills.rest, "{at}: a step off rest");
                    assert!(!quiet.contains(&fill), "{at}: a quiet fill");
                    // The accent's colour, where the off fill is a grey.
                    assert!(fill.s > off.s + 0.3, "{at}: {fill:?} near {off:?}");
                    assert!(
                        (fill.h - fills.rest.h).abs() < 0.05,
                        "{at}: the accent's hue"
                    );
                }
            });
        }
    }
}

/// A quiet Delete under the pointer and pressed takes the danger colour,
/// faint enough that its label in the text ink stays readable, and the
/// press a step past the hover, in both looks and modes; it never takes a
/// neutral fill, which would hide what it does.
#[gpui::test]
fn a_quiet_destructive_control_turns_danger_only_under_the_pointer(cx: &mut TestAppContext) {
    for look in [Look::Concierge, Look::Ensemblr] {
        cx.update(|cx| theme::init_with(look, cx));
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let at = format!("{look:?} {mode:?}");
                let tint = danger_tint(cx);
                let danger = cx.theme().danger;
                for fill in [tint.hover, tint.pressed] {
                    assert!((fill.h - danger.h).abs() < f32::EPSILON, "{at}: the hue");
                    assert!(fill.a > 0. && fill.a < 0.5, "{at}: faint, {fill:?}");
                    assert!(
                        !Fill::ALL.map(|neutral| neutral.color(cx)).contains(&fill),
                        "{at}: a neutral fill"
                    );
                }
                assert!(tint.pressed.a > tint.hover.a, "{at}: the press");
            });
        }
    }
}

#[gpui::test]
fn a_toggle_is_lit_in_the_accent_only_while_on(cx: &mut TestAppContext) {
    cx.update(theme::init);
    cx.update(|cx| {
        let (fill, ink) = super::toggle_colors(true, cx).expect("on, it is lit");
        assert_eq!(fill, super::lit(cx));
        assert_eq!(ink, theme::accent_text(cx));
        assert_eq!(super::toggle_colors(false, cx), None);
    });
}
