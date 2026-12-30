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
//! UI text is set in the system font, SF Pro, on macOS. On Linux it is set
//! in the desktop's own UI font when [`use_desktop_ui_font`] finds one the
//! text system has, and in the bundled Inter otherwise; Inter is also the
//! glyph fallback behind the desktop's font ([`ui_font_fallbacks`]), for
//! scripts it lacks, Greek among them. [`init_with`] alone always sets Inter,
//! so snapshots and tests render the same on every machine. Code and paths
//! are set in the bundled `JetBrains Mono` on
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
mod code_look;
mod contrast;
mod palette;
mod states;
mod ui_font;

use std::borrow::Cow;
use std::cell::LazyCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, FontFallbacks, Global, Hsla, SharedString, hsla};
use gpui_component::highlighter::HighlightThemeStyle;
use gpui_component::{ActiveTheme as _, Theme, ThemeConfig, ThemeRegistry, ThemeSet};
use serde_json::Value;

pub use code::CodeTheme;
pub use code_look::{CodeLook, Density, code_features, code_look};
pub use contrast::Contrast;
pub use palette::{Hues, Palette};

use crate::window_frame;

/// Concierge's light and dark themes, in gpui-component's theme format.
const THEMES: &str = include_str!("theme.json");

/// Ensemblr's: Concierge's with the design language's §2.6 changes.
const ENSEMBLR_THEMES: &str = include_str!("theme/ensemblr.json");

/// The family the UI is set in on Linux until [`use_desktop_ui_font`] finds
/// the desktop's own, and the glyph fallback behind that one: Inter, one of
/// [`SANS_FONTS`], which has Latin, Cyrillic and Greek.
#[cfg(not(target_os = "macos"))]
const SANS: &str = "Inter";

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

/// Inter, where it is [`SANS`], in the weights the views use. Each bundled
/// family's licence (SIL Open Font License 1.1) sits beside it under
/// `assets/fonts/`.
#[cfg(not(target_os = "macos"))]
const SANS_FONTS: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/inter/Inter-Italic.ttf"),
    include_bytes!("../assets/fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../assets/fonts/inter/Inter-Bold.ttf"),
    include_bytes!("../assets/fonts/inter/Inter-BoldItalic.ttf"),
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
    crate::dialog::bind_keys(cx);
    let fonts = cx
        .text_system()
        .add_fonts(look.fonts().map(Cow::Borrowed).collect());
    if let Err(error) = &fonts {
        tracing::warn!(%error, "couldn't load the bundled fonts; using the system's");
    }
    let applied = cx.try_global::<Applied>().copied().unwrap_or_default();
    cx.set_global(Applied {
        look,
        code: None,
        fonts: fonts.is_ok(),
        ..applied
    });
    code_look::reset();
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
    /// The code theme; `None` until [`apply`] set one.
    code: Option<CodeTheme>,
    /// [`init_with`] loaded the bundled fonts.
    fonts: bool,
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
    let fonts = cx
        .try_global::<Applied>()
        .is_some_and(|applied| applied.fonts);
    cx.set_global(Applied {
        look,
        palette,
        contrast,
        code: Some(code),
        fonts,
    });
    let configs = configs(
        set,
        font.as_ref(),
        mono.as_ref(),
        |dark| code.highlight(dark),
        cx,
    );
    swap_in(configs, cx);
    // Now, not only from the highlight cache's Theme observer, which runs
    // after this update: a frame drawn in between would miss the surface.
    set_code_surface(code_surface(cx));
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

/// The app's one accent, for fills: the primary action, the selection, a
/// lit toggle's tint and "needs you" (ADR 0129). Concierge's is the amber
/// of its mark; Ensemblr's is its blue. A mark or an edge drawn in it takes
/// [`accent_mark`].
#[must_use]
pub fn accent(cx: &App) -> Hsla {
    match look(cx) {
        Look::Concierge => hsla(28. / 360., 0.79, 0.57, 1.),
        Look::Ensemblr => palette(cx).hues(cx.theme().is_dark()).needs,
    }
}

/// The accent for marks and edges, such as a running dot, a keyboard edge
/// or a picked card's border: the ring's cut, which reads at 3:1 on every
/// surface, the popovers included (ADR 0214). The fill doesn't: Ensemblr's
/// deep dark fill and Concierge's light amber fall under 3:1 on a popover.
#[must_use]
pub fn accent_mark(cx: &App) -> Hsla {
    cx.theme().ring
}

