//! The one nav row both apps draw: Concierge's Task list, its Settings
//! nav, Ensemblr's Board and History rows, its Workspace rows and its
//! Settings nav. Rows sit [`GAP`] apart so a selected row and a hovered
//! neighbour never touch, are [`HEIGHT`] tall, inset [`INSET`] each side,
//! with `rounded_md` corners, and the theme's
//! [`selected_fill`](crate::theme::selected_fill) and
//! [`hover_fill`](crate::theme::hover_fill) laid on the sidebar opaque
//! ([`selected_bg`], [`hover_bg`]). A row with more in it (a second
//! line, marks, buttons) keeps its content and takes the frame, the gap and
//! the fills from here.

use gpui::prelude::FluentBuilder as _;
use gpui::{App, Div, FontWeight, Hsla, ParentElement as _, Styled as _, div, px};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::theme::Look;
use crate::type_ramp::TypeRamp as _;

/// A one-line row's height, the 28 px hit floor.
pub const HEIGHT: f32 = crate::space::rows::DENSE;

/// The room between one row and the next, for a list that spaces its rows
/// itself. [`list`] uses gpui's `gap_1`, the same step in rems: 3.75 px at
/// the apps' 15 px rem, as Concierge's Task list has always drawn it.
pub const GAP: f32 = crate::space::TIGHT;

/// The room before a row's content. After it, gpui's `pr_2`, as
/// Concierge's Task rows have it.
pub const INSET: f32 = crate::space::INLINE;

/// The selected row's label weight.
pub const SELECTED_WEIGHT: FontWeight = FontWeight::MEDIUM;

/// A row's ink: the accent's foreground when selected, else the sidebar's.
#[must_use]
pub fn ink(selected: bool, cx: &App) -> Hsla {
    if selected {
        cx.theme().sidebar_accent_foreground
    } else {
        cx.theme().sidebar_foreground
    }
}

/// What a row's opaque fill is laid on: the sidebar as the chrome paints it.
/// Offscreen, where nothing blurs and with Increased contrast that is the
/// sidebar's colour, opaque. Over a blur the chrome is see-through, and in
/// a real macOS Dark window it shows well above its own colour (about
/// rgb(48,46,46) for #1c1b1a); see-through fills on it didn't show at all
/// in either app. So the chrome is laid on white, the lightest the blur can
/// show through, and a Dark row's fill reads above the sidebar, never under.
#[must_use]
pub fn sidebar_bg(cx: &App) -> Hsla {
    gpui::white().blend(crate::window_frame::see_through(cx.theme().sidebar, cx))
}

/// How much of a fill Ensemblr's Dark chrome lays on: [`sidebar_bg`] is the
/// lightest the blur can show, so over a dark desktop the full step stood
/// well clear of the sidebar around it. Still above that lightest case.
pub const ENSEMBLR_DARK_CHROME: f32 = 0.7;

/// `fill` laid on [`sidebar_bg`] and painted as one opaque colour, which a
/// translucent sidebar can't swallow.
#[must_use]
pub fn on_sidebar(fill: Hsla, cx: &App) -> Hsla {
    on_chrome(
        sidebar_bg(cx),
        fill,
        crate::theme::look(cx),
        cx.theme().is_dark(),
    )
}

/// [`on_sidebar`] on a given chrome `base`: [`crate::state::laid`] in
/// `look`'s hue, at [`ENSEMBLR_DARK_CHROME`] in Ensemblr's Dark.
#[must_use]
pub fn on_chrome(base: Hsla, fill: Hsla, look: Look, dark: bool) -> Hsla {
    let fill = if look == Look::Ensemblr && dark {
        fill.opacity(ENSEMBLR_DARK_CHROME)
    } else {
        fill
    };
    crate::state::laid(base, fill, look)
}

/// The selected row's fill, opaque on the sidebar.
#[must_use]
pub fn selected_bg(cx: &App) -> Hsla {
    on_sidebar(crate::theme::selected_fill(cx), cx)
}

/// The fill under the pointer, opaque on the sidebar.
#[must_use]
pub fn hover_bg(cx: &App) -> Hsla {
    on_sidebar(crate::theme::hover_fill(cx), cx)
}

/// How wide the selected row's [`selected_mark`] is.
pub const MARK_WIDTH: f32 = 2.;

/// The selected row's second cue, one the pointer never gives: a short
/// bar in the app's accent against the row's left edge, so a selected row
/// beside a hovered one reads apart by more than a fill step and a
/// weight. Add it as a child of a `relative` row ([`frame`] does).
#[must_use]
pub fn selected_mark(cx: &App) -> Div {
    div()
        .absolute()
        .left_0()
        .top(px(crate::space::INLINE))
        .bottom(px(crate::space::INLINE))
        .w(px(MARK_WIDTH))
        .rounded_full()
        .bg(crate::theme::accent_mark(cx))
}

/// Rows stacked [`GAP`] apart, in rems as Concierge's Task list is.
#[must_use]
pub fn list() -> Div {
    v_flex().gap_1()
}

