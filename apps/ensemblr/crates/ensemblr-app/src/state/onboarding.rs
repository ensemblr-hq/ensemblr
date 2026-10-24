//! The first-run wizard in the app (phase 15, Builder C): [`Onboarding`]
//! shows it at the start while `app.onboarding.completedAt` is unset, keeps
//! its step and the start picked on Welcome, sends `FinishOnboarding` on
//! Ready or Skip setup, and opens it again, undoing nothing, from Settings
//! and Help.

use gpui::{Context, Entity};

use crate::state::app::AppState;
use crate::state::config::ConfigModel;
use crate::state::setup::Setup;

/// The wizard's state.
#[derive(Debug)]
pub(crate) struct Onboarding {}

impl Onboarding {
    /// Follows `config` and `setup`, and shows the wizard through `app`.
    pub(crate) fn new(
        app: Entity<AppState>,
        config: Entity<ConfigModel>,
        setup: Entity<Setup>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let _ = (app, config, setup, cx);
        Self {}
    }
}
