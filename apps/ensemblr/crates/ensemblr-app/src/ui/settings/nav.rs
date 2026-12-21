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
use crate::model::project;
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
        Pane::About => Icon::new(IconName::Info),
        Pane::General => Icon::new(IconName::Settings2),
        Pane::Models => Icon::new(IconName::Cpu),
        Pane::Harnesses => Icon::new(IconName::Bot),
        Pane::Environment | Pane::RepoEnvironment => lucide(icons::VARIABLE),
        Pane::Git | Pane::RepoGit => lucide(icons::GIT_BRANCH),
        Pane::Appearance => Icon::new(IconName::Palette),
        Pane::Integrations => lucide(icons::PLUG),
        Pane::Environments => Icon::new(IconName::Globe),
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
    let name = format!("settings-nav-{pane:?}");
    let row = shared::item(
        ElementId::from(SharedString::from(name.clone())),
        icon(pane),
        names::pane_name(pane),
        active,
        enabled,
        cx,
    )
    .probe(name);
    if enabled {
        row.on_click(move |_, window, cx| {
            window.dispatch_action(OpenSettingsPane { pane }.boxed_clone(), cx);
        })
        .into_any_element()
    } else {
        row.tip(words::PICK_PROJECT).into_any_element()
    }
}

/// The nav picker's rows: one per repository on a connected Environment of
/// `app`, by name.
///
/// The row of the repository `shown` is a clone of keeps that copy; every
/// other row stands for the first listed Environment's.
fn rows(app: &AppState, shown: Option<ProjectId>) -> Vec<(ProjectId, String)> {
    let mut rows: Vec<_> = project::merge(app.project_stores())
        .into_iter()
        .map(|held| {
            let id = shown
                .filter(|id| held.holds(*id))
                .unwrap_or_else(|| held.rep());
            (id, held.name.to_string())
        })
        .collect();
    rows.sort_by_key(|(_, name)| name.to_lowercase());
    rows
}

/// The picker of the Project the Repository panes are about: a raised button
/// on the chrome with its avatar, name and a chevron, its menu every
/// repository with its avatar.
///
/// `route` says which pane a pick opens, `project` which row is checked, and
/// `app` and `cx` what is listed. Returns the padded button.
fn project_picker(
    route: Route,
    project: Option<ProjectId>,
    app: &Entity<AppState>,
    cx: &mut App,
) -> AnyElement {
    let projects = rows(app.read(cx), project);
    let picked = projects.iter().find(|(id, _)| Some(*id) == project);
    let shown_id = picked.map(|(id, _)| *id);
    let shown = picked.map_or_else(
        || {
            if projects.is_empty() {
                words::NO_PROJECTS.to_string()
            } else {
                words::PICK_PROJECT.to_string()
            }
        },
        |(_, name)| name.clone(),
    );
    let pane = if route.pane.is_repo() {
        route.pane
    } else {
        Pane::RepoEnvironment
    };
    let avatar = shown_id.map(|id| project_avatar(app, id, px(AVATAR), cx));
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
                .fold(Menu::new(), |rows, (id, name)| {
                    let (id, app) = (*id, app.clone());
                    let route = Route {
                        pane,
                        project: Some(id),
                    };
                    let lead = mark_lead(&app, id);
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

/// The avatar of Project `id` of `app`, as a menu item's lead.
fn mark_lead(app: &Entity<AppState>, id: ProjectId) -> Lead {
    let app = app.clone();
    Lead {
        width: AVATAR,
        draw: std::rc::Rc::new(move |_, cx| project_avatar(&app, id, px(AVATAR), cx)),
    }
}

/// The Project a Repository pane is about: the `route`'s, or a connected
/// clone of it, else the selected Workspace's, else the picker's first row.
///
/// Returns `None` when `app` lists no Project. The route isn't rewritten, so
/// a picked copy shows again once its Environment reconnects.
pub(super) fn project_of(route: Route, app: &AppState) -> Option<ProjectId> {
    route
        .project
        .and_then(|project| app.connected_copy(project))
        .or_else(|| {
            app.selected()
                .and_then(|workspace| app.store().workspace(workspace))
                .map(|workspace| workspace.project)
        })
        .or_else(|| rows(app, None).first().map(|(id, _)| *id))
}

/// Shows `route` in Settings, through `app` and `cx`.
pub(super) fn show(app: &Entity<AppState>, route: Route, cx: &mut App) {
    app.update(cx, |app, cx| app.show(View::Settings(route), cx));
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ProjectInfo, WorkspacesEvent};
    use ensemblr_core::EnvironmentId;

    use super::*;
    use crate::model::workspaces::Everything;
    use crate::model::workspaces::testing::{project as fixture, project_id};
    use crate::state::app::Feed;
    use crate::state::environments::Slot;

    /// The `n`th Environment's id.
    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    /// An Environment holding only `project`.
    fn holding(project: ProjectInfo) -> Everything {
        Everything {
            projects: vec![project],
            ..Everything::default()
        }
    }

    /// The ids the picker lists over `app`, `shown` being the pane's Project.
    fn ids(app: &AppState, shown: Option<ProjectId>) -> Vec<ProjectId> {
        rows(app, shown).into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn a_repository_on_several_environments_is_one_row_for_this_computers_copy() {
        let app = AppState::two_environments();
        assert_eq!(ids(&app, None), [project_id(102), project_id(1)]);
    }

    #[test]
    fn the_shown_copy_keeps_its_row() {
        let app = AppState::two_environments();
        assert_eq!(
            ids(&app, Some(project_id(101))),
            [project_id(102), project_id(101)]
        );
    }

    #[test]
    fn a_repository_only_elsewhere_is_listed_while_connected() {
        let mut app = AppState::two_environments();
        assert!(ids(&app, None).contains(&project_id(102)));
        app.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
        assert_eq!(ids(&app, None), [project_id(1)]);
    }

    #[test]
    fn repositories_without_an_origin_or_with_another_owner_stay_apart() {
        for (mine, theirs) in [(None, None), (Some("a/r"), Some("b/r"))] {
            let info = |n, origin: Option<&str>| {
                let mut info = fixture(n, "r");
                info.origin = origin.map(str::to_owned);
                info
            };
            let app = AppState::offline()
                .with_ready_environment(env(2), "Studio", holding(info(101, theirs)))
                .with_ready_environment(env(3), "Server", holding(info(1, mine)));
            assert_eq!(ids(&app, None).len(), 2, "{mine:?} and {theirs:?}");
        }
    }

    #[test]
    fn a_pane_follows_its_repository_when_its_computer_drops_out() {
        let mut app = AppState::two_environments();
        let route = Route {
            pane: Pane::RepoScripts,
            project: Some(project_id(101)),
        };
        assert_eq!(project_of(route, &app), Some(project_id(101)));
        app.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
        assert_eq!(project_of(route, &app), Some(project_id(1)));
    }
}
