//! How the app looks (phase 15, Builder C): [`Appearance`] applies the
//! theme, the colour-blind palette and increased contrast through
//! `ensemblr_ui::theme`, and reduced motion through GPUI, from the config
//! and, for `system`, from `ensemblr-desktop`'s accessibility readers, live.
//!
//! Offline (snapshots, view tests) it paints the palette, contrast and
//! code theme only: the light or dark mode and reduced motion stay as the
//! runner set them, so every scene renders in both modes, still.

use ensemblr_core::config::spec::SettingId;
use ensemblr_desktop::a11y::{self, Desktop};
use ensemblr_ui::theme::{self, Density, Look as Family};
use gpui::{App, Context, Entity, SharedString, Subscription, Task, Window};
use gpui_component::{Theme, ThemeMode};

use crate::command::menus::set_theme_check;
use crate::command::settings::ThemeChoice;
use crate::model::appearance::{Look, Mode, Settings, mono_family, resolve};
use crate::state::config::ConfigModel;
use crate::state::prefs::Prefs;

/// What the app looks like now.
pub(crate) struct Appearance {
    config: Entity<ConfigModel>,
    /// What the desktop asks for.
    desktop: Desktop,
    /// What was applied last.
    applied: Option<Look>,
    /// Following the desktop's settings.
    follow: Option<Task<()>>,
    /// *Load images from the web* as the daemon last had it: a change asks
    /// every picture on screen again (ADR 0132).
    web_images: Option<bool>,
    _config: Subscription,
}

impl std::fmt::Debug for Appearance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Appearance")
            .field("desktop", &self.desktop)
            .field("applied", &self.applied)
            .finish_non_exhaustive()
    }
}

impl Appearance {
    /// Follows `config` and the desktop's settings.
    pub(crate) fn new(config: Entity<ConfigModel>, cx: &mut Context<'_, Self>) -> Self {
        let observe = cx.observe(&config, |this, _, cx| this.apply(cx));
        let mut appearance = Self {
            config,
            desktop: a11y::read(),
            applied: None,
            follow: None,
            web_images: None,
            _config: observe,
        };
        appearance.follow_desktop(cx);
        appearance
    }

    /// Asks every picture on screen again when *Load images from the web*
    /// changed: the daemon answers them by the new setting.
    fn web_images_changed(&mut self, cx: &mut App) {
        let now = self.config.read(cx).snapshot().and_then(|snapshot| {
            snapshot
                .values
                .iter()
                .find(|resolved| resolved.id == SettingId::LoadImagesFromWeb)
                .and_then(|resolved| resolved.value.as_bool())
        });
        let Some(now) = now else {
            return;
        };
        if self
            .web_images
            .replace(now)
            .is_some_and(|before| before != now)
        {
            ensemblr_ui::markdown::forget_answers(cx);
        }
    }

    /// Follows the portal on Linux; macOS answers at once, and again on
    /// activation ([`follow_window`]).
    fn follow_desktop(&mut self, cx: &mut Context<'_, Self>) {
        let Some(io) = self.config.read(cx).io().cloned() else {
            return;
        };
        let mut changes = io.forward(a11y::follow);
        self.follow = Some(cx.spawn(async move |this, cx| {
            while let Some(desktop) = changes.recv().await {
                if this
                    .update(cx, |this, cx| this.desktop_said(desktop, cx))
                    .is_err()
                {
                    return;
                }
            }
        }));
    }

    /// The desktop said `desktop`.
    pub(crate) fn desktop_said(&mut self, desktop: Desktop, cx: &mut Context<'_, Self>) {
        if self.desktop != desktop {
            self.desktop = desktop;
            self.apply(cx);
        }
    }

    /// The appearance settings as the config has them, a pending edit first.
    fn look(&self, cx: &App) -> Option<Look> {
        let config = self.config.read(cx);
        let snapshot = config.snapshot()?;
        let value = |id: SettingId| {
            let pending = config.pending(id).and_then(|pending| pending.value);
            pending.or_else(|| {
                let found = snapshot.values.iter().find(|resolved| resolved.id == id);
                found.map(|resolved| resolved.value.clone())
            })
        };
        let text = |id| {
            let value = value(id);
            value
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default()
        };
        Some(resolve(
            Settings {
                theme: &text(SettingId::Theme),
                colors: &text(SettingId::AccessibleColors),
                contrast: &text(SettingId::IncreaseContrast),
                motion: &text(SettingId::ReduceMotion),
                code: &text(SettingId::CodeTheme),
                mono_font: &text(SettingId::MonoFont),
                ligatures: value(SettingId::CodeLigatures)
                    .and_then(|value| value.as_bool())
                    .unwrap_or(true),
                markdown: &text(SettingId::MarkdownStyle),
            },
            self.desktop,
        ))
    }

