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
use ensemblr_ui::theme::{self, Look as Family};
use gpui::{App, Context, Entity, Subscription, Task, Window};
use gpui_component::{Theme, ThemeMode};

use crate::command::menus::set_theme_check;
use crate::command::settings::ThemeChoice;
use crate::model::appearance::{Look, Mode, Settings, resolve};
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
            _config: observe,
        };
        appearance.follow_desktop(cx);
        appearance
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

    /// Applies what the config and the desktop say, where it changed.
    fn apply(&mut self, cx: &mut Context<'_, Self>) {
        let config = self.config.read(cx);
        let Some(snapshot) = config.snapshot() else {
            return;
        };
        let text = |id: SettingId| {
            let pending = config.pending(id).and_then(|pending| pending.value);
            pending
                .or_else(|| {
                    snapshot
                        .values
                        .iter()
                        .find(|resolved| resolved.id == id)
                        .map(|resolved| resolved.value.clone())
                })
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default()
        };
        let (theme, colors, contrast, motion, code) = (
            text(SettingId::Theme),
            text(SettingId::AccessibleColors),
            text(SettingId::IncreaseContrast),
            text(SettingId::ReduceMotion),
            text(SettingId::CodeTheme),
        );
        let live = config.io().is_some();
        let look = resolve(
            Settings {
                theme: &theme,
                colors: &colors,
                contrast: &contrast,
                motion: &motion,
                code: &code,
            },
            self.desktop,
        );
        // A test with no theme has nothing to paint.
        if !cx.has_global::<Theme>() {
            return;
        }
        let before = self.applied.replace(look);
        if before == Some(look) {
            return;
        }
        let painted = |look: &Look| (look.palette, look.contrast, look.code);
        if before.as_ref().map(painted) != Some(painted(&look)) {
            theme::apply(Family::Ensemblr, look.palette, look.contrast, look.code, cx);
        }
        if before.map(|before| before.mode) != Some(look.mode) {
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
        if self.applied.is_some_and(|look| look.mode == Mode::System) {
            Theme::sync_system_appearance(Some(window), cx);
        }
    }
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
