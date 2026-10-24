//! The Repository panes (phase 15 §1.10, Builder A): each key's value in
//! effect with its badge and, in a disclosure, its other layers, shadowed
//! ones marked; writes go to the Personal table, or to a live Workspace's
//! `settings.toml` the user names, never the Project's checkout. `secrets`
//! hosts phase 14's body.

mod actions;
mod environment;
mod git;
mod scripts;
mod secrets;
mod security;
mod settings_file;

use gpui::{AnyView, App, Window};

use super::pane::PaneContext;
use crate::model::settings::Pane;

/// The Repository pane `pane`.
pub(super) fn pane(
    pane: Pane,
    context: &PaneContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    match pane {
        Pane::RepoSecrets => secrets::pane(context, window, cx),
        Pane::RepoGit => git::pane(context, window, cx),
        Pane::RepoScripts => scripts::pane(context, window, cx),
        Pane::RepoSettingsFile => settings_file::pane(context, window, cx),
        Pane::RepoActions => actions::pane(context, window, cx),
        Pane::RepoSecurity => security::pane(context, window, cx),
        _ => environment::pane(context, window, cx),
    }
}
