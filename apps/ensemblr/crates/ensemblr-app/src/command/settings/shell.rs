//! The handlers of Settings, its panes, the wizard and the theme (phase 15,
//! Builder C): `OpenSettings` (it toggles), `OpenSettingsPane`,
//! `CloseSettings`, `OpenRepoSettings`, `RunSetupWizard` and `SetTheme`.
//! Step 0 attaches each, so GPUI offers exactly what `availability` calls
//! live.

use ensemblr_core::config::spec::SettingId;
use ensemblr_core::setup::SettingsPane;
use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::{App, Div, Entity, Global};
use serde_json::json;

use super::{
    CloseSettings, OpenRepoAutomations, OpenRepoSettings, OpenSettings, OpenSettingsPane,
    RunSetupWizard, SetTheme, SettingsCommand, id,
};
use crate::command::handlers::on;
use crate::command::{Ctx, ShowMainWindow};
use crate::model::View;
use crate::model::settings::Route;
use crate::state::app::AppState;
use crate::state::onboarding::Onboarding;
use crate::state::prefs::Prefs;

/// The pane Settings showed last, which ⌘, opens again.
#[derive(Debug, Clone, Copy, Default)]
struct LastRoute(Route);

impl Global for LastRoute {}

/// Returns `root` with C's Window- and Workspace-scope handlers, which act on
/// `app` where `ctx` says they are live. The three themes share one action
/// and one handler.
pub(super) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let close = app.clone();
    let root = on(
        root,
        id(SettingsCommand::CloseSettings),
        ctx,
        move |_: &CloseSettings, _, cx| leave(&close, cx),
    );
    let repo = app.clone();
    let root = on(
        root,
        id(SettingsCommand::OpenRepoSettings),
        ctx,
        move |_: &OpenRepoSettings, _, cx| {
            if let Some(workspace) = repo.read(cx).target() {
                open_repo(&repo, workspace, SettingsPane::RepoEnvironment, cx);
            }
        },
    );
    let repo = app.clone();
    let root = on(
        root,
        id(SettingsCommand::OpenRepoAutomations),
        ctx,
        move |_: &OpenRepoAutomations, _, cx| {
            if let Some(workspace) = repo.read(cx).target() {
                open_repo(&repo, workspace, SettingsPane::RepoAutomations, cx);
            }
        },
    );
    let root = on(
        root,
        id(SettingsCommand::RunSetupWizard),
        ctx,
        |_: &RunSetupWizard, _, cx| rerun_wizard(cx),
    );
    on(
        root,
        id(SettingsCommand::SetTheme(super::ThemeChoice::System)),
        ctx,
        |action: &SetTheme, _, cx| {
            let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) else {
                return;
            };
            let value = Some(json!(action.theme.value()));
            config.update(cx, |config, cx| config.set(SettingId::Theme, value, cx));
        },
    )
}

/// Registers C's App-scope handlers, each run in `cx.defer`: ⌘, shows
/// Settings where it was last, or leaves it when it shows, and brings the
/// window forward.
pub(super) fn app_actions(app: &Entity<AppState>, cx: &mut App) {
    cx.on_action(|_: &crate::command::About, cx| {
        cx.defer(|cx| {
            cx.dispatch_action(&OpenSettingsPane {
                pane: SettingsPane::About,
            });
        });
    });
    let settings = app.clone();
    cx.on_action(move |_: &OpenSettings, cx| {
        let app = settings.clone();
        cx.defer(move |cx| {
            if matches!(app.read(cx).view(), View::Settings(_)) {
                leave(&app, cx);
            } else {
                let route = cx.try_global::<LastRoute>().copied().unwrap_or_default().0;
                show(&app, route, cx);
            }
        });
    });
    let pane = app.clone();
    cx.on_action(move |action: &OpenSettingsPane, cx| {
        let (app, pane) = (pane.clone(), action.pane);
        cx.defer(move |cx| {
            let route = Route::opened_from(app.read(cx).view(), pane);
            show(&app, route, cx);
        });
    });
}

/// Shows Settings at `route`, the Main window in front.
fn show(app: &Entity<AppState>, route: Route, cx: &mut App) {
    cx.dispatch_action(&ShowMainWindow);
    app.update(cx, |app, cx| app.show(View::Settings(route), cx));
}

/// Leaves Settings for the view under it, keeping where it was.
fn leave(app: &Entity<AppState>, cx: &mut App) {
    if let View::Settings(route) = app.read(cx).view() {
        cx.set_global(LastRoute(route));
        app.update(cx, AppState::back);
    }
}

/// Shows `workspace`'s Project's Repository pane `pane`: Environment for
/// Open Repository Settings, Scripts for the dock's Configure.
pub(crate) fn open_repo(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    pane: SettingsPane,
    cx: &mut App,
) {
    let project = app
        .read(cx)
        .store()
        .workspace(workspace)
        .map(|workspace| workspace.project);
    let route = Route {
        pane,
        project,
        env: None,
    };
    show(app, route, cx);
}

/// Shows `project`'s Repository settings, from its header's menu or its
/// header's settings button.
pub(crate) fn open_project_settings(app: &Entity<AppState>, project: ProjectId, cx: &mut App) {
    let route = Route {
        pane: SettingsPane::RepoEnvironment,
        project: Some(project),
        env: None,
    };
    show(app, route, cx);
}

/// Shows the wizard again; it undoes nothing.
fn rerun_wizard(cx: &mut App) {
    let Some(onboarding) = Prefs::get(cx).map(|prefs| prefs.onboarding.clone()) else {
        return;
    };
    onboarding.update(cx, Onboarding::rerun);
}