/// A one-line row's frame: height, inset, corners, body text in its ink
/// and the selected fill and [`selected_mark`]. The caller adds the hover ([`hover_bg`], on an
/// unselected row) and the content.
#[must_use]
pub fn frame(selected: bool, cx: &App) -> Div {
    h_flex()
        .h(px(HEIGHT))
        .gap_2()
        .pl(px(INSET))
        .pr_2()
        .rounded_md()
        .text_body()
        .relative()
        .text_color(ink(selected, cx))
        .when(selected, |row| {
            row.bg(selected_bg(cx)).child(selected_mark(cx))
        })
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

    use gpui::{Hsla, Rgba};

    use super::{GAP, HEIGHT, INSET, hover_bg, on_chrome, selected_bg, sidebar_bg};
    use crate::state::Fill;
    use crate::theme::{HOVER_ALPHA, Look, hover_fill, selected_fill};

    /// WCAG contrast between two opaque colours.
    fn contrast(one: Hsla, other: Hsla) -> f32 {
        let luminance = |color: Hsla| {
            let Rgba { r, g, b, .. } = Rgba::from(color);
            let linear = |c: f32| {
                if c <= 0.039_28 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
        };
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    /// Ensemblr's selected and hover fills are neutral grey wherever they
    /// are laid opaque: the main sidebar's Workspace rows, a Project
    /// header under the pointer and the Settings nav (on the chrome,
    /// offscreen and over the blur's lightest backing), the menu highlight
    /// and a Board card (on the panel and the popover). In Dark the
    /// chrome's step is softer than before and hover stays a step under
    /// selected; a two-line row's status line keeps 4.5:1 on either fill.
    /// Concierge's fills keep their warm hue, unchanged.
    #[gpui::test]
    fn ensemblrs_fills_are_neutral_and_concierges_stay_warm(cx: &mut TestAppContext) {
        for look in [Look::Concierge, Look::Ensemblr] {
            cx.update(|cx| crate::theme::init_with(look, cx));
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                cx.update(|cx| {
                    Theme::change(mode, None, cx);
                    let theme = cx.theme();
                    let dark = theme.is_dark();
                    let sidebar = theme.sidebar;
                    let chrome = [
                        ("offscreen", Hsla { a: 1., ..sidebar }),
                        ("blurred", gpui::white().blend(sidebar)),
                    ];
                    for (backing, base) in chrome {
                        let at = format!("{look:?} {mode:?} {backing}");
                        let selected = on_chrome(base, selected_fill(cx), look, dark);
                        let hover = on_chrome(base, hover_fill(cx), look, dark);
                        let before = (base.blend(selected_fill(cx)), base.blend(hover_fill(cx)));
                        if look == Look::Concierge {
                            assert_eq!((selected, hover), before, "{at}: unchanged");
                            assert!(selected.s > 0.01, "{at}: warm, {selected:?}");
                            continue;
                        }
                        for fill in [selected, hover] {
                            assert!(fill.s < 0.04, "{at}: neutral, {fill:?}");
                            let line = contrast(theme.muted_foreground, fill);
                            assert!(line >= 4.5, "{at}: the status line at {line:.2}");
                        }
                        let toward = |color: Hsla| if dark { color.l } else { -color.l };
                        assert!(
                            toward(selected) > toward(hover),
                            "{at}: hover under selected"
                        );
                        assert!(toward(hover) > toward(base), "{at}: hover off the sidebar");
                        if dark {
                            assert!(selected.l < before.0.l, "{at}: softer than before");
                            assert!(hover.l < before.1.l, "{at}: hover softer too");
                        }
                    }
                    if look == Look::Ensemblr {
                        for surface in [theme.background, theme.popover] {
                            for fill in [Fill::Selected, Fill::Hover] {
                                let laid = fill.on(surface, cx);
                                assert!(laid.s < 0.04, "{mode:?} {fill:?}: {laid:?}");
                            }
                        }
                        let highlight = theme.accent;
                        assert!(highlight.s < 0.04, "{mode:?} menu highlight {highlight:?}");
                    }
                });
            }
        }
    }

    #[test]
    fn rows_have_a_gap_and_sit_on_the_four_pixel_grid() {
        const { assert!(GAP > 0.) };
        for size in [GAP, HEIGHT, INSET] {
            assert_eq!(size.rem_euclid(4.), 0.);
        }
    }

    /// The fills are Concierge's Task list's: the accent when selected,
    /// 60% of it under the pointer, in both looks and both modes.
    #[gpui::test]
    fn fills_are_concierges_task_list_fills(cx: &mut TestAppContext) {
        for look in [Look::Concierge, Look::Ensemblr] {
            cx.update(|cx| crate::theme::init_with(look, cx));
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                cx.update(|cx| {
                    Theme::change(mode, None, cx);
                    let accent = cx.theme().sidebar_accent;
                    assert_eq!(selected_fill(cx), accent);
                    assert_eq!(hover_fill(cx), accent.opacity(HOVER_ALPHA));
                    assert!(hover_fill(cx).a > 0. && hover_fill(cx).a < accent.a);
                    // Laid on the sidebar opaque, so a translucent sidebar
                    // can't swallow them.
                    let sidebar = sidebar_bg(cx);
                    assert!((sidebar.a - 1.).abs() < f32::EPSILON);
                    let (hover, selected) = (hover_bg(cx), selected_bg(cx));
                    assert_eq!((hover.a, selected.a), (1., 1.));
                    assert!(hover != sidebar && selected != sidebar && hover != selected);
                });
            }
        }
    }
}
