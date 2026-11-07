//! The Settings nav in the sidebar's place (phase 15 §1.1, Builder C):
//! Back, the You group, then the Repository group with its Project picker.
//! Its shape, 28 px rows with 16 px icons scrolling at the minimum height
//! on the chrome, is the shared `ensemblr_ui::settings_parts::nav`, which
//! Concierge's Settings draw too.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::nav as shared;
pub(super) use ensemblr_ui::settings_parts::nav::icons;
use ensemblr_ui::tooltip::Tipped as _;

use ensemblr_core::ProjectId;
use ensemblr_ui::menu::Menu;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Lead, MENU_WIDTH, choice_extra, choice_with_lead};
use gpui::{
    Action as _, AnyElement, App, ElementId, Entity, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled, div, px,
};
use gpui_component::button::Button;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use crate::command::settings::{CloseSettings, OpenSettingsPane};
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::strings::settings as names;
use crate::strings::settings_rows as words;
use crate::ui::avatar::project_avatar;

/// The Project picker's height: a raised control on the chrome.
const PICKER_HEIGHT: f32 = 30.;

/// A Project's avatar in the picker and its menu.
const AVATAR: f32 = 16.;

/// A pane's icon in the nav.
pub(super) fn icon(pane: Pane) -> Icon {
    let lucide = shared::svg_icon;
    match pane {
        Pane::General => Icon::new(IconName::Settings2),
        Pane::Models => Icon::new(IconName::Cpu),
        Pane::Harnesses => Icon::new(IconName::Bot),
        Pane::Environment | Pane::RepoEnvironment => lucide(icons::VARIABLE),
        Pane::Git | Pane::RepoGit => lucide(icons::GIT_BRANCH),
        Pane::Appearance => Icon::new(IconName::Palette),
        Pane::Integrations => lucide(icons::PLUG),
        Pane::Diagnostics => lucide(icons::STETHOSCOPE),
        Pane::Shortcuts => lucide(icons::KEYBOARD),
        Pane::Experimental => lucide(icons::FLASK),
        Pane::RepoSecrets => lucide(icons::KEY),
        Pane::RepoScripts => Icon::new(IconName::SquareTerminal),
        Pane::RepoSettingsFile => lucide(icons::FILE_COG),
        Pane::RepoActions => lucide(icons::WORKFLOW),
        Pane::RepoSecurity => lucide(icons::SHIELD),
    }
}

/// The nav for `route`, about `project` when a Repository pane shows or
/// could.
pub(super) fn nav(
    route: Route,
    project: Option<ProjectId>,
    app: &Entity<AppState>,
    cx: &mut App,
) -> AnyElement {
    let back = shared::back("settings-back", words::BACK, cx)
        .on_click(|_, window, cx| window.dispatch_action(CloseSettings.boxed_clone(), cx))
        .into_any_element();
    let you = Pane::YOU.map(|pane| pane_row(pane, route.pane == pane, true, cx));
    let repo = Pane::REPO.map(|pane| pane_row(pane, route.pane == pane, project.is_some(), cx));
    let items = std::iter::once(shared::heading(words::YOU, cx))
        .chain(you)
        .chain([
            crate::ui::sync::nav_row(app, cx),
            shared::gap(),
            shared::heading(words::REPOSITORY, cx),
            project_picker(route, project, app, cx),
        ])
        .chain(repo)
        .collect();
    shared::column(back, items).into_any_element()
}

/// A pane's row: its icon and name, the selection's fill when it shows.
fn pane_row(pane: Pane, active: bool, enabled: bool, cx: &App) -> AnyElement {
    let row = shared::item(
        ElementId::from(SharedString::from(format!("settings-nav-{pane:?}"))),
        icon(pane),
        names::pane_name(pane),
        active,
        enabled,
        cx,
    );
    if enabled {
        row.on_click(move |_, window, cx| {
            window.dispatch_action(OpenSettingsPane { pane }.boxed_clone(), cx);
        })
        .into_any_element()
    } else {
        row.tip(words::PICK_PROJECT).into_any_element()
    }
}

