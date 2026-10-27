//! The Settings nav in the sidebar's place (phase 15 §1.1, Builder C):
//! Back, the You group, then the Repository group with its Project picker;
//! 28 px rows with 16 px icons, scrolling at the minimum height. It sits on
//! the chrome as the sidebar does, with no background of its own.

pub(super) mod icons;

use ensemblr_core::ProjectId;
use ensemblr_ui::settings_parts::choices::{MENU_WIDTH, choice};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action as _, AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled,
    div, px,
};
use gpui_component::button::Button;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::command::settings::{CloseSettings, OpenSettingsPane};
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::strings::settings as names;
use crate::strings::settings_rows as words;

/// A nav row's height, the sidebar's (Concierge's `ROW_HEIGHT`).
const NAV_HEIGHT: f32 = 28.;

/// The Project picker's height: a raised control on the chrome.
const PICKER_HEIGHT: f32 = 30.;

/// A pane's icon in the nav.
pub(super) fn icon(pane: Pane) -> Icon {
    let lucide = |svg: &'static [u8]| Icon::default().data(svg);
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
    cx: &App,
) -> AnyElement {
    let you = Pane::YOU.map(|pane| pane_row(pane, route.pane == pane, true, cx));
    let repo = Pane::REPO.map(|pane| pane_row(pane, route.pane == pane, project.is_some(), cx));
    ensemblr_ui::parts::no_text_selection(v_flex())
        .id("settings-nav")
        .size_full()
        .min_w_0()
        .child(
            v_flex()
                .flex_none()
                .px_1p5()
                .pt_1()
                .pb_1()
                .child(back_row(cx)),
        )
        .child(
            v_flex()
                .id("settings-nav-panes")
                .flex_1()
                .min_h_0()
                .px_1p5()
                .pb_3()
                .overflow_y_scrollbar()
                .child(heading(words::YOU, cx))
                .children(you)
                .child(crate::ui::sync::nav_row(app, cx))
                .child(div().h(px(12.)))
                .child(heading(words::REPOSITORY, cx))
                .child(project_picker(route, project, app, cx))
                .children(repo),
        )
        .into_any_element()
}

/// A group's heading: 12/500, secondary.
fn heading(text: &'static str, cx: &App) -> AnyElement {
    div()
        .h(px(24.))
        .px_2()
        .flex()
        .items_end()
        .pb_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// ← Back: leaves Settings, as Escape does.
fn back_row(cx: &App) -> AnyElement {
    frame(ElementId::from("settings-back"), false, true, cx)
        .child(
            Icon::new(IconName::ArrowLeft)
                .size(px(16.))
                .text_color(cx.theme().muted_foreground),
        )
        .child(div().flex_1().child(words::BACK))
        .child(ensemblr_ui::parts::keycap("Esc", cx))
        .on_click(|_, window, cx| window.dispatch_action(CloseSettings.boxed_clone(), cx))
        .into_any_element()
}

/// A pane's row: its icon and name, the 7% pill when it shows.
fn pane_row(pane: Pane, active: bool, enabled: bool, cx: &App) -> AnyElement {
    let row = frame(
        ElementId::from(SharedString::from(format!("settings-nav-{pane:?}"))),
        active,
        enabled,
        cx,
    )
    .child(
        icon(pane)
            .size(px(16.))
            .text_color(cx.theme().muted_foreground),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .when(!enabled, |label| {
                label.text_color(cx.theme().muted_foreground)
            })
            .child(names::pane_name(pane)),
    );
    if enabled {
        row.on_click(move |_, window, cx| {
            window.dispatch_action(OpenSettingsPane { pane }.boxed_clone(), cx);
        })
        .into_any_element()
    } else {
        row.tooltip(|window, cx| {
            gpui_component::tooltip::Tooltip::new(words::PICK_PROJECT).build(window, cx)
        })
        .into_any_element()
    }
}

/// A nav row's frame (the sidebar's nav row, phase 7).
fn frame(id: ElementId, active: bool, enabled: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    h_flex()
        .id(id)
        .h(px(NAV_HEIGHT))
        .flex_none()
        .gap_2()
        .px_2()
        .rounded_md()
        .text_sm()
        .text_color(cx.theme().sidebar_foreground)
        .when(enabled, Styled::cursor_pointer)
        .when(active, |row| {
            row.bg(cx.theme().sidebar_accent)
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!active && enabled, |row| {
            row.hover(|style| style.bg(cx.theme().sidebar_accent.opacity(0.6)))
        })
}

/// The Project the Repository panes are about: a raised button on the
/// chrome with its name and a chevron, its menu every Project.
fn project_picker(
    route: Route,
    project: Option<ProjectId>,
    app: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let store = app.read(cx).store();
    let mut projects: Vec<(ProjectId, String)> = store
        .projects()
        .map(|project| (project.id, project.name.to_string()))
        .collect();
    projects.sort_by_key(|(_, name)| name.to_lowercase());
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
    let app = app.clone();
    let button = ensemblr_ui::chrome::raised(Button::new("settings-project"), cx)
        .w_full()
        .h(px(PICKER_HEIGHT))
        .small()
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .child(div().flex_1().min_w_0().truncate().text_left().child(shown))
                .child(
                    Icon::new(IconName::ChevronsUpDown)
                        .small()
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .disabled(projects.is_empty())
        .dropdown_menu(move |menu, _, _| {
            let app = app.clone();
            projects.iter().fold(
                menu.min_w(px(MENU_WIDTH)).scrollable(true),
                |menu, (id, name)| {
                    let (id, app) = (*id, app.clone());
                    let route = Route {
                        pane,
                        project: Some(id),
                    };
                    menu.item(
                        choice(MENU_WIDTH, name.clone(), "", Some(id) == project, false)
                            .on_click(move |_, _, cx| show(&app, route, cx)),
                    )
                },
            )
        });
    div().px_0p5().py_1().child(button).into_any_element()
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
