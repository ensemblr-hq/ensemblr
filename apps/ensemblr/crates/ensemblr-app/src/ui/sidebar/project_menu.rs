//! A Project header's menu, on a right click (0.2's repository menu): New
//! workspace and Create from…, each with its chord; Workspace archive,
//! which narrows History to the Project; Repository settings; then, in
//! red, Delete repository…. Each acts on the Project clicked, not the
//! selection, once the menu has closed and given the keyboard back.

use ensemblr_core::ProjectId;
use gpui::{App, Entity, ParentElement as _, Styled as _, Window, div};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName};

use crate::command::{CreateWorkspaceFrom, NewWorkspace};
use crate::state::app::AppState;
use crate::strings::create_from as words;

/// What an item does to its Project.
type Act = fn(&Entity<AppState>, ProjectId, &mut Window, &mut App);

/// `menu` with `project`'s items.
pub(super) fn items(
    menu: PopupMenu,
    app: &Entity<AppState>,
    project: ProjectId,
    cx: &App,
) -> PopupMenu {
    let danger = cx.theme().danger;
    let run = |act: Act| {
        let app = app.clone();
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            let app = app.clone();
            window.defer(cx, move |window, cx| act(&app, project, window, cx));
        }
    };
    menu.item(
        PopupMenuItem::new(words::NEW_WORKSPACE)
            .icon(IconName::Plus)
            .action(Box::new(NewWorkspace))
            .on_click(run(new_workspace)),
    )
    .item(
        PopupMenuItem::new(words::CREATE_FROM)
            .icon(Icon::default().path("icons/git-branch.svg"))
            .action(Box::new(CreateWorkspaceFrom))
            .on_click(run(create_from)),
    )
    .item(
        PopupMenuItem::new(words::WORKSPACE_ARCHIVE)
            .icon(Icon::default().path("icons/archive.svg"))
            .on_click(run(archive)),
    )
    .item(
        PopupMenuItem::new(words::REPOSITORY_SETTINGS)
            .icon(IconName::Settings)
            .on_click(run(settings)),
    )
    .separator()
    .item(
        PopupMenuItem::element(move |_, _| {
            div().text_color(danger).child(words::DELETE_REPOSITORY)
        })
        .icon(Icon::default().path("icons/trash.svg").text_color(danger))
        .on_click(run(delete)),
    )
}

fn new_workspace(app: &Entity<AppState>, project: ProjectId, window: &mut Window, cx: &mut App) {
    let handle = Some(window.window_handle());
    app.update(cx, |app, cx| {
        app.create_workspace(project, handle, cx).detach();
    });
}

fn create_from(app: &Entity<AppState>, project: ProjectId, window: &mut Window, cx: &mut App) {
    crate::ui::create_from::open(app, project, window, cx);
}

fn archive(app: &Entity<AppState>, project: ProjectId, _: &mut Window, cx: &mut App) {
    app.update(cx, |app, cx| app.show_history(Some(project), cx));
}

fn settings(app: &Entity<AppState>, project: ProjectId, _: &mut Window, cx: &mut App) {
    crate::command::settings::open_project_settings(app, project, cx);
}

fn delete(app: &Entity<AppState>, project: ProjectId, window: &mut Window, cx: &mut App) {
    super::dialogs::delete_project(app.clone(), project, window, cx);
}