/// The Project the Repository panes are about: a raised button on the
/// chrome with its avatar, name and a chevron, its menu every Project with
/// its avatar.
fn project_picker(
    route: Route,
    project: Option<ProjectId>,
    app: &Entity<AppState>,
    cx: &mut App,
) -> AnyElement {
    let store = app.read(cx).store();
    let mut projects: Vec<(ProjectId, String, Option<String>)> = store
        .projects()
        .map(|project| (project.id, project.name.to_string(), project.remote.clone()))
        .collect();
    projects.sort_by_key(|(_, name, _)| name.to_lowercase());
    let shown_remote = project
        .and_then(|id| store.project(id))
        .map(|project| project.remote.clone());
    let shown = project.and_then(|id| store.project(id)).map_or_else(
        || {
            if projects.is_empty() {
                words::NO_PROJECTS.to_owned()
            } else {
                words::PICK_PROJECT.to_owned()
            }
        },
        |project| project.name.to_string(),
    );
    let pane = if route.pane.is_repo() {
        route.pane
    } else {
        Pane::RepoEnvironment
    };
    let avatar = shown_remote.map(|remote| project_avatar(app, remote.as_deref(), px(AVATAR), cx));
    let app = app.clone();
    let button = ensemblr_ui::chrome::raised(Button::new("settings-project"), cx)
        .probe("settings-project")
        .w_full()
        .dense()
        .h(px(PICKER_HEIGHT))
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .children(avatar)
                .child(div().flex_1().min_w_0().truncate().text_left().child(shown))
                .child(
                    Icon::new(IconName::ChevronsUpDown)
                        .small()
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .disabled(projects.is_empty())
        .dropdown_menu(move |menu, window, cx| {
            let app = app.clone();
            projects
                .iter()
                .fold(Menu::new(), |rows, (id, name, remote)| {
                    let (id, app) = (*id, app.clone());
                    let route = Route {
                        pane,
                        project: Some(id),
                    };
                    let lead = avatar_lead(&app, remote.clone());
                    let lead_px = lead.width;
                    rows.tall_item(
                        choice_with_lead(
                            MENU_WIDTH,
                            Some(lead),
                            name.clone(),
                            "",
                            Some(id) == project,
                            false,
                        )
                        .on_click(move |_, _, cx| show(&app, route, cx)),
                        choice_extra(MENU_WIDTH, lead_px, ""),
                    )
                })
                .build(menu.min_w(px(MENU_WIDTH)), window, cx)
        });
    div().px_1().py_1().child(button).into_any_element()
}

/// A Project's avatar as a menu item's lead.
fn avatar_lead(app: &Entity<AppState>, remote: Option<String>) -> Lead {
    let app = app.clone();
    Lead {
        width: AVATAR,
        draw: std::rc::Rc::new(move |_, cx| {
            project_avatar(&app, remote.as_deref(), px(AVATAR), cx)
        }),
    }
}

/// The Project a Repository pane is about: the route's, else the selected
/// Workspace's, else the first.
pub(super) fn project_of(route: Route, app: &AppState) -> Option<ProjectId> {
    let store = app.store();
    route
        .project
        .filter(|project| store.project(*project).is_some())
        .or_else(|| {
            app.selected()
                .and_then(|workspace| store.workspace(workspace))
                .map(|workspace| workspace.project)
        })
        .or_else(|| {
            store
                .projects()
                .min_by_key(|project| project.name.to_string().to_lowercase())
                .map(|project| project.id)
        })
}

/// Shows `route` in Settings.
pub(super) fn show(app: &Entity<AppState>, route: Route, cx: &mut App) {
    app.update(cx, |app, cx| app.show(View::Settings(route), cx));
}
