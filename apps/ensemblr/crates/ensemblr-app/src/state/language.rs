//! The language the UI is in (ADR 0212): `app.general.language` as the
//! config has it, a pending edit first, with `system` as the system's
//! language. A change shows at once: every window draws again, the menu bar
//! and the tray are set again.
//!
//! Offline (snapshots, view tests) it changes nothing: the runner decides
//! the language there, English unless it says otherwise.

use ensemblr_core::config::spec::SettingId;
use ensemblr_lang::{Choice, Language};
use gpui::{App, Context, Entity, Subscription};

use crate::command::menus::set_language;
use crate::state::config::ConfigModel;

/// What puts the chosen language on screen.
pub(crate) struct LanguageModel {
    config: Entity<ConfigModel>,
    /// The system's language, read once at the start.
    system: Language,
    _config: Subscription,
}

impl std::fmt::Debug for LanguageModel {
    /// Writes the system's language; the config is its own entity.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LanguageModel")
            .field("system", &self.system)
            .finish_non_exhaustive()
    }
}

impl LanguageModel {
    /// Follows `config`'s language, with `system` read from the system
    /// when the config follows the daemon, English offline.
    ///
    /// The start has put the system's language on screen already, so
    /// nothing changes until the config says otherwise.
    pub(crate) fn new(config: Entity<ConfigModel>, cx: &mut Context<'_, Self>) -> Self {
        let system = if config.read(cx).io().is_some() {
            ensemblr_lang::system()
        } else {
            Language::English
        };
        let observe = cx.observe(&config, |this, _, cx| this.apply(cx));
        Self {
            config,
            system,
            _config: observe,
        }
    }

    /// The user's choice, a pending edit first; `System` until the config
    /// is known.
    fn choice(&self, cx: &App) -> Choice {
        let config = self.config.read(cx);
        let pending = config
            .pending(SettingId::Language)
            .and_then(|pending| pending.value);
        let stored = || {
            config.snapshot().and_then(|snapshot| {
                snapshot
                    .values
                    .iter()
                    .find(|resolved| resolved.id == SettingId::Language)
                    .map(|resolved| resolved.value.clone())
            })
        };
        pending
            .or_else(stored)
            .and_then(|value| value.as_str().map(Choice::from_setting))
            .unwrap_or_default()
    }

    /// Puts the chosen language on screen when it changed, then draws every
    /// window again and sets the menu bar and the tray again.
    fn apply(&mut self, cx: &mut Context<'_, Self>) {
        if self.config.read(cx).io().is_none() {
            return;
        }
        let language = self.choice(cx).resolve(self.system);
        if !ensemblr_lang::set(language) {
            return;
        }
        ensemblr_ui::language::changed(cx);
        set_language(language, cx);
        crate::app::language_changed(cx);
        cx.refresh_windows();
    }
}
