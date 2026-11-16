//! The pane registry (phase 15, the lead's): every Settings pane by its
//! id, built the first time it shows and kept for the visit, as
//! Concierge's panes are (`concierge-app`'s `ui/settings/view.rs`). The You
//! panes are C's, the Repository panes A's; phase 14 brings the bodies of
//! Integrations and Secrets into the same entries, never a window of their
//! own.

use ensemblr_core::ProjectId;
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, IntoElement, Render, ScrollHandle, Window,
};

use super::{
    about, appearance, diagnostics, environment, environments, experimental, general, git,
    harnesses, integrations, models, repo, shortcuts,
};
use crate::model::settings::Pane;
use crate::state::app::AppState;
use crate::state::config::ConfigModel;

/// What a pane is built from.
#[derive(Debug, Clone)]
pub(crate) struct PaneContext {
    /// The app's state.
    pub(crate) app: Entity<AppState>,
    /// The Project a Repository pane is about.
    pub(crate) project: Option<ProjectId>,
    /// The Settings page's scroll, for a pane that brings a section into
    /// view.
    pub(crate) scroll: ScrollHandle,
    /// The config of the Environment the pane edits: this computer's, or
    /// the one Settings names; `None` where nothing made one (phase 7's
    /// view tests).
    pub(crate) config: Option<Entity<ConfigModel>>,
}

/// `pane`, built.
pub(crate) fn build(
    pane: Pane,
    context: &PaneContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    match pane {
        Pane::About => about::pane(context, window, cx),
        Pane::General => general::pane(context, window, cx),
        Pane::Models => models::pane(context, window, cx),
        Pane::Harnesses => harnesses::pane(context, window, cx),
        Pane::Environment => environment::pane(context, window, cx),
        Pane::Git => git::pane(context, window, cx),
        Pane::Appearance => appearance::pane(context, window, cx),
        Pane::Integrations => integrations::pane(context, window, cx),
        Pane::Environments => environments::pane(context, window, cx),
        Pane::Diagnostics => diagnostics::pane(context, window, cx),
        Pane::Shortcuts => shortcuts::pane(context, window, cx),
        Pane::Experimental => experimental::pane(context, window, cx),
        Pane::RepoEnvironment
        | Pane::RepoSecrets
        | Pane::RepoGit
        | Pane::RepoScripts
        | Pane::RepoSettingsFile
        | Pane::RepoActions
        | Pane::RepoSecurity => repo::pane(pane, context, window, cx),
    }
}

/// A pane with nothing in it yet: step 0's stand-in for each.
#[derive(Debug)]
pub(crate) struct Blank;

impl Blank {
    /// One, as a view.
    pub(crate) fn view(cx: &mut App) -> AnyView {
        cx.new(|_| Self).into()
    }
}

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        gpui::Empty
    }
}
