//! Phase 15's app-wide state as one GPUI global (the lead's): the config,
//! the setup checks, how the app looks, the wizard, the palette and Open
//! in. The start makes it once, after `AppState`; a view reads it with
//! [`Prefs::get`], which is `None` where nothing made it (phase 7's view
//! tests), so the view falls back to what it showed before phase 15.
//! Snapshots and view tests make an offline one with [`Prefs::offline`]
//! and feed its entities fixtures, as phase 7's `AppState::offline` is fed.

use gpui::{App, AppContext as _, Entity, Global};

use crate::runtime::Io;
use crate::state::app::AppState;
use crate::state::appearance::Appearance;
use crate::state::config::ConfigModel;
use crate::state::language::LanguageModel;
use crate::state::onboarding::Onboarding;
use crate::state::open_in::OpenIn;
use crate::state::palette::Palette;
use crate::state::setup::Setup;

/// Phase 15's entities, one each.
#[derive(Debug)]
pub(crate) struct Prefs {
    /// `config.json` and the root, from the daemon, and the patches on
    /// their way (C).
    pub(crate) config: Entity<ConfigModel>,
    /// The setup checks (B).
    pub(crate) setup: Entity<Setup>,
    /// How the app looks (C).
    pub(crate) appearance: Entity<Appearance>,
    /// The language the UI is in (ADR 0212).
    #[expect(dead_code, reason = "held so it keeps following the config")]
    pub(crate) language: Entity<LanguageModel>,
    /// The first-run wizard (C).
    pub(crate) onboarding: Entity<Onboarding>,
    /// The command palette (B).
    pub(crate) palette: Entity<Palette>,
    /// Open in's targets (B).
    pub(crate) open_in: Entity<OpenIn>,
}

impl Global for Prefs {}

impl Prefs {
    /// Makes the entities, following the daemon through `app`'s client on
    /// `io`, and sets the global.
    pub(crate) fn start(app: &Entity<AppState>, io: &Io, cx: &mut App) {
        let prefs = Self::make(app, Some(io), cx);
        cx.set_global(prefs);
    }

    /// Sets a global whose entities follow nothing, for snapshots and view
    /// tests.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn offline(app: &Entity<AppState>, cx: &mut App) {
        let prefs = Self::make(app, None, cx);
        cx.set_global(prefs);
    }

    /// The global, if the start made it.
    pub(crate) fn get(cx: &App) -> Option<&Self> {
        cx.try_global::<Self>()
    }

    fn make(app: &Entity<AppState>, io: Option<&Io>, cx: &mut App) -> Self {
        let config = cx.new(|cx| ConfigModel::new(app.clone(), io.cloned(), cx));
        let setup = cx.new(|cx| Setup::new(app.clone(), io.cloned(), cx));
        let appearance = cx.new(|cx| Appearance::new(config.clone(), cx));
        let language = cx.new(|cx| LanguageModel::new(config.clone(), cx));
        let onboarding =
            cx.new(|cx| Onboarding::new(app.clone(), config.clone(), setup.clone(), cx));
        let palette = cx.new(|cx| Palette::new(app.clone(), io.cloned(), cx));
        let open_in = cx.new(|cx| OpenIn::new(app.clone(), io.cloned(), cx));
        Self {
            config,
            setup,
            appearance,
            language,
            onboarding,
            palette,
            open_in,
        }
    }
}
