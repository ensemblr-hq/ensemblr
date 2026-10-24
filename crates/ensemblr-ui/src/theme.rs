//! The look every window shares: the fonts, Concierge's light and dark
//! palettes and the Main window's rounded frame.
//!
//! One accent, the amber of the mark, on warm greys. The chrome (title bar
//! and sidebar) is translucent, so the compositor's blur shows through it
//! where there is one; what the user reads sits on an opaque panel. macOS
//! has no blur, so there the chrome is opaque too (ADR 0063).
//!
//! UI text is set in Geist, bundled, on Linux, and in the system font, SF
//! Pro, on macOS. Code and paths are set in the bundled [`MONO`] on both.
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

/// The family the UI is set in on Linux, one of [`FONTS`].
#[cfg(not(target_os = "macos"))]
const SANS: &str = "Geist";

/// The family the UI is set in on macOS: the system font. GPUI's macOS text
/// system resolves this name to `.AppleSystemUIFont`, SF Pro.
#[cfg(target_os = "macos")]
const SANS: &str = ".SystemUIFont";

/// The family code and paths are set in, one of [`FONTS`].
const MONO: &str = "JetBrains Mono";

/// The bundled families, in the weights the views use: [`MONO`] everywhere,
/// and Geist where it is [`SANS`]. Each family's licence (SIL Open Font
/// License 1.1) sits beside it under `assets/fonts/`.
#[cfg(not(target_os = "macos"))]
const FONTS: [&[u8]; 9] = [
    include_bytes!("../assets/fonts/geist/Geist-Regular.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-Italic.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-Medium.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-SemiBold.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-Bold.ttf"),
    include_bytes!("../assets/fonts/geist/Geist-BoldItalic.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Medium.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf"),
];
#[cfg(target_os = "macos")]
const FONTS: [&[u8]; 3] = [
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Medium.ttf"),
    include_bytes!("../assets/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf"),
];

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

/// Sets up gpui-component with Concierge's fonts, themes and window frame.
/// Call it where `gpui_component::init` would go; follow the desktop's light
/// or dark with `Theme::sync_system_appearance` as before.
pub fn init(cx: &mut App) {
    init_with(Look::Concierge, cx);
}

/// Sets up gpui-component as [`init`] does, in `look`'s palette.
///
/// Phase 7 step 0 gives Ensemblr Concierge's palette; Builder A adds
/// `theme/ensemblr.json` and the Nerd Font.
pub fn init_with(look: Look, cx: &mut App) {
    let _ = look;
    window_frame::register_capture(cx);
    gpui_component::init(cx);
    window_frame::register_frame(cx);
    let fonts = cx
        .text_system()
        .add_fonts(FONTS.iter().map(|font| Cow::Borrowed(*font)).collect());
    if let Err(error) = &fonts {
        tracing::warn!(%error, "couldn't load the bundled fonts; using the system's");
    }
    match serde_json::from_str::<ThemeSet>(THEMES) {
        Ok(set) => install(set, fonts.is_ok(), cx),
        Err(error) => tracing::error!(%error, "couldn't read Concierge's themes"),
    }
}

/// Makes `set`'s themes the ones light and dark switch between, in the
/// app's fonts, and applies the current one. Without the bundled fonts,
/// the themes keep the system's, except that macOS's UI font is the
/// system's anyway.
fn install(set: ThemeSet, fonts: bool, cx: &mut App) {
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
            mono_font_family: fonts.then(|| MONO.into()),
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

    use super::THEMES;

    #[test]
    fn there_is_one_light_and_one_dark_theme() {
        let set: ThemeSet = serde_json::from_str(THEMES).unwrap();
        let modes: Vec<ThemeMode> = set.themes.iter().map(|theme| theme.mode).collect();
        assert_eq!(modes, [ThemeMode::Light, ThemeMode::Dark]);
    }

    #[test]
    fn dialogs_leave_the_dimming_to_the_window_frame() {
        let set: ThemeSet = serde_json::from_str(THEMES).unwrap();
        for theme in set.themes {
            let overlay = theme.colors.overlay.unwrap();
            let overlay = gpui::Rgba::try_from(overlay.as_ref()).unwrap();
            assert!(overlay.a.abs() < f32::EPSILON, "{} dims", theme.name);
        }
    }
}
