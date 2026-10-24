//! The handlers of Settings, its panes, the wizard and the theme (phase 15,
//! Builder C): `OpenSettings` (it toggles), `OpenSettingsPane`,
//! `CloseSettings`, `OpenRepoSettings`, `RunSetupWizard` and `SetTheme`.
//! Step 0 attaches each, so GPUI offers exactly what `availability` calls
//! live; but for showing Settings, their bodies are C's to write.

use ensemblr_core::WorkspaceId;
use gpui::{App, Div, Entity, Window};

use super::{
    CloseSettings, OpenRepoSettings, OpenSettings, OpenSettingsPane, RunSetupWizard, SetTheme,
    SettingsCommand, id,
};
use crate::command::Ctx;
use crate::command::handlers::on;
use crate::model::View;
use crate::model::settings::Route;
use crate::state::app::AppState;
use crate::state::layout::Layout;

/// `root` with C's Window- and Workspace-scope handlers.
pub(super) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let _ = (app, layout);
    let root = on(
        root,
        id(SettingsCommand::CloseSettings),
        ctx,
        |_: &CloseSettings, _, _| {},
    );
    let root = on(
        root,
        id(SettingsCommand::OpenRepoSettings),
        ctx,
        |_: &OpenRepoSettings, _, _| {},
    );
    let root = on(
        root,
        id(SettingsCommand::RunSetupWizard),
        ctx,
        |_: &RunSetupWizard, _, _| {},
    );
    // Its three themes share one action and one handler.
    on(
        root,
        id(SettingsCommand::SetTheme(super::ThemeChoice::System)),
        ctx,
        |_: &SetTheme, _, _| {},
    )
}

/// Registers C's App-scope handlers, each run in `cx.defer`. Step 0's
/// show Settings in the app's state and nothing more: C toggles, brings the
/// window forward and remembers the last pane.
pub(super) fn app_actions(app: &Entity<AppState>, cx: &mut App) {
    let show = |app: Entity<AppState>, route: Route| {
        move |cx: &mut App| app.update(cx, |app, cx| app.show(View::Settings(route), cx))
    };
    let settings = app.clone();
    cx.on_action(move |_: &OpenSettings, cx| {
        cx.defer(show(settings.clone(), Route::default()));
    });
    let pane = app.clone();
    cx.on_action(move |action: &OpenSettingsPane, cx| {
        cx.defer(show(pane.clone(), Route::to(action.pane)));
    });
}

/// Runs `command` on `workspace`, from its menu.
pub(super) fn run(
    command: SettingsCommand,
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = (command, app, workspace, window, cx);
}
