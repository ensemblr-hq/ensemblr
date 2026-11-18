//! How the app looks, as plain data (phase 15, Builder C): the theme, the
//! colour-blind palette, increased contrast and reduced motion, each
//! resolved from its setting and, for `system`, the desktop's own.

use ensemblr_desktop::a11y::Desktop;
use ensemblr_ui::theme::{CodeTheme, Contrast, Density, Palette};

/// The theme the user picked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The window's own light or dark, followed live.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// The appearance settings as `config.json` has them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Settings<'a> {
    /// `app.appearance.theme`.
    pub(crate) theme: &'a str,
    /// `app.appearance.accessibleColors`.
    pub(crate) colors: &'a str,
    /// `app.appearance.increaseContrast`.
    pub(crate) contrast: &'a str,
    /// `app.appearance.reduceMotion`.
    pub(crate) motion: &'a str,
    /// `app.appearance.codeTheme`.
    pub(crate) code: &'a str,
    /// `app.appearance.monoFont`, as typed.
    pub(crate) mono_font: &'a str,
    /// `app.appearance.codeLigatures`.
    pub(crate) ligatures: bool,
    /// `app.appearance.markdownStyle`.
    pub(crate) markdown: &'a str,
}

/// How the app looks, resolved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Look {
    /// Light, dark or the window's.
    pub(crate) mode: Mode,
    /// The status and diff hues.
    pub(crate) palette: Palette,
    /// Contrast.
    pub(crate) contrast: Contrast,
    /// No animations.
    pub(crate) reduce_motion: bool,
    /// The code theme's family.
    pub(crate) code: CodeTheme,
    /// The mono font as typed; read it through [`mono_family`].
    pub(crate) mono_font: String,
    /// Code ligatures on.
    pub(crate) ligatures: bool,
    /// How Markdown is spaced.
    pub(crate) density: Density,
}

/// The family a raw mono font setting names: trimmed, blank is none.
pub(crate) fn mono_family(raw: &str) -> Option<&str> {
    Some(raw.trim()).filter(|family| !family.is_empty())
}

/// `on`, `off`, or for `system` the desktop's answer, else off.
fn on_off(value: &str, desktop: Option<bool>) -> bool {
    match value {
        "on" => true,
        "off" => false,
        _ => desktop.unwrap_or(false),
    }
}

/// `settings` resolved against what `desktop` asks for.
pub(crate) fn resolve(settings: Settings<'_>, desktop: Desktop) -> Look {
    Look {
        mode: match settings.theme {
            "light" => Mode::Light,
            "dark" => Mode::Dark,
            _ => Mode::System,
        },
        palette: match settings.colors {
            "protanopia" | "deuteranopia" => Palette::ProtanDeutan,
            "tritanopia" => Palette::Tritan,
            _ => Palette::Default,
        },
        contrast: if on_off(settings.contrast, desktop.increase_contrast) {
            Contrast::Increased
        } else {
            Contrast::Normal
        },
        reduce_motion: on_off(settings.motion, desktop.reduce_motion),
        code: CodeTheme::from_id(settings.code).unwrap_or_default(),
        mono_font: settings.mono_font.to_owned(),
        ligatures: settings.ligatures,
        density: match settings.markdown {
            "compact" => Density::Compact,
            "prose" => Density::Prose,
            _ => Density::Default,
        },
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_desktop::a11y::Desktop;
    use ensemblr_ui::theme::{CodeTheme, Contrast, Density, Palette};

    use super::{Mode, Settings, mono_family, resolve};

    const DEFAULTS: Settings<'static> = Settings {
        theme: "system",
        colors: "default",
        contrast: "system",
        motion: "system",
        code: "catppuccin-mocha",
        mono_font: "",
        ligatures: true,
        markdown: "default",
    };

    #[test]
    fn system_follows_the_desktop_and_on_and_off_win() {
        let asks = Desktop {
            reduce_motion: Some(true),
            increase_contrast: Some(true),
        };
        let look = resolve(DEFAULTS, asks);
        assert!(look.reduce_motion);
        assert_eq!(look.contrast, Contrast::Increased);
        let off = resolve(
            Settings {
                contrast: "off",
                motion: "off",
                ..DEFAULTS
            },
            asks,
        );
        assert!(!off.reduce_motion);
        assert_eq!(off.contrast, Contrast::Normal);
        let silent = resolve(DEFAULTS, Desktop::default());
        assert!(!silent.reduce_motion);
        assert_eq!(silent.contrast, Contrast::Normal);
    }

    #[test]
    fn both_red_green_sets_share_a_palette() {
        for colors in ["protanopia", "deuteranopia"] {
            let look = resolve(Settings { colors, ..DEFAULTS }, Desktop::default());
            assert_eq!(look.palette, Palette::ProtanDeutan);
        }
        let tritan = resolve(
            Settings {
                colors: "tritanopia",
                ..DEFAULTS
            },
            Desktop::default(),
        );
        assert_eq!(tritan.palette, Palette::Tritan);
    }

    #[test]
    fn an_unknown_code_theme_falls_back_to_the_default() {
        let look = resolve(
            Settings {
                code: "dracula",
                theme: "dark",
                ..DEFAULTS
            },
            Desktop::default(),
        );
        assert_eq!(look.code, CodeTheme::Catppuccin);
        assert_eq!(look.mode, Mode::Dark);
    }

    #[test]
    fn the_mono_font_is_trimmed_and_blank_means_the_default() {
        assert_eq!(mono_family("  Fira Code "), Some("Fira Code"));
        assert_eq!(mono_family("   "), None);
        assert_eq!(mono_family(""), None);
    }

    #[test]
    fn markdown_density_and_ligatures_resolve_from_their_settings() {
        let of = |markdown| {
            resolve(
                Settings {
                    markdown,
                    ..DEFAULTS
                },
                Desktop::default(),
            )
            .density
        };
        assert_eq!(of("compact"), Density::Compact);
        assert_eq!(of("prose"), Density::Prose);
        assert_eq!(of("default"), Density::Default);
        assert_eq!(of("anything"), Density::Default);
        let off = Settings {
            ligatures: false,
            ..DEFAULTS
        };
        assert!(!resolve(off, Desktop::default()).ligatures);
    }
}
