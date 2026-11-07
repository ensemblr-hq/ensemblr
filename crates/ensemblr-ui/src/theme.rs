//! The look every window shares: the fonts, the light and dark palettes
//! and the Main window's rounded frame, in Concierge's [`Look`] or
//! Ensemblr's.
//!
//! Both looks share the warm greys and every component, and differ in their
//! one accent (ADR 0129): Concierge's is the amber of its mark, Ensemblr's
//! a blue (ADR 0136). An agent that needs the user is told apart by the
//! diamond's shape first. The chrome (title bar and sidebar) is
//! translucent, so the compositor's blur shows through it where there is
//! one; what the user reads sits on an opaque panel. Where nothing blurs,
//! the chrome is opaque too (ADR 0063).
//!
//! UI text is set in Geist, bundled, on Linux, and in the system font, SF
//! Pro, on macOS. Code and paths are set in the bundled `JetBrains Mono` on
//! both; Ensemblr's is its Nerd Font build, whose glyphs terminals need
//! (ADR 0116), behind the `nerd-font` feature only Ensemblr turns on.
//!
//! `overlay` is transparent: gpui-component's dialogs paint it over the
//! whole surface, the window's shadow included. The window frame dims the
//! window under a dialog instead.
//!
//! Ensemblr's Appearance settings go through [`apply`] (phase 15): a
//! colour-blind [`Palette`], increased [`Contrast`] and a [`CodeTheme`],
//! over the same files. Concierge never calls it, so its look stays.

#[cfg(test)]
mod charts;
mod code;
mod contrast;
mod palette;
mod states;

use std::borrow::Cow;
use std::rc::Rc;

use gpui::{App, Global, Hsla, SharedString, hsla};
use gpui_component::highlighter::HighlightThemeStyle;
use gpui_component::{ActiveTheme as _, Theme, ThemeConfig, ThemeRegistry, ThemeSet};
use serde_json::Value;

pub use code::CodeTheme;
pub use contrast::Contrast;
pub use palette::{Hues, Palette};

use crate::window_frame;

/// Concierge's light and dark themes, in gpui-component's theme format.
const THEMES: &str = include_str!("theme.json");

/// Ensemblr's: Concierge's with the design language's §2.6 changes.
const ENSEMBLR_THEMES: &str = include_str!("theme/ensemblr.json");

/// The family the UI is set in on Linux, one of [`SANS_FONTS`].
#[cfg(not(target_os = "macos"))]
const SANS: &str = "Geist";

/// The family the UI is set in on macOS: the system font. GPUI's macOS text
/// system resolves this name to `.AppleSystemUIFont`, SF Pro.
#[cfg(target_os = "macos")]
const SANS: &str = ".SystemUIFont";

/// The family Concierge sets code and paths in, from [`MONO_FONTS`].
const MONO: &str = "JetBrains Mono";

/// The family Ensemblr sets code, paths and terminals in, from
/// [`NERD_FONTS`]: `JetBrains Mono` with the Nerd Font glyphs, in the same
/// metrics.
const NERD_MONO: &str = "JetBrainsMono Nerd Font Mono";

/// Geist, where it is [`SANS`], in the weights the views use. Each bundled
/// family's licence (SIL Open Font License 1.1) sits beside it under
/// `assets/fonts/`.
#[cfg(not(target_os = "macos"))]
const SANS_FONTS: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/geist/Geist-Regular.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-Italic.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-Medium.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-SemiBold.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-Bold.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-BoldItalic.ttf"),
];
#[cfg(target_os = "macos")]
const SANS_FONTS: [&[u8]; 0] = [];

/// [`MONO`], on both platforms.
const MONO_FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Medium.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf"),
];

/// [`NERD_MONO`], in the two weights code and terminals use (the design
/// language, §2.7), with the `nerd-font` feature.
#[cfg(feature = "nerd-font")]
const NERD_FONTS: [&[u8]; 2] = [
    include_bytes!("../assets/fonts/jetbrains-mono-nerd/JetBrainsMonoNerdFontMono-Regular.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono-nerd/JetBrainsMonoNerdFontMono-Bold.ttf"),
];

/// Ensemblr's mono font is set: the feature's on.
const NERD: bool = cfg!(feature = "nerd-font");

/// Which app's look a window wears. Both share the frame, fonts and
/// rhythm; Ensemblr's palette changes what the design language's §2.6
/// lists (ADR 0119).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Look {
    /// Concierge's palette, its amber accent.
    #[default]
    Concierge,
    /// Ensemblr's: its blue accent, which follows the colour-blind palette,
    /// and the chrome's tint floors raised.
    Ensemblr,
}

impl Look {
    /// Its light and dark themes.
    const fn themes(self) -> &'static str {
        match self {
            Self::Concierge => THEMES,
            Self::Ensemblr => ENSEMBLR_THEMES,
        }
    }

    /// The family its code and paths are set in.
    const fn mono(self) -> &'static str {
        match self {
            Self::Ensemblr if NERD => NERD_MONO,
            Self::Concierge | Self::Ensemblr => MONO,
        }
    }

    /// The fonts it bundles, the UI's first.
    #[cfg_attr(
        not(feature = "nerd-font"),
        expect(
            clippy::unused_self,
            reason = "without the Nerd Font both looks bundle the same mono"
        )
    )]
    fn fonts(self) -> impl Iterator<Item = &'static [u8]> {
        #[cfg(feature = "nerd-font")]
        let mono: &[&[u8]] = match self {
            Self::Concierge => &MONO_FONTS,
            Self::Ensemblr => &NERD_FONTS,
        };
        #[cfg(not(feature = "nerd-font"))]
        let mono: &[&[u8]] = &MONO_FONTS;
        SANS_FONTS.iter().chain(mono).copied()
    }
}

