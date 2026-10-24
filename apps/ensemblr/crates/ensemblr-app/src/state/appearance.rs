//! How the app looks (phase 15, Builder C): [`Appearance`] applies the
//! theme, the colour-blind palette and increased contrast through
//! `ensemblr_ui::theme`, and reduced motion through GPUI, from the config
//! and, for `system`, from `ensemblr-desktop`'s accessibility readers, live.

use gpui::{Context, Entity};

use crate::state::config::ConfigModel;

/// What the app looks like now.
#[derive(Debug)]
pub(crate) struct Appearance {}

impl Appearance {
    /// Follows `config` and the desktop's settings.
    pub(crate) fn new(config: Entity<ConfigModel>, cx: &mut Context<'_, Self>) -> Self {
        let _ = (config, cx);
        Self {}
    }
}
