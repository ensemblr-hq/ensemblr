//! The second line of a Workspace's row in the sidebar: what is happening
//! to it, else its branch, or in the pinned group its Project; then what
//! runs in its dock and its Environment.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Context, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px, relative,
};
use gpui_component::{ActiveTheme as _, h_flex};

use super::Sidebar;
use super::rows::SLOT;
use crate::model::work_state::Standing;
use crate::state::app::AppState;

/// The Project a pinned row belongs to, which no header above it says.
pub(super) struct RowProject {
    /// The avatar its header shows ([`super::rows`]).
    avatar: AnyElement,
    name: SharedString,
}

/// Workspace `id`'s Project as its header shows it, for its row in the
/// pinned group.
///
/// # Parameters
/// - `sidebar`: the sidebar, whose Projects stand for their clones.
/// - `id`: the Workspace.
/// - `cx`: the sidebar's context, which the avatar is asked through.
///
/// # Returns
/// The Project's avatar and name, or `None` while the app doesn't know it.
pub(super) fn row_project(
    sidebar: &Sidebar,
    id: WorkspaceId,
    cx: &mut Context<'_, Sidebar>,
) -> Option<RowProject> {
    let of = sidebar.app.read(cx).store().workspace(id)?.project;
    let project = sidebar.projects.iter().find(|project| project.holds(of))?;
    Some(RowProject {
        avatar: crate::ui::avatar::project_avatar(&sidebar.app, project.rep(), px(SLOT), cx),
        name: project.name.as_str().to_owned().into(),
    })
}

/// A row's second line under its name: what is happening to it while it is
/// busy or its worktree is gone, else its branch in the secondary ink,
/// whole in its tooltip; then the pickup that started it, what runs in its
/// dock (`super::running`) and its Environment. In the pinned group, where no header names its
/// Project, the Project's name takes the branch's place, with both in its
/// tooltip, and its avatar stays in the mark's column, busy or not. A
/// missing worktree can stay missing, so its line keeps the Project's name,
/// in at most half its width, before the error, whole in its tooltip.
///
/// # Parameters
/// - `app`: the app state, for what the Workspace is doing and where it is.
/// - `summary`: the row's Workspace.
/// - `project`: its Project, in the pinned group.
/// - `cx`: the app context, for the theme.
///
/// # Returns
/// The line, the width of the row.
pub(super) fn second_line(
    app: &AppState,
    summary: &ensemblr_client::WorkspaceSummary,
    project: Option<RowProject>,
    cx: &App,
) -> gpui::Div {
    let id = summary.id;
    let work = crate::ui::move_to::progress::row_line(app, id, cx)
        .or_else(|| crate::ui::status_mark::work_line(app.standing(id), cx))
        .map(IntoElement::into_any_element);
    let (avatar, project) = project.map_or((None, None), |project| {
        (
            Some(project_slot(summary, project.avatar, project.name.clone())),
            Some(project.name),
        )
    });
    let line = match (work, project) {
        (Some(work), Some(project)) if app.standing(id) == Standing::Missing => h_flex()
            .w_full()
            .gap_2()
            .child(div().flex_none().max_w(relative(0.5)).child(place_line(
                summary,
                Some(project),
                cx,
            )))
            .child(
                div()
                    .id(ElementId::from(SharedString::from(format!(
                        "row-missing-{id}"
                    ))))
                    .flex_1()
                    .min_w_0()
                    .tip(crate::strings::work_state::MISSING)
                    .child(work),
            )
            .into_any_element(),
        (Some(work), _) => work,
        (None, project) => place_line(summary, project, cx),
    };
    let mark = app.environment_mark(summary.id);
    h_flex()
        .relative()
        .w_full()
        .pl(px(SLOT + 7.5))
        .gap_2()
        .children(avatar)
        .child(div().flex_1().min_w_0().child(line))
        .children(crate::ui::pickup_mark::mark(summary, "row", false, cx))
        .children(crate::ui::worktree_marks::count_mark(
            format!("worktrees-{}", summary.id),
            summary,
            cx,
        ))
        .children(super::running::glyph(summary.id, &summary.running, cx))
        .children(mark.map(|name| {
            super::environments::chip(
                ElementId::from(SharedString::from(format!("environment-{}", summary.id))),
                &name,
                cx,
            )
        }))
}

/// A pinned row's Project avatar in the mark's column, out of the line's
/// flow, so the text beside it starts where every row's does.
///
/// # Parameters
/// - `summary`: the row's Workspace.
/// - `avatar`: the Project's avatar.
/// - `name`: the Project's name, its tooltip with the branch under it, as
///   the name's own is, so both stay in reach while a status takes the line.
///
/// # Returns
/// The slot, placed against the line.
fn project_slot(
    summary: &ensemblr_client::WorkspaceSummary,
    avatar: AnyElement,
    name: SharedString,
) -> impl IntoElement {
    let id = summary.id;
    let branch: SharedString = summary.branch.as_str().to_owned().into();
    div()
        .id(ElementId::from(SharedString::from(format!(
            "row-project-avatar-{id}"
        ))))
        .probe(format!("row-project-avatar-{id}"))
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(px(SLOT))
        .flex()
        .items_center()
        .tip(Tip::new(name).detail(branch))
        .child(avatar)
}

/// Where a row's work is: its Project's name in the pinned group, with the
/// branch under it in its tooltip, else its branch, whole in its tooltip.
///
/// # Parameters
/// - `summary`: the row's Workspace.
/// - `project`: its Project's name, in the pinned group.
/// - `cx`: the app context, for the theme.
///
/// # Returns
/// The line, cut to the room it has.
fn place_line(
    summary: &ensemblr_client::WorkspaceSummary,
    project: Option<SharedString>,
    cx: &App,
) -> AnyElement {
    let branch: SharedString = summary.branch.as_str().to_owned().into();
    let (name, text, tip) = match project {
        Some(project) => (
            format!("row-project-{}", summary.id),
            project.clone(),
            Tip::new(project).detail(branch),
        ),
        None => (
            format!("branch-{}", summary.id),
            branch.clone(),
            Tip::code(branch),
        ),
    };
    div()
        .id(ElementId::from(SharedString::from(name.clone())))
        .probe(name)
        .w_full()
        .truncate()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .tip(tip)
        .child(text)
        .into_any_element()
}