/// Sets up gpui-component with Concierge's fonts, themes and window frame.
/// Call it where `gpui_component::init` would go; follow the desktop's light
/// or dark with `Theme::sync_system_appearance` as before.
pub fn init(cx: &mut App) {
    init_with(Look::Concierge, cx);
}

/// Sets up gpui-component as [`init`] does, in `look`'s palette and fonts.
pub fn init_with(look: Look, cx: &mut App) {
    window_frame::register_capture(cx);
    gpui_component::init(cx);
    window_frame::register_frame(cx);
    let fonts = cx
        .text_system()
        .add_fonts(look.fonts().map(Cow::Borrowed).collect());
    if let Err(error) = &fonts {
        tracing::warn!(%error, "couldn't load the bundled fonts; using the system's");
    }
    let applied = cx.try_global::<Applied>().copied().unwrap_or_default();
    cx.set_global(Applied { look, ..applied });
    // Painted as `apply` paints them, so the state fills are set here too.
    match themed(look, Palette::Default, Contrast::Normal) {
        Ok(set) => install(set, look.mono(), fonts.is_ok(), cx),
        Err(error) => tracing::error!(%error, ?look, "couldn't read the themes"),
    }
    crate::highlight::HighlightCache::install(cx);
    crate::scrollbars::init(cx);
}

/// Makes `set`'s themes the ones light and dark switch between, in the
/// app's fonts, and applies the current one. Without the bundled fonts,
/// the themes keep the system's, except that macOS's UI font is the
/// system's anyway.
fn install(set: ThemeSet, mono: &'static str, fonts: bool, cx: &mut App) {
    let font: Option<SharedString> = (fonts || cfg!(target_os = "macos")).then(|| SANS.into());
    let mono: Option<SharedString> = fonts.then(|| mono.into());
    // Code keeps gpui-component's syntax colours for its mode.
    let configs = configs(set, font.as_ref(), mono.as_ref(), |_| None, cx);
    swap_in(configs, cx);
}

/// What [`apply`] last set; Concierge's and a look never applied are the
/// defaults.
#[derive(Debug, Clone, Copy, Default)]
struct Applied {
    look: Look,
    palette: Palette,
    contrast: Contrast,
}

impl Global for Applied {}

/// Re-installs `look`'s light and dark themes with `palette`'s hues,
/// `contrast`'s edges and chrome, and `code`'s highlight (the dark theme
/// takes the family's dark cut, the light theme its light cut), in the
/// fonts [`init_with`] chose, keeping the current mode, then redraws every
/// window. Call it after [`init_with`], whenever one of the three changes.
pub fn apply(look: Look, palette: Palette, contrast: Contrast, code: CodeTheme, cx: &mut App) {
    let set = match themed(look, palette, contrast) {
        Ok(set) => set,
        Err(error) => {
            tracing::error!(%error, ?look, "couldn't read the themes");
            return;
        }
    };
    let light = &Theme::global(cx).light_theme;
    let (font, mono) = (light.font_family.clone(), light.mono_font_family.clone());
    cx.set_global(Applied {
        look,
        palette,
        contrast,
    });
    let configs = configs(
        set,
        font.as_ref(),
        mono.as_ref(),
        |dark| code.highlight(dark),
        cx,
    );
    swap_in(configs, cx);
}

/// The status and diff hues of the palette [`apply`] last set, in the
/// current mode (the design language, §2.3 to §2.5). "Needs you" is the
/// app's accent (ADR 0129).
#[must_use]
pub fn hues(cx: &App) -> Hues {
    let hues = palette(cx).hues(cx.theme().is_dark());
    match look(cx) {
        Look::Concierge => Hues {
            needs: accent(cx),
            ..hues
        },
        Look::Ensemblr => hues,
    }
}

/// The tray glyph's colour while an agent needs the user, in both apps:
/// attention yellow (ADR 0138), a middle cut that reads on a light or a
/// dark menu bar.
pub const ATTENTION_TRAY_RGB: [u8; 3] = [0xe6, 0xb4, 0x22];

/// The look [`init_with`] installed; Concierge's before.
#[must_use]
pub fn look(cx: &App) -> Look {
    cx.try_global::<Applied>()
        .map_or_else(Look::default, |applied| applied.look)
}

/// The app's one accent, for fills, marks and edges: the primary action,
/// the selection, the focus ring and "needs you" (ADR 0129). Concierge's is
/// the amber of its mark; Ensemblr's is its blue.
#[must_use]
pub fn accent(cx: &App) -> Hsla {
    match look(cx) {
        Look::Concierge => hsla(28. / 360., 0.79, 0.57, 1.),
        Look::Ensemblr => palette(cx).hues(cx.theme().is_dark()).needs,
    }
}

/// [`accent`] for text and icons: Concierge's darker cut in light mode,
/// where the fill's would be too faint to read; Ensemblr's text cut, which
/// in dark mode is lighter than a deep fill (ADR 0140).
#[must_use]
pub fn accent_text(cx: &App) -> Hsla {
    match (look(cx), cx.theme().is_dark()) {
        (Look::Concierge, false) => gpui::rgb(0x009a_5218).into(),
        (Look::Concierge, true) => accent(cx),
        (Look::Ensemblr, _) => cx.theme().link_active,
    }
}

/// How strong [`selected_fill`] is under the pointer: [`hover_fill`] is
/// this much of it.
pub const HOVER_ALPHA: f32 = 0.6;

