//! A Project header's menu, on a right click (0.2's repository menu): New
//! workspace and Create from…; Workspace archive, which narrows History to
//! the Project; Repository settings; then, in red, Delete repository….
//! Each acts on the Project clicked, not the selection, once the menu has
//! closed and given the keyboard back. No item shows a chord: ⌘N and ⇧⌘N
//! act on the selected Project, not this one.

use ensemblr_core::ProjectId;
use ensemblr_ui::menu::{Menu, Row};
use gpui::{App, Entity, Window};
use gpui_component::menu::PopupMenu;
use gpui_component::{Icon, IconName};

use crate::state::app::AppState;
use crate::strings::create_from as words;

/// What an item does to its Project.
type Act = fn(&Entity<AppState>, (ProjectId, ProjectId), &mut Window, &mut App);

/// `menu` with `project`'s items; `project.1` is the clone of it that New
/// workspace and Create from… act on.
pub(super) fn items(
    menu: PopupMenu,
    app: &Entity<AppState>,
    project: (ProjectId, ProjectId),
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let run = |act: Act| {
        let app = app.clone();
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            let app = app.clone();
            window.defer(cx, move |window, cx| act(&app, project, window, cx));
        }
    };
    Menu::new()
        .row(
            Row::new(words::NEW_WORKSPACE)
                .icon(IconName::Plus)
                .on_click(run(new_workspace)),
        )
        .row(
            Row::new(words::CREATE_FROM)
                .icon(Icon::default().path("icons/git-branch.svg"))
                .on_click(run(create_from)),
        )
        .row(
            Row::new(words::WORKSPACE_ARCHIVE)
                .icon(Icon::default().path("icons/archive.svg"))
                .on_click(run(archive)),
        )
        .row(
            Row::new(words::REPOSITORY_SETTINGS)
                .icon(IconName::Settings)
                .on_click(run(settings)),
        )
        .row(crate::ui::destructive::menu_row(
            Row::new(words::DELETE_REPOSITORY).on_click(run(delete)),
        ))
        .build(menu, window, cx)
}

fn new_workspace(
    app: &Entity<AppState>,
    (_, create_in): (ProjectId, ProjectId),
    window: &mut Window,
    cx: &mut App,
) {
    let handle = Some(window.window_handle());
    app.update(cx, |app, cx| {
        app.create_workspace(create_in, handle, cx).detach();
    });
}

fn create_from(
    app: &Entity<AppState>,
    (_, create_in): (ProjectId, ProjectId),
    window: &mut Window,
    cx: &mut App,
) {
    crate::ui::create_from::open(app, create_in, window, cx);
}

fn archive(
    app: &Entity<AppState>,
    (project, _): (ProjectId, ProjectId),
    _: &mut Window,
    cx: &mut App,
) {
    app.update(cx, |app, cx| app.show_history(Some(project), cx));
}

fn settings(
    app: &Entity<AppState>,
    (project, _): (ProjectId, ProjectId),
    _: &mut Window,
    cx: &mut App,
) {
    crate::command::settings::open_project_settings(app, project, cx);
}

fn delete(
    app: &Entity<AppState>,
    (project, _): (ProjectId, ProjectId),
    window: &mut Window,
    cx: &mut App,
) {
    super::dialogs::delete_project(app.clone(), project, window, cx);
}