    /// Applies what the config and the desktop say, where it changed.
    fn apply(&mut self, cx: &mut Context<'_, Self>) {
        self.web_images_changed(cx);
        let Some(look) = self.look(cx) else {
            return;
        };
        let live = self.config.read(cx).io().is_some();
        // A test with no theme has nothing to paint.
        if !cx.has_global::<Theme>() {
            return;
        }
        let before = self.applied.replace(look.clone());
        if before.as_ref() == Some(&look) {
            return;
        }
        let painted = |look: &Look| (look.palette, look.contrast, look.code);
        if before.as_ref().map(painted) != Some(painted(&look)) {
            theme::apply(Family::Ensemblr, look.palette, look.contrast, look.code, cx);
        }
        paint_code_look(before.as_ref(), &look, cx);
        if before.as_ref().map(|before| before.mode) != Some(look.mode) {
            let theme = match look.mode {
                Mode::System => ThemeChoice::System,
                Mode::Light => ThemeChoice::Light,
                Mode::Dark => ThemeChoice::Dark,
            };
            set_theme_check(theme, cx);
        }
        if !live {
            return;
        }
        cx.set_reduce_motion(look.reduce_motion);
        match look.mode {
            Mode::Light => Theme::change(ThemeMode::Light, None, cx),
            Mode::Dark => Theme::change(ThemeMode::Dark, None, cx),
            Mode::System => Theme::sync_system_appearance(None, cx),
        }
    }

    /// The window's light or dark changed: System follows it.
    fn window_changed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self
            .applied
            .as_ref()
            .is_some_and(|look| look.mode == Mode::System)
        {
            Theme::sync_system_appearance(Some(window), cx);
        }
    }
}

/// Paints the mono font, the ligatures and the Markdown density where they
/// differ from `before` (the defaults, on the first apply), so the default
/// look paints nothing.
fn paint_code_look(before: Option<&Look>, look: &Look, cx: &mut App) {
    let (font, ligatures, density) = before.map_or(("", true, Density::Default), |before| {
        (before.mono_font.as_str(), before.ligatures, before.density)
    });
    if font != look.mono_font || ligatures != look.ligatures {
        let family = installed(mono_family(&look.mono_font), cx);
        theme::set_code_font(family, look.ligatures, cx);
    }
    if density != look.density {
        theme::set_density(look.density, cx);
    }
}

/// The system's font families; a test lists its own.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct ListedFonts(pub(crate) Vec<String>);
#[cfg(test)]
impl gpui::Global for ListedFonts {}

fn font_names(cx: &App) -> Vec<String> {
    #[cfg(test)]
    if let Some(listed) = cx.try_global::<ListedFonts>() {
        return listed.0.clone();
    }
    cx.text_system().all_font_names()
}

/// `family` when the system has it; an absent one warns and is none, so the
/// bundled mono stays. The bundled family itself is none with no lookup: it
/// is already there, and listing every font is slow at launch.
fn installed(family: Option<&str>, cx: &App) -> Option<SharedString> {
    let family = family.filter(|family| *family != ensemblr_core::terminal::DEFAULT_FONT)?;
    let found = named_in(family, &font_names(cx));
    if found.is_none() {
        tracing::warn!(
            family,
            "the mono font is not installed; keeping the bundled one"
        );
    }
    found
}

/// `family` as a shared string when `names` lists it exactly.
fn named_in(family: &str, names: &[String]) -> Option<SharedString> {
    names
        .iter()
        .any(|name| name == family)
        .then(|| SharedString::from(family.to_owned()))
}

/// Follows `window`'s light or dark, and on macOS reads the accessibility
/// settings again whenever it comes to the front. The start calls it for
/// the Main window.
pub(crate) fn follow_window(window: &mut Window, cx: &mut App) {
    let Some(appearance) = Prefs::get(cx).map(|prefs| prefs.appearance.clone()) else {
        return;
    };
    appearance.update(cx, |_, cx| {
        cx.observe_window_appearance(window, Appearance::window_changed)
            .detach();
        if cfg!(target_os = "macos") {
            cx.observe_window_activation(window, |appearance, window, cx| {
                if window.is_window_active() {
                    appearance.desktop_said(a11y::read(), cx);
                }
            })
            .detach();
        }
    });
}

#[cfg(test)]
mod tests {
    use ensemblr_core::config::spec::SettingId;
    use ensemblr_ui::theme::{self, CodeTheme, Look};
    use gpui::{AppContext as _, TestAppContext};
    use gpui_component::{ActiveTheme as _, Theme, ThemeMode};
    use serde_json::json;

    use crate::model::onboarding::testing::snapshot;
    use crate::state::app::AppState;
    use crate::state::prefs::Prefs;

