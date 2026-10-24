//! The handlers of the palette, the setup checks, the diagnostics bundle,
//! `config.json`, Open in and new Projects (phase 15, Builder B):
//! `ShowPalette`, `RecheckSetup`, `CopyDiagnosticsBundle`,
//! `OpenConfigFile`, `OpenInPrimary`, `OpenInMenu`, `OpenInTarget`,
//! `CopyWorkspacePath`, `OpenGithubProject` and `QuickStartProject`. Step 0
//! attaches each with an empty body, so GPUI offers exactly what
//! `availability` calls live; B writes the bodies.

use ensemblr_core::WorkspaceId;
use gpui::{App, Div, Entity, Window};

use super::{
    CopyDiagnosticsBundle, CopyWorkspacePath, OpenConfigFile, OpenGithubProject, OpenInMenu,
    OpenInPrimary, OpenInTarget, QuickStartProject, RecheckSetup, SettingsCommand, ShowPalette, id,
};
use crate::command::Ctx;
use crate::command::handlers::on;
use crate::state::app::AppState;
use crate::state::layout::Layout;

/// `root` with B's Window- and Workspace-scope handlers.
pub(super) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let _ = (app, layout);
    let root = on(
        root,
        id(SettingsCommand::ShowPalette),
        ctx,
        |_: &ShowPalette, _, _| {},
    );
    let root = on(
        root,
        id(SettingsCommand::RecheckSetup),
        ctx,
        |_: &RecheckSetup, _, _| {},
    );
    let root = on(
        root,
        id(SettingsCommand::CopyDiagnosticsBundle),
        ctx,
        |_: &CopyDiagnosticsBundle, _, _| {},
    );
    let root = on(
        root,
        id(SettingsCommand::OpenConfigFile),
        ctx,
        |_: &OpenConfigFile, _, _| {},
    );
    let root = on(
        root,
        id(SettingsCommand::OpenInPrimary),
        ctx,
        |_: &OpenInPrimary, _, _| {},
    );
    let root = on(
        root,
        id(SettingsCommand::OpenInMenu),
        ctx,
        |_: &OpenInMenu, _, _| {},
    );
    // Every target of the menu shares one action and one handler.
    let root = on(
        root,
        id(SettingsCommand::OpenInTarget(0)),
        ctx,
        |_: &OpenInTarget, _, _| {},
    );
    on(
        root,
        id(SettingsCommand::CopyWorkspacePath),
        ctx,
        |_: &CopyWorkspacePath, _, _| {},
    )
}

/// Registers B's App-scope handlers, each run in `cx.defer`.
pub(super) fn app_actions(app: &Entity<AppState>, cx: &mut App) {
    let _ = app;
    cx.on_action(|_: &OpenGithubProject, _| {});
    cx.on_action(|_: &QuickStartProject, _| {});
}

/// Runs `command` on `workspace`, from its menu: Open in, Copy Path.
pub(super) fn run(
    command: SettingsCommand,
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = (command, app, workspace, window, cx);
}