/// The fill a selected item takes: the sidebar's accent, see-through.
/// Concierge's Task list set it; every nav row draws it.
#[must_use]
pub fn selected_fill(cx: &App) -> Hsla {
    cx.theme().sidebar_accent
}

/// The fill under the pointer, and under a dragged item that would drop:
/// [`HOVER_ALPHA`] of [`selected_fill`].
#[must_use]
pub fn hover_fill(cx: &App) -> Hsla {
    selected_fill(cx).opacity(HOVER_ALPHA)
}

/// The edge a control needs to be seen as one, at 3:1 on every surface
/// (WCAG 1.4.11): an unpicked radio's ring. Increased contrast already
/// draws every edge this way.
#[must_use]
pub fn control_edge(cx: &App) -> Hsla {
    contrast::edge_color(cx.theme().is_dark())
}

/// The contrast [`apply`] last set; [`Contrast::Normal`] before.
#[must_use]
pub fn contrast(cx: &App) -> Contrast {
    cx.try_global::<Applied>()
        .map_or_else(Contrast::default, |applied| applied.contrast)
}

/// The palette [`apply`] last set; [`Palette::Default`] before.
#[must_use]
pub fn palette(cx: &App) -> Palette {
    cx.try_global::<Applied>()
        .map_or_else(Palette::default, |applied| applied.palette)
}

/// `look`'s themes with `palette` and `contrast` painted in.
fn themed(look: Look, palette: Palette, contrast: Contrast) -> serde_json::Result<ThemeSet> {
    serde_json::from_value(painted(look, palette, contrast)?)
}

/// [`themed`]'s themes as their JSON, colours still written as hex.
pub(crate) fn painted(
    look: Look,
    palette: Palette,
    contrast: Contrast,
) -> serde_json::Result<Value> {
    let mut set: Value = serde_json::from_str(look.themes())?;
    let themes = set.get_mut("themes").and_then(Value::as_array_mut);
    for theme in themes.into_iter().flatten() {
        let dark = theme.get("mode").and_then(Value::as_str) == Some("dark");
        if let Some(colors) = theme.get_mut("colors").and_then(Value::as_object_mut) {
            palette.paint(colors, dark);
            if look == Look::Ensemblr {
                palette.paint_accent(colors, dark);
            }
            contrast.raise(colors, dark);
            states::paint(colors, dark, look == Look::Ensemblr);
        }
    }
    Ok(set)
}

/// `set`'s themes in `font` and `mono`, each with `highlight`'s style for
/// its mode, else its own, else gpui-component's default for the mode.
fn configs(
    set: ThemeSet,
    font: Option<&SharedString>,
    mono: Option<&SharedString>,
    highlight: impl Fn(bool) -> Option<HighlightThemeStyle>,
    cx: &App,
) -> Vec<ThemeConfig> {
    let registry = ThemeRegistry::global(cx);
    let fallback = |dark: bool| {
        if dark {
            registry.default_dark_theme().highlight.clone()
        } else {
            registry.default_light_theme().highlight.clone()
        }
    };
    set.themes
        .into_iter()
        .map(|config| {
            let dark = config.mode.is_dark();
            ThemeConfig {
                highlight: highlight(dark)
                    .or(config.highlight)
                    .or_else(|| fallback(dark)),
                font_family: font.cloned(),
                mono_font_family: mono.cloned(),
                ..config
            }
        })
        .collect()
}

/// Makes `configs` the themes light and dark switch between and applies
/// the current mode's.
fn swap_in(configs: Vec<ThemeConfig>, cx: &mut App) {
    let mode = Theme::global(cx).mode;
    Theme::update(cx, |theme| {
        for config in configs {
            if config.mode.is_dark() {
                theme.dark_theme = Rc::new(config);
            } else {
                theme.light_theme = Rc::new(config);
            }
        }
    });
    Theme::change(mode, None, cx);
}