    /// Picking a code theme in Settings, as its picker does, paints code in
    /// it: the highlight every code block reads becomes that family's cut
    /// for the mode, in light and in dark.
    #[gpui::test]
    fn picking_a_code_theme_paints_code_in_its_cut(cx: &mut TestAppContext) {
        cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
        let app = cx.new(|_| AppState::offline());
        cx.update(|cx| Prefs::offline(&app, cx));
        let config = cx
            .read(|cx| Prefs::get(cx).map(|prefs| prefs.config.clone()))
            .expect("the prefs");
        config.update(cx, |config, cx| config.receive(snapshot(None), cx));
        cx.run_until_parked();

        config.update(cx, |config, cx| {
            config.set(SettingId::CodeTheme, Some(json!("github-dark")), cx);
        });
        cx.run_until_parked();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            cx.update(|cx| Theme::change(mode, None, cx));
            cx.update(|cx| {
                let dark = cx.theme().is_dark();
                assert_eq!(
                    cx.theme().highlight_theme.style.editor_background,
                    CodeTheme::Github.color(dark, "editor.background"),
                    "GitHub's cut in {mode:?}"
                );
                let (surface, _) = theme::code_surface(cx).expect("a code surface");
                assert_eq!(
                    Some(surface),
                    CodeTheme::Github.color(dark, "editor.background"),
                    "code draws on GitHub's cut in {mode:?}"
                );
            });
        }
    }

    /// A test window of prefs with the config loaded.
    fn prefs(cx: &mut TestAppContext) -> gpui::Entity<crate::state::config::ConfigModel> {
        cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
        let app = cx.new(|_| AppState::offline());
        cx.update(|cx| Prefs::offline(&app, cx));
        let config = cx
            .read(|cx| Prefs::get(cx).map(|prefs| prefs.config.clone()))
            .expect("the prefs");
        config.update(cx, |config, cx| config.receive(snapshot(None), cx));
        cx.run_until_parked();
        config
    }

    fn set(
        config: &gpui::Entity<crate::state::config::ConfigModel>,
        id: SettingId,
        value: serde_json::Value,
        cx: &mut TestAppContext,
    ) {
        config.update(cx, |config, cx| config.set(id, Some(value), cx));
        cx.run_until_parked();
    }

    #[test]
    fn only_a_listed_family_counts_as_installed() {
        let names = vec!["Fira Code".to_owned(), "Menlo".to_owned()];
        assert_eq!(
            super::named_in("Fira Code", &names).as_deref(),
            Some("Fira Code")
        );
        assert_eq!(super::named_in("fira code", &names), None);
        assert_eq!(super::named_in("Nope", &names), None);
    }

    /// The test platform lists no fonts, so every family is "not installed":
    /// it keeps the bundled mono, and a blank one is the default.
    #[gpui::test]
    fn a_missing_or_blank_mono_font_keeps_the_bundled_one(cx: &mut TestAppContext) {
        let config = prefs(cx);
        let bundled = cx.read(|cx| cx.theme().mono_font_family.clone());
        set(&config, SettingId::MonoFont, json!("No Such Font 123"), cx);
        assert_eq!(cx.read(|cx| cx.theme().mono_font_family.clone()), bundled);
        set(&config, SettingId::MonoFont, json!("  "), cx);
        assert_eq!(cx.read(|cx| cx.theme().mono_font_family.clone()), bundled);
    }

    /// An installed family set through the config reaches the theme's mono
    /// font, and the bundled name needs no listing at all.
    #[gpui::test]
    fn an_installed_mono_font_reaches_the_theme(cx: &mut TestAppContext) {
        let config = prefs(cx);
        cx.update(|cx| cx.set_global(super::ListedFonts(vec!["Fira Code".to_owned()])));
        set(&config, SettingId::MonoFont, json!("Fira Code"), cx);
        assert_eq!(
            cx.read(|cx| cx.theme().mono_font_family.to_string()),
            "Fira Code"
        );
        cx.update(|cx| {
            assert_eq!(
                super::installed(Some(ensemblr_core::terminal::DEFAULT_FONT), cx),
                None
            );
        });
    }

    #[gpui::test]
    fn ligatures_and_markdown_density_reach_the_code_look(cx: &mut TestAppContext) {
        let config = prefs(cx);
        assert!(theme::code_features().is_none(), "ligatures start on");
        set(&config, SettingId::CodeLigatures, json!(false), cx);
        assert!(theme::code_features().is_some());
        set(&config, SettingId::CodeLigatures, json!(true), cx);
        assert!(theme::code_features().is_none());
        set(&config, SettingId::MarkdownStyle, json!("compact"), cx);
        assert_eq!(theme::code_look().density, theme::Density::Compact);
    }
}
