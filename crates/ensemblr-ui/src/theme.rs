//! The look every window shares: the fonts, the light and dark palettes
//! and the Main window's rounded frame, in Concierge's [`Look`] or
//! Ensemblr's.
//!
//! Concierge has one accent, the amber of the mark, on warm greys.
//! Ensemblr keeps the greys and puts no colour on its chrome: blue means an
//! agent needs the user (ADR 0119). The chrome (title bar and sidebar) is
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

use std::borrow::Cow;
use std::rc::Rc;

use gpui::App;
use gpui_component::{Theme, ThemeConfig, ThemeRegistry, ThemeSet};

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
    /// Ensemblr's: no brand colour on the chrome, blue only for needs you,
    /// the chrome's tint floors raised.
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
    match serde_json::from_str::<ThemeSet>(look.themes()) {
        Ok(set) => install(set, look.mono(), fonts.is_ok(), cx),
        Err(error) => tracing::error!(%error, ?look, "couldn't read the themes"),
    }
}

/// Makes `set`'s themes the ones light and dark switch between, in the
/// app's fonts, and applies the current one. Without the bundled fonts,
/// the themes keep the system's, except that macOS's UI font is the
/// system's anyway.
fn install(set: ThemeSet, mono: &'static str, fonts: bool, cx: &mut App) {
    let registry = ThemeRegistry::global(cx);
    let highlight = |dark: bool| {
        if dark {
            registry.default_dark_theme().highlight.clone()
        } else {
            registry.default_light_theme().highlight.clone()
        }
    };
    let configs: Vec<ThemeConfig> = set
        .themes
        .into_iter()
        .map(|config| ThemeConfig {
            // Code keeps gpui-component's syntax colours for its mode.
            highlight: config
                .highlight
                .or_else(|| highlight(config.mode.is_dark())),
            font_family: (fonts || cfg!(target_os = "macos")).then(|| SANS.into()),
            mono_font_family: fonts.then(|| mono.into()),
            ..config
        })
        .collect();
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
    use gpui_component::{ThemeMode, ThemeSet};

    use super::Look;

    const LOOKS: [Look; 2] = [Look::Concierge, Look::Ensemblr];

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
    fn ensemblr_chrome_meets_the_tint_floor() {
        for theme in themes(Look::Ensemblr).themes {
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
    #[test]
    fn ensemblr_keeps_concierges_keys() {
        let keys = |look: Look| {
            let set: serde_json::Value = serde_json::from_str(look.themes()).unwrap();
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