#[cfg(test)]
mod tests {
    use gpui::{Hsla, TestAppContext};
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode, ThemeSet};
    use serde_json::{Map, Value};

    use super::{CodeTheme, Contrast, Look, Palette, apply, contrast as applied_contrast, hues};

    const LOOKS: [Look; 2] = [Look::Concierge, Look::Ensemblr];

    /// `#rrggbb` or `#rrggbbaa` as `0xrrggbb`, its alpha dropped: the colour
    /// painted opaque.
    fn hex(color: &str) -> u32 {
        let digits = color.trim_start_matches('#');
        u32::from_str_radix(digits.get(..6).unwrap(), 16).unwrap()
    }

    /// `key`'s colour in `colors`, opaque.
    pub(super) fn hex_of(colors: &Map<String, Value>, key: &str) -> u32 {
        hex(colors[key].as_str().unwrap())
    }

    /// The colours of Ensemblr's light or `dark` theme, as the file has them.
    pub(super) fn ensemblr_colors(dark: bool) -> Map<String, Value> {
        let set: Value = serde_json::from_str(Look::Ensemblr.themes()).unwrap();
        let mode = if dark { "dark" } else { "light" };
        set["themes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|theme| theme["mode"] == mode)
            .and_then(|theme| theme["colors"].as_object())
            .unwrap()
            .clone()
    }

    /// WCAG 2's contrast ratio between two opaque colours.
    pub(super) fn contrast(one: u32, other: u32) -> f64 {
        fn luminance(color: u32) -> f64 {
            let [_, red, green, blue] = color.to_be_bytes();
            let linear = |channel: u8| {
                let value = f64::from(channel) / 255.;
                if value <= 0.040_45 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
        }
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    /// The colours `cx`'s theme shows now, by gpui-component's keys.
    fn shown(cx: &mut TestAppContext) -> (Hsla, Hsla, Hsla, Hsla, bool) {
        cx.update(|cx| {
            let theme = cx.theme();
            (
                theme.border,
                theme.danger,
                theme.info,
                theme.sidebar,
                theme.is_dark(),
            )
        })
    }

    #[gpui::test]
    fn apply_keeps_the_mode_and_paints_the_palette(cx: &mut TestAppContext) {
        cx.update(|cx| {
            super::init_with(Look::Ensemblr, cx);
            Theme::change(ThemeMode::Dark, None, cx);
        });
        let before = shown(cx);
        cx.update(|cx| {
            apply(
                Look::Ensemblr,
                Palette::Tritan,
                Contrast::Increased,
                CodeTheme::Solarized,
                cx,
            );
        });
        let (border, danger, info, sidebar, dark) = shown(cx);
        assert!(dark, "the mode stays dark");
        assert_ne!(border, before.0, "the edges are raised");
        assert_eq!(danger, gpui::rgb(0x00f3_606a).into());
        assert_eq!(info, gpui::rgb(0x004e_bdf7).into());
        assert!(
            (sidebar.a - 1.).abs() < f32::EPSILON,
            "the chrome is opaque"
        );
        cx.update(|cx| {
            assert_eq!(hues(cx).needs, gpui::rgb(0x004e_bdf7).into());
            assert_eq!(applied_contrast(cx), Contrast::Increased);
            let highlight = &cx.theme().highlight_theme;
            assert_eq!(
                highlight.style.editor_background,
                Some(gpui::rgb(0x0000_2b36).into()),
                "the dark cut of Solarized"
            );
        });
    }

    /// Applying the defaults gives the colours `init_with` gave: only the
    /// code theme differs.
    #[gpui::test]
    fn the_default_appearance_is_the_theme_files(cx: &mut TestAppContext) {
        cx.update(|cx| super::init_with(Look::Ensemblr, cx));
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| Theme::change(mode, None, cx));
            let before = cx.update(|cx| cx.theme().colors);
            cx.update(|cx| {
                apply(
                    Look::Ensemblr,
                    Palette::Default,
                    Contrast::Normal,
                    CodeTheme::default(),
                    cx,
                );
            });
            assert_eq!(cx.update(|cx| cx.theme().colors), before, "{mode:?}");
        }
    }

    fn themes(look: Look) -> ThemeSet {
        serde_json::from_str(look.themes()).unwrap()
    }

    fn alpha(color: &str) -> f32 {
        gpui::Rgba::try_from(color).unwrap().a
    }

    #[test]
    fn there_is_one_light_and_one_dark_theme() {
        for look in LOOKS {
            let modes: Vec<ThemeMode> =
                themes(look).themes.iter().map(|theme| theme.mode).collect();
            assert_eq!(modes, [ThemeMode::Light, ThemeMode::Dark], "{look:?}");
        }
    }

    #[test]
    fn dialogs_leave_the_dimming_to_the_window_frame() {
        for look in LOOKS {
            for theme in themes(look).themes {
                let overlay = theme.colors.overlay.unwrap();
                assert!(alpha(&overlay).abs() < f32::EPSILON, "{} dims", theme.name);
            }
        }
    }

    /// Text on Ensemblr's blurred chrome reads over any window behind it
    /// (ADR 0119; the design language, §2.2).
    #[test]
    fn both_apps_chrome_meets_the_tint_floor() {
        for theme in LOOKS.into_iter().flat_map(|look| themes(look).themes) {
            let floor = if theme.mode.is_dark() { 0.90 } else { 0.88 };
            let chrome = alpha(&theme.colors.sidebar.unwrap());
            // Colours are bytes: 0.88 is 0xe0, as the design language writes it.
            let byte = |alpha: f32| (alpha * 255.).round();
            assert!(
                byte(chrome) >= byte(floor),
                "{}: chrome at {chrome}",
                theme.name
            );
        }
    }

    /// Ensemblr changes Concierge's palette only where the design language
    /// says, so the family stays one (§2.6).
    /// `color`, `#rrggbb` or `#rrggbbaa`, painted over the opaque `base`.
    fn over(color: &str, base: u32) -> u32 {
        let digits = color.trim_start_matches('#');
        let alpha = digits.get(6..8).map_or(1., |alpha| {
            f64::from(u8::from_str_radix(alpha, 16).unwrap()) / 255.
        });
        let top = hex(color).to_be_bytes();
        let under = base.to_be_bytes();
        let mix = |channel: usize| {
            let value = f64::from(top[channel]) * alpha + f64::from(under[channel]) * (1. - alpha);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "0 to 255"
            )]
            let byte = value.round() as u8;
            u32::from(byte)
        };
        (mix(1) << 16) | (mix(2) << 8) | mix(3)
    }

    /// Both looks' colours in each palette, contrast and mode a user can
    /// pick, as `themed` paints them.
    fn variants() -> Vec<(String, Map<String, Value>)> {
        let mut variants = Vec::new();
        for look in LOOKS {
            for palette in Palette::ALL {
                for contrast in [Contrast::Normal, Contrast::Increased] {
                    let set = super::painted(look, palette, contrast).unwrap();
                    for theme in set["themes"].as_array().unwrap() {
                        let colors = theme["colors"].as_object().unwrap().clone();
                        let name = format!("{look:?} {palette:?} {contrast:?} {}", theme["mode"]);
                        variants.push((name, colors));
                    }
                }
            }
        }
        variants
    }

    /// Every text colour either app sets on every surface it sets it on, as
    /// (text, surface, the surface's own base when it is see-through).
    const TEXT_ON_SURFACES: &[(&str, &str, &str)] = &[
        ("foreground", "background", "background"),
        ("foreground", "popover.background", "popover.background"),
        ("foreground", "secondary.background", "background"),
        ("foreground", "secondary.hover.background", "background"),
        ("foreground", "muted.background", "background"),
        ("muted.foreground", "background", "background"),
        (
            "muted.foreground",
            "popover.background",
            "popover.background",
        ),
        ("muted.foreground", "secondary.background", "background"),
        ("muted.foreground", "muted.background", "background"),
        (
            "muted.foreground",
            "sidebar.background",
            "sidebar.background",
        ),
        ("foreground", "sidebar.background", "sidebar.background"),
        (
            "muted.foreground",
            "sidebar.accent.background",
            "sidebar.background",
        ),
        (
            "sidebar.foreground",
            "sidebar.background",
            "sidebar.background",
        ),
        (
            "sidebar.foreground",
            "sidebar.accent.background",
            "sidebar.background",
        ),
        (
            "sidebar.accent.foreground",
            "sidebar.accent.background",
            "sidebar.background",
        ),
        (
            "popover.foreground",
            "popover.background",
            "popover.background",
        ),
        ("secondary.foreground", "secondary.background", "background"),
        (
            "secondary.foreground",
            "secondary.hover.background",
            "background",
        ),
        ("accent.foreground", "accent.background", "background"),
        // A menu row's reason, under the highlight.
        (
            "muted.foreground",
            "accent.background",
            "popover.background",
        ),
        ("primary.foreground", "primary.background", "background"),
        (
            "primary.foreground",
            "primary.hover.background",
            "background",
        ),
        (
            "primary.foreground",
            "primary.active.background",
            "background",
        ),
        (
            "button.danger.foreground",
            "button.danger.background",
            "background",
        ),
        (
            "button.danger.foreground",
            "button.danger.hover.background",
            "background",
        ),
        (
            "button.danger.foreground",
            "button.danger.active.background",
            "background",
        ),
        ("warning.foreground", "warning.background", "background"),
        ("link", "background", "background"),
        ("link", "popover.background", "popover.background"),
        ("danger.background", "background", "background"),
        (
            "danger.background",
            "popover.background",
            "popover.background",
        ),
        ("warning.background", "background", "background"),
        (
            "warning.background",
            "popover.background",
            "popover.background",
        ),
        ("tab.foreground", "tab_bar.background", "background"),
        (
            "tab.active.foreground",
            "tab.active.background",
            "background",
        ),
        (
            "table.head.foreground",
            "table.head.background",
            "background",
        ),
    ];

    /// What has to stand out from what it sits on at 3:1 (WCAG 1.4.11): the
    /// keyboard's ring, the primary action's fill, success marks.
    const MARKS_ON_SURFACES: &[(&str, &str, &str)] = &[
        ("ring", "background", "background"),
        ("ring", "sidebar.background", "sidebar.background"),
        ("ring", "popover.background", "popover.background"),
        ("ring", "muted.background", "background"),
        ("ring", "secondary.background", "background"),
        ("primary.background", "background", "background"),
        (
            "primary.background",
            "sidebar.background",
            "sidebar.background",
        ),
        ("success.background", "background", "background"),
    ];

    /// Where Ensemblr's accent text, its links and its ring sit beyond the
    /// pairs both looks share (ADR 0140): the wells, the hover step, the
    /// chrome, and the info pill's label.
    const ENSEMBLR_ACCENT_TEXT: &[(&str, &str, &str)] = &[
        ("link", "muted.background", "background"),
        ("link", "secondary.background", "background"),
        ("link", "secondary.hover.background", "background"),
        ("link", "sidebar.background", "sidebar.background"),
        ("link.hover", "background", "background"),
        ("link.hover", "popover.background", "popover.background"),
        ("link.active", "background", "background"),
        ("link.active", "popover.background", "popover.background"),
        ("link.active", "muted.background", "background"),
        ("link.active", "secondary.background", "background"),
        ("link.active", "sidebar.background", "sidebar.background"),
        ("info.foreground", "info.background", "background"),
    ];

    /// Ensemblr's ring on the wells, beyond the pairs both looks share.
    const ENSEMBLR_ACCENT_MARKS: &[(&str, &str, &str)] = &[
        ("ring", "muted.background", "background"),
        ("ring", "secondary.background", "background"),
        ("info.background", "background", "background"),
        (
            "info.background",
            "popover.background",
            "popover.background",
        ),
    ];

    /// Every pair in `pairs` whose contrast is under `floor`, in every
    /// variant of either look.
    fn under(pairs: &[(&str, &str, &str)], floor: f64) -> Vec<String> {
        let mut misses = Vec::new();
        for (variant, colors) in variants() {
            for &(text, surface, base) in pairs {
                let color = |key: &str| colors[key].as_str().unwrap().to_owned();
                let under = over(&color(surface), hex(&color(base)));
                let ratio = contrast(over(&color(text), under), under);
                if ratio < floor {
                    misses.push(format!("{variant}: {text} on {surface} is {ratio:.2}"));
                }
            }
        }
        misses
    }

    #[gpui::test]
    fn the_accent_follows_the_look(cx: &mut TestAppContext) {
        cx.update(|cx| {
            super::init_with(Look::Concierge, cx);
            let amber = super::accent(cx);
            assert_eq!(hues(cx).needs, amber);
            super::init_with(Look::Ensemblr, cx);
            assert_ne!(super::accent(cx), amber);
            assert_eq!(super::accent(cx), hues(cx).needs);
        });
    }

    /// The keys that carry an app's accent (ADR 0129): the only ones the two
    /// looks may set apart.
    const ACCENT_KEYS: &[&str] = &[
        "ring",
        "caret",
        "selection.background",
        "primary.background",
        "primary.hover.background",
        "primary.active.background",
        "primary.foreground",
        "link",
        "link.hover",
        "link.active",
        "info.background",
        "info.foreground",
        "table.active.background",
        "table.active.border",
        "progress.bar.background",
        "drag.border",
        "drop_target.background",
    ];

    /// What still differs beyond the accent, with why: Ensemblr's dark
    /// labels on its bright dark-mode status fills read at 4.5:1, where
    /// Concierge's light ones don't; Concierge's climb takes them up.
    const STILL_APART: &[(&str, &str)] = &[
        ("dark", "danger.foreground"),
        ("dark", "success.foreground"),
    ];

    #[test]
    fn the_two_looks_differ_only_in_their_accent() {
        let set = |look: Look| -> Value { serde_json::from_str(look.themes()).unwrap() };
        let (concierge, ensemblr) = (set(Look::Concierge), set(Look::Ensemblr));
        let mut apart = Vec::new();
        for (ours, theirs) in concierge["themes"]
            .as_array()
            .unwrap()
            .iter()
            .zip(ensemblr["themes"].as_array().unwrap())
        {
            let mode = ours["mode"].as_str().unwrap();
            for (key, value) in ours["colors"].as_object().unwrap() {
                let differs = theirs["colors"][key.as_str()] != *value;
                let allowed = ACCENT_KEYS.contains(&key.as_str())
                    || STILL_APART.contains(&(mode, key.as_str()));
                if differs && !allowed {
                    apart.push(format!("{mode}: {key}"));
                }
            }
        }
        assert!(
            apart.is_empty(),
            "apart beyond the accent:\n{}",
            apart.join("\n")
        );
    }

    #[test]
    fn every_text_colour_is_legible_on_its_surfaces() {
        let misses = under(TEXT_ON_SURFACES, 4.5);
        assert!(misses.is_empty(), "under 4.5:1:\n{}", misses.join("\n"));
    }

    /// Attention reads on every surface a mark or the Needs you count sits
    /// on, in both looks, every palette and both contrasts: 3:1 as a mark,
    /// 4.5:1 as text (ADR 0138).
    #[test]
    fn attention_reads_on_every_surface() {
        const SURFACES: [(&str, &str); 6] = [
            ("background", "background"),
            ("popover.background", "popover.background"),
            ("muted.background", "background"),
            ("secondary.background", "background"),
            ("sidebar.background", "sidebar.background"),
            ("sidebar.accent.background", "sidebar.background"),
        ];
        let mut misses = Vec::new();
        for look in LOOKS {
            for palette in Palette::ALL {
                for level in [Contrast::Normal, Contrast::Increased] {
                    let set = super::painted(look, palette, level).unwrap();
                    for theme in set["themes"].as_array().unwrap() {
                        let dark = theme["mode"] == "dark";
                        let colors = theme["colors"].as_object().unwrap();
                        let color = |key: &str| colors[key].as_str().unwrap().to_owned();
                        let hues = palette.hex(dark);
                        for (surface, base) in SURFACES {
                            let under = over(&color(surface), hex(&color(base)));
                            for (what, value, floor) in [
                                ("mark", hues.attention, 3.),
                                ("text", hues.attention_text, 4.5),
                            ] {
                                let ratio = contrast(value, under);
                                if ratio < floor {
                                    misses.push(format!(
                                        "{look:?} {palette:?} {level:?} {dark}: {what} on {surface} is {ratio:.2}"
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            misses.is_empty(),
            "attention too faint:\n{}",
            misses.join("\n")
        );
    }

    /// In dark every menu, popover and dropdown is one raised surface: a
    /// clear step above the panel and above the cards and wells it opens
    /// over (Board cards, the composer's grey), since gpui-component's
    /// menus can't take an edge of their own and its 10% ring is about
    /// 1.3:1 there.
    #[test]
    fn a_dark_overlay_sits_a_step_above_what_it_opens_over() {
        let mut misses = Vec::new();
        for (variant, colors) in variants() {
            if !variant.ends_with("\"dark\"") {
                continue;
            }
            let overlay = hex_of(&colors, "popover.background");
            for (under, floor) in [
                ("background", 1.18),
                ("group_box.background", 1.12),
                ("muted.background", 1.07),
            ] {
                let ratio = contrast(overlay, hex_of(&colors, under));
                if ratio < floor {
                    misses.push(format!("{variant}: over {under} is {ratio:.2}"));
                }
            }
        }
        assert!(misses.is_empty(), "{}", misses.join("\n"));
    }

    /// An off primary action (`state::disabled_primary`) is one neutral
    /// fill, `secondary`, with its label in the 3:1 control grey, in both
    /// looks, every palette, contrast and mode; and the fill stays a
    /// step off the panel, so the button still reads as a button.
    #[test]
    fn an_off_primarys_label_holds_three_to_one_on_its_neutral_fill() {
        let mut misses = Vec::new();
        for (variant, colors) in variants() {
            let dark = variant.ends_with("\"dark\"");
            let fill = hex_of(&colors, "secondary.background");
            let ink = hex(super::contrast::edge(dark));
            let ratio = contrast(ink, fill);
            if ratio < 3. {
                misses.push(format!("{variant}: label on the fill is {ratio:.2}"));
            }
            if contrast(fill, hex_of(&colors, "background")) <= 1.05 {
                misses.push(format!("{variant}: the fill vanishes on the panel"));
            }
        }
        assert!(misses.is_empty(), "{}", misses.join("\n"));
    }

    /// A primary under the pointer or held down (gpui-component's
    /// `button.primary.hover` and `.active`, which fall back to
    /// `primary.hover` and `primary.active`) stays a clear step from the
    /// neutral off primary, `secondary`, in both looks, every palette,
    /// contrast and mode, so a hovered Merge never reads as an off one.
    #[test]
    fn a_hovered_or_pressed_primary_stays_apart_from_the_off_one() {
        let mut misses = Vec::new();
        for (variant, colors) in variants() {
            let off = hex_of(&colors, "secondary.background");
            for state in ["hover", "active"] {
                let key = format!("button.primary.{state}.background");
                let fallback = format!("primary.{state}.background");
                let fill = if colors.contains_key(&key) {
                    hex_of(&colors, &key)
                } else {
                    hex_of(&colors, &fallback)
                };
                let ratio = contrast(fill, off);
                if ratio < 1.5 {
                    misses.push(format!(
                        "{variant}: {state} is {ratio:.2} from the off fill"
                    ));
                }
            }
        }
        assert!(misses.is_empty(), "{}", misses.join("\n"));
    }

    #[test]
    fn focus_rings_and_marks_stand_out() {
        let misses = under(MARKS_ON_SURFACES, 3.);
        assert!(misses.is_empty(), "under 3:1:\n{}", misses.join("\n"));
    }

    /// Ensemblr's accent text reads at 4.5:1 and its ring at 3:1 on every
    /// surface they sit on, in every palette, mode and contrast (ADR 0140).
    #[test]
    fn ensemblrs_accent_reads_on_every_surface_it_sits_on() {
        let ensemblr = |misses: Vec<String>| -> Vec<String> {
            misses
                .into_iter()
                .filter(|miss| miss.starts_with("Ensemblr"))
                .collect()
        };
        let mut misses = ensemblr(under(ENSEMBLR_ACCENT_TEXT, 4.5));
        misses.extend(ensemblr(under(ENSEMBLR_ACCENT_MARKS, 3.)));
        assert!(misses.is_empty(), "too faint:\n{}", misses.join("\n"));
    }

    /// A Plan or AFK toggle that is on draws its icon in `link.active` on
    /// the accent at 14%, 20% hovered and 26% pressed (`agent::modes`); the
    /// icon reads at 3:1 on each, over every surface the composer sits on.
    #[test]
    fn a_lit_toggles_icon_reads_on_its_own_tint() {
        let mut misses = Vec::new();
        for (variant, colors) in variants() {
            if !variant.starts_with("Ensemblr") {
                continue;
            }
            let color = |key: &str| colors[key].as_str().unwrap().to_owned();
            let accent = color("primary.background");
            for surface in ["background", "popover.background", "muted.background"] {
                for alpha in ["24", "33", "42"] {
                    let tint = over(&format!("{accent}{alpha}"), hex(&color(surface)));
                    let ratio = contrast(hex(&color("link.active")), tint);
                    if ratio < 3. {
                        misses.push(format!("{variant}: on {surface} at {alpha} is {ratio:.2}"));
                    }
                }
            }
        }
        assert!(misses.is_empty(), "under 3:1:\n{}", misses.join("\n"));
    }

    /// `color`, `#rrggbbaa`, with its alpha `strength` times as strong.
    fn stronger(color: &str, strength: f32) -> String {
        let digits = color.trim_start_matches('#');
        let alpha = digits.get(6..8).map_or(1., |alpha| {
            f32::from(u8::from_str_radix(alpha, 16).unwrap()) / 255.
        });
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "0 to 255"
        )]
        let byte = ((alpha * strength).min(1.) * 255.).round() as u8;
        format!("#{}{byte:02x}", &digits[..6])
    }

    /// The surfaces a state's fill sits on, as (surface, the surface's own
    /// base when it is see-through): the panel, the chrome, a popover, a
    /// sunken well, the composer and a raised control, and a card.
    const STATE_SURFACES: [(&str, &str); 6] = [
        ("background", "background"),
        ("sidebar.background", "sidebar.background"),
        ("popover.background", "popover.background"),
        ("muted.background", "background"),
        ("secondary.background", "background"),
        ("group_box.background", "background"),
    ];

    /// Dark's chrome sits as far under the panel as light's does, by
    /// lightness, so the panel's rounded edge reads in both modes.
    #[test]
    fn the_chrome_steps_under_the_panel_alike_in_both_modes() {
        fn lightness(color: u32) -> f64 {
            let linear = contrast(color, 0) * 0.05 - 0.05;
            if linear > 0.008_856 {
                116. * linear.cbrt() - 16.
            } else {
                903.3 * linear
            }
        }
        for look in LOOKS {
            let step = |dark: bool| {
                let set = super::painted(look, Palette::Default, Contrast::Normal).unwrap();
                let mode = if dark { "dark" } else { "light" };
                let theme = set["themes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|theme| theme["mode"] == mode)
                    .unwrap();
                let colors = theme["colors"].as_object().unwrap();
                lightness(hex_of(colors, "background"))
                    - lightness(hex_of(colors, "sidebar.background"))
            };
            let (light, dark) = (step(false), step(true));
            assert!(light > 2., "{look:?}: light's chrome steps {light:.1} L*");
            assert!(
                (dark - light).abs() < 1.,
                "{look:?}: dark {dark:.1} L*, light {light:.1}"
            );
        }
    }

    /// Concierge's state ink, which every state fill is a strength of: 7%
    /// of the text colour in light, 7% white in dark.
    #[test]
    fn the_state_ink_is_concierges() {
        for look in LOOKS {
            for dark in [false, true] {
                let set = super::painted(look, Palette::Default, Contrast::Normal).unwrap();
                let mode = if dark { "dark" } else { "light" };
                let theme = set["themes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|theme| theme["mode"] == mode)
                    .unwrap();
                let ink = theme["colors"]["sidebar.accent.background"].as_str();
                let concierge = if dark { "#ffffff12" } else { "#1c1b1912" };
                assert_eq!(ink, Some(concierge), "{look:?} {mode}");
            }
        }
    }

    /// Quiet, hover and selected each step off every surface they sit on
    /// and off each other, in every look, palette, contrast and mode: the
    /// chrome both laid on black, the darkest backing its blur can have,
    /// and opaque. They keep Concierge's strengths, so the steps are small
    /// on purpose (the owner's reference); they only must not vanish.
    #[test]
    fn state_fills_step_off_every_surface_and_each_other() {
        use crate::state::Fill;
        let mut misses = Vec::new();
        for (variant, colors) in variants() {
            let color = |key: &str| colors[key].as_str().unwrap().to_owned();
            let ink = color("sidebar.accent.background");
            for (surface, own) in STATE_SURFACES {
                let mut bases = vec![("opaque", over(&color(surface), hex(&color(own))))];
                if surface == "sidebar.background" {
                    bases.push(("black", over(&color(surface), 0)));
                }
                for (backing, base) in bases {
                    let fill = |state: Fill| over(&stronger(&ink, state.strength()), base);
                    let steps = [
                        ("quiet off the surface", base, fill(Fill::Quiet)),
                        ("hover past quiet", fill(Fill::Quiet), fill(Fill::Hover)),
                        (
                            "selected past hover",
                            fill(Fill::Hover),
                            fill(Fill::Selected),
                        ),
                    ];
                    for (what, from, to) in steps {
                        let ratio = contrast(from, to);
                        if ratio <= 1. {
                            misses.push(format!(
                                "{variant} on {surface} ({backing}): {what} is {ratio:.3}"
                            ));
                        }
                    }
                }
            }
        }
        assert!(
            misses.is_empty(),
            "a state vanishes:\n{}",
            misses.join("\n")
        );
    }

    /// A menu's highlighted row, the pointer's or the keyboard's, is the
    /// selected row's fill laid on the menu, so arrowing through a menu
    /// reads like selecting in the sidebar. It eases off only as far as
    /// keeps a choice's secondary line at 4.5:1 (checked with the text
    /// colours above).
    #[test]
    fn the_menu_highlight_is_the_selected_row_fill() {
        use crate::row_fill::RowFill;
        let mut misses = Vec::new();
        for (variant, colors) in variants() {
            let dark = variant.ends_with("\"dark\"");
            let color = |key: &str| colors[key].as_str().unwrap().to_owned();
            let menu = hex(&color("popover.background"));
            let selected = over(
                &stronger(
                    &color("sidebar.accent.background"),
                    RowFill::Selected.strength(dark),
                ),
                menu,
            );
            let highlight = over(&color("accent.background"), menu);
            let (want, shown) = (contrast(selected, menu), contrast(highlight, menu));
            // Eased: within one of `states`' 0.1 steps of the secondary
            // text's 4.6:1, which a full-strength fill would break.
            let eased = contrast(hex(&color("muted.foreground")), highlight) < 5.;
            // 2%: one level of grey, which rounding the fill's alpha to a
            // byte here, and the blend to hex there, can part by.
            if shown * 1.02 < want && !eased {
                misses.push(format!(
                    "{variant}: {shown:.3} against {want:.3} ({} {} {} {})",
                    color("accent.background"),
                    color("sidebar.accent.background"),
                    color("popover.background"),
                    color("muted.foreground")
                ));
            }
            if shown <= 1. {
                misses.push(format!("{variant}: no highlight"));
            }
        }
        assert!(
            misses.is_empty(),
            "the menu highlight:\n{}",
            misses.join("\n")
        );
    }

    /// [`hover_fill`](super::hover_fill) and
    /// [`selected_fill`](super::selected_fill), Concierge's Task list's,
    /// each differ from the
    /// sidebar and from each other, on black and opaque, in every look,
    /// palette and contrast. They are deliberately quieter than
    /// [`RowFill`](crate::row_fill::RowFill)'s floor: the owner picked
    /// Concierge's Task list as the reference.
    #[test]
    fn nav_row_fills_differ_from_the_sidebar_and_each_other() {
        use super::HOVER_ALPHA;
        let mut misses = Vec::new();
        for (variant, colors) in variants() {
            let color = |key: &str| colors[key].as_str().unwrap().to_owned();
            let (sidebar, accent) = (
                color("sidebar.background"),
                color("sidebar.accent.background"),
            );
            for (backing, base) in [("black", over(&sidebar, 0)), ("opaque", hex(&sidebar))] {
                let hover = over(&stronger(&accent, HOVER_ALPHA), base);
                let selected = over(&stronger(&accent, 1.), base);
                let (shown, step) = (contrast(hover, base), contrast(selected, hover));
                if shown < 1.04 || step < 1.03 {
                    misses.push(format!(
                        "{variant} on {backing}: hover {shown:.2}, selected past hover {step:.2}"
                    ));
                }
            }
        }
        assert!(misses.is_empty(), "nav row fills:\n{}", misses.join("\n"));
    }

    #[test]
    fn ensemblr_keeps_concierges_keys() {
        let keys = |look: Look| {
            let set: Value = serde_json::from_str(look.themes()).unwrap();
            set["themes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|theme| {
                    let mut keys: Vec<String> = theme["colors"]
                        .as_object()
                        .unwrap()
                        .keys()
                        .cloned()
                        .collect();
                    keys.sort();
                    keys
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(Look::Concierge), keys(Look::Ensemblr));
    }
}