/// Ensemblr's blue for its e, whichever app draws it: ADR 0214's azure
/// accent in light mode and, in dark mode, the palette's lighter needs-you
/// blue, which keeps a small glyph readable on the dark chrome where the
/// deep fill wouldn't be. Concierge lights its Ensemblr Bridge button's e
/// with it (ADR 0186).
#[must_use]
pub fn ensemblr_mark(cx: &App) -> Hsla {
    let palette = palette(cx);
    let hex = if cx.theme().is_dark() {
        palette.hex(true).needs
    } else {
        palette.accent(false)
    };
    gpui::rgb(hex).into()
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

/// The code theme [`apply`] last set; `None` before, and in Concierge.
#[must_use]
pub fn code_theme(cx: &App) -> Option<CodeTheme> {
    cx.try_global::<Applied>().and_then(|applied| applied.code)
}

/// The background and base ink highlighted code draws on in Ensemblr: the
/// code theme's own cut for the mode (`editor.background`,
/// `editor.foreground`). `None` in Concierge and before [`apply`], where
/// code keeps the text style's `muted`.
#[must_use]
pub fn code_surface(cx: &App) -> Option<(Hsla, Hsla)> {
    if look(cx) != Look::Ensemblr || code_theme(cx).is_none() {
        return None;
    }
    let theme = cx.theme();
    let style = &theme.highlight_theme.style;
    Some((
        style.editor_background.unwrap_or(theme.muted),
        style.editor_foreground.unwrap_or(theme.foreground),
    ))
}

/// Sets code, diffs and paths in `family` (`None`: the look's bundled mono)
/// and code with its ligatures on or off, keeping the palette, contrast
/// and code theme, then redraws every window. Only Ensemblr's Appearance
/// calls it; the caller checks that `family` is installed.
pub fn set_code_font(family: Option<SharedString>, ligatures: bool, cx: &mut App) {
    let applied = cx.try_global::<Applied>().copied().unwrap_or_default();
    let family = family.or_else(|| applied.fonts.then(|| applied.look.mono().into()));
    let theme = Theme::global(cx);
    let same_family =
        theme.light_theme.mono_font_family == family && theme.dark_theme.mono_font_family == family;
    let (mut light, mut dark) = ((*theme.light_theme).clone(), (*theme.dark_theme).clone());
    let changed = code_look::update(|look| {
        look.ligatures = ligatures;
        if !same_family {
            look.revision += 1;
        }
    }) || !same_family;
    if !changed {
        return;
    }
    if same_family {
        cx.refresh_windows();
        return;
    }
    light.mono_font_family.clone_from(&family);
    dark.mono_font_family = family;
    swap_in(vec![light, dark], cx);
}

/// Sets the UI in the desktop's own font on Linux, if the desktop names one
/// the text system has, and redraws every window; [`apply`] keeps it. Call it
/// once after [`init_with`] in an app's real start, never in snapshots or
/// tests, which stay on the bundled Inter. A no-op where the UI font is the
/// system's already (macOS) and when the bundled fonts didn't load.
///
/// The text system's fonts are listed only once the desktop names one: on a
/// Mac, where none does, the list alone takes a quarter of a cold start.
///
/// # Returns
///
/// The family now in use, or `None` when the UI stays in Inter.
pub fn use_desktop_ui_font(cx: &mut App) -> Option<SharedString> {
    if !cx
        .try_global::<Applied>()
        .is_some_and(|applied| applied.fonts)
    {
        return None;
    }
    let text_system = Arc::clone(cx.text_system());
    let names = LazyCell::new(|| text_system.all_font_names());
    let Some(family) =
        ui_font::desktop_family(|family| family == SANS || names.iter().any(|name| name == family))
            .filter(|family| family != SANS)
    else {
        tracing::debug!("the desktop names no UI font installed here, or names Inter; using Inter");
        return None;
    };
    let family = SharedString::from(family);
    let theme = Theme::global(cx);
    let (mut light, mut dark) = ((*theme.light_theme).clone(), (*theme.dark_theme).clone());
    light.font_family = Some(family.clone());
    dark.font_family = Some(family.clone());
    swap_in(vec![light, dark], cx);
    Some(family)
}

/// The fonts a window's text falls back to, glyph by glyph, behind the UI
/// font: the bundled Inter when the UI is set in the desktop's own font,
/// which may lack Cyrillic or Greek. `None` when the UI is in Inter already
/// and on macOS, whose system font covers both.
#[must_use]
pub fn ui_font_fallbacks(cx: &App) -> Option<FontFallbacks> {
    let bundled = cx
        .try_global::<Applied>()
        .is_some_and(|applied| applied.fonts);
    (!cfg!(target_os = "macos") && bundled && cx.theme().font_family.as_ref() != SANS)
        .then(|| FontFallbacks::from_fonts(vec![SANS.to_owned()]))
}

/// Sets the timeline Markdown's density and redraws every window. Only
/// Ensemblr's Appearance calls it.
pub fn set_density(density: Density, cx: &mut App) {
    let changed = code_look::update(|look| {
        if look.density != density {
            look.density = density;
            look.revision += 1;
        }
    });
    if changed {
        cx.refresh_windows();
    }
}

/// Writes the surface highlighted code draws on into the code look, for the
/// Markdown styles to read; only the highlight cache calls it, on every
/// theme edit. No window needs a refresh: the edit that led here has one.
pub(crate) fn set_code_surface(surface: Option<(Hsla, Hsla)>) {
    code_look::update(|look| look.surface = surface);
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
            // `ThemeConfig` is non-exhaustive from gpui-component 0.9, so it
            // can't be rebuilt with `..config`.
            let mut themed = config;
            themed.highlight = highlight(dark)
                .or(themed.highlight)
                .or_else(|| fallback(dark));
            themed.font_family = font.cloned();
            themed.mono_font_family = mono.cloned();
            themed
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
mod tests;
