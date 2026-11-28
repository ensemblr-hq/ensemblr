//! The sidebar's list: the pinned group's and the Projects' headers, each
//! Project's header and the Workspace rows (two lines, 44 px: the mark,
//! the name and the change stats, then the branch), and what shows instead
//! while connecting, without a daemon, with no Project or when the filter
//! matches nothing.

use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_ui::focus::{Reach as _, keyboard_within};
use ensemblr_ui::nested::Inner;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::timeline::words::preview_line;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::Sidebar;
use super::keys::Stop;
use crate::command::{self, CommandId, OpenProject};
use crate::model::project::AppProject;
use crate::model::sidebar::{
    Group, HEADER_HEIGHT, ROW_HEIGHT, Row, group_of, keep, projects_placed, workspace_placed,
};
use crate::model::status::{self, Weight};
use crate::model::workspaces::Store;
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::layout::{Layout, SavedLayout};
use crate::strings::sidebar as words;

/// The slot a header's chevron and a row's mark sit in, so names line up.
pub(super) const SLOT: f32 = 14.;

/// The room above each Workspace row: a notch more than the nav row's
/// gap, so the two-line rows read apart.
const WORKSPACE_GAP: f32 = ensemblr_ui::nav_row::GAP + 2.;

/// What shows instead of the list, if anything: a skeleton while
/// connecting, the empty sidebar, or no match. With no daemon the centre
/// says what failed, with Retry, and the footer names it; on the Workspace
/// view the centre says there is no Project, with its button. The sidebar
/// doesn't say either again.
pub(super) fn body(
    sidebar: &Sidebar,
    app: &AppState,
    cx: &Context<'_, Sidebar>,
) -> Option<AnyElement> {
    if app.store().projects().next().is_none() {
        return match app.connection() {
            Connection::Connecting => Some(skeleton(cx)),
            Connection::Unreachable | Connection::Incompatible => None,
            Connection::Ready => (app.view() != View::Workspace).then(|| empty(cx)),
        };
    }
    (sidebar.rows.is_empty() && !sidebar.filter_text.trim().is_empty())
        .then(|| quiet(words::NO_MATCHES.get(), cx))
}

/// The final layout with flat bars at real heights: no shimmer, no shift
/// once the rows arrive (the design language, §4.1).
fn skeleton(cx: &App) -> AnyElement {
    let bar = |width: f32, height: f32| {
        div()
            .w(px(width))
            .h(px(height))
            .rounded_sm()
            // The selected row's ink, at rest: a placeholder, not a state.
            .bg(Fill::Selected.on_sidebar(cx))
    };
    let header = |width| {
        h_flex()
            .h(px(HEADER_HEIGHT))
            .gap_2()
            .px_2()
            .child(bar(SLOT, 10.))
            .child(bar(width, 10.))
    };
    let row = |width, last| {
        v_flex()
            .h(px(ROW_HEIGHT))
            .justify_center()
            .gap_1()
            .px_2()
            .child(
                h_flex()
                    .gap_2()
                    .child(bar(SLOT - 2., 10.))
                    .child(bar(width, 10.)),
            )
            .child(div().pl(px(SLOT + 8.)).child(bar(last, 8.)))
    };
    v_flex()
        .child(header(96.))
        .child(row(132., 168.))
        .child(row(104., 150.))
        .child(row(120., 172.))
        .child(header(80.))
        .child(row(116., 140.))
        .child(row(98., 160.))
        .into_any_element()
}

/// No Project yet: one sentence and the one thing to do.
fn empty(cx: &Context<'_, Sidebar>) -> AnyElement {
    v_flex()
        .gap_1()
        .pt_2()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        // On the rows' inset, so it starts where their icons do.
        .child(
            div()
                .pl(px(ensemblr_ui::nav_row::INSET))
                .child(words::NO_PROJECTS),
        )
        // A nav row, its folder in the icon column, so it lines up with
        // Board and History above.
        .child(div().text_color(cx.theme().foreground).child(super::nav::nav_row(
            "open-project",
            Icon::new(IconName::FolderOpen),
            words::OPEN_PROJECT.get(),
            (false, true),
            Box::new(OpenProject),
            cx,
        )))
        .into_any_element()
}

/// A sentence where the rows would be.
fn quiet(text: &'static str, cx: &App) -> AnyElement {
    div()
        .px_2()
        .pt_2()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// Row `ix` of the list.
pub(super) fn row(
    sidebar: &mut Sidebar,
    ix: usize,
    window: &mut Window,
    cx: &mut Context<'_, Sidebar>,
) -> AnyElement {
    let row = match sidebar.rows.get(ix).copied() {
        Some(Row::PinnedHeader) => group_header(
            "pinned",
            Icon::new(gpui::assets::IconName::Pin),
            words::PINNED.get(),
            cx,
        ),
        // Room above, as a Project has, so it reads apart from the pinned
        // rows.
        Some(Row::ProjectsHeader) => div()
            .pt_2()
            .child(group_header(
                "projects",
                Icon::new(IconName::Folder),
                words::PROJECTS.get(),
                cx,
            ))
            .into_any_element(),
        Some(Row::ProjectHeader {
            id,
            count,
            collapsed,
        }) => {
            let focus = sidebar.row_focus.of(Stop::Project(id), cx);
            let header = Header {
                id,
                ix,
                count,
                collapsed,
                keyboard: keyboard_within(&focus, window, cx),
            };
            // Room above each Project, so the groups read as groups.
            div()
                .pt_2()
                .child(
                    project_header(sidebar, header, cx)
                        .reachable_by(&focus)
                        .taking_focus(),
                )
                .into_any_element()
        }
        Some(Row::Workspace { id, pinned }) => {
            let focus = sidebar.row_focus.of(Stop::Workspace(id, pinned), cx);
            let keyboard = keyboard_within(&focus, window, cx);
            match workspace_row(sidebar, (id, ix), pinned, keyboard, cx) {
                // A gap above each row, so neighbours' fills never touch;
                // a Project's header keeps its larger gap above.
                Some(row) => div()
                    .pt(px(WORKSPACE_GAP))
                    .child(row.reachable_by(&focus).taking_focus())
                    .into_any_element(),
                None => div().h(px(ROW_HEIGHT)).into_any_element(),
            }
        }
        None => div().into_any_element(),
    };
    // The last row keeps clear of the fade the list ends in, so scrolled
    // to the end it shows whole.
    if ix + 1 == sidebar.rows.len() {
        div()
            .pb(px(ensemblr_ui::chrome::OVERLAY_FADE))
            .child(row)
            .into_any_element()
    } else {
        row
    }
}

/// A Project header's facts, as its row in the list holds them.
#[derive(Clone, Copy)]
struct Header {
    id: ProjectId,
    /// Its row in the list.
    ix: usize,
    count: u32,
    collapsed: bool,
    /// The keyboard is on the header: it shows its fold chevron.
    keyboard: bool,
}

/// A header's frame.
fn header(id: ElementId, cx: &App) -> gpui::Stateful<gpui::Div> {
    h_flex()
        .id(id)
        .w_full()
        .h(px(HEADER_HEIGHT))
        .gap_2()
        .px_2()
        .rounded_md()
        // A group's label, a step below a Workspace's name: the small size
        // in the secondary ink.
        .text_small()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
}

/// The pinned group's or the Projects' header: its icon and its label.
fn group_header(id: &'static str, icon: Icon, label: &'static str, cx: &App) -> AnyElement {
    header(ElementId::from(id), cx)
        .child(
            div()
                .flex_none()
                .w(px(SLOT))
                .flex()
                .justify_center()
                .child(icon.size(px(13.)).text_color(cx.theme().muted_foreground)),
        )
        .child(div().flex_1().min_w_0().truncate().child(label))
        .into_any_element()
}

/// A Project being dragged to another place in the sidebar.
#[derive(Debug, Clone)]
struct DraggedProject {
    id: ProjectId,
    /// Its header's row in the list, so a target knows which way it moves.
    ix: usize,
    name: SharedString,
}

impl Render for DraggedProject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        preview(self.name.clone(), cx)
    }
}

/// A Workspace row being dragged to another place in its group: its
/// Project, or the pinned group.
#[derive(Debug, Clone)]
struct DraggedRow {
    id: WorkspaceId,
    group: Group,
    /// Its row in the list, so a target knows which way it moves.
    ix: usize,
    name: SharedString,
}

/// How thick the line is that marks where a dragged row lands.
const LANDING_LINE: f32 = 2.;

/// A drop target's look while the row from list row `from` is over it, at
/// row `at`: a line on the edge the row lands at, as it takes the target's
/// place ([`crate::model::sidebar::placed`]): below when it comes from
/// above, above when from below. Drawn when painted, so nothing moves.
pub(crate) fn landing(style: StyleRefinement, from: usize, at: usize, cx: &App) -> StyleRefinement {
    let line = px(LANDING_LINE);
    let style = if from < at {
        style.border_b(line)
    } else {
        style.border_t(line)
    };
    style.border_color(cx.theme().drag_border)
}

impl Render for DraggedRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        preview(self.name.clone(), cx)
    }
}

/// What follows the pointer while a row is dragged: its name.
pub(crate) fn preview(name: SharedString, cx: &App) -> impl IntoElement {
    div()
        .max_w(px(220.))
        .px_2()
        .py_1()
        .rounded_md()
        .truncate()
        .text_body()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .shadow_md()
        .child(name)
}

/// A Project header's slot: its GitHub owner's avatar, else its own mark
/// (its initial on its tint), which the fold chevron replaces while the header (`group`) is
/// hovered or the keyboard is on it.
fn project_mark(
    sidebar: &Sidebar,
    header: &Header,
    group: SharedString,
    cx: &mut Context<'_, Sidebar>,
) -> AnyElement {
    let (id, collapsed) = (header.id, header.collapsed);
    let avatar = crate::ui::avatar::project_avatar(&sidebar.app, id, px(SLOT), cx);
    let chevron = if collapsed {
        IconName::ChevronRight
    } else {
        IconName::ChevronDown
    };
    div()
        .relative()
        .flex_none()
        .size(px(SLOT))
        .child(
            div()
                .group_hover(group.clone(), gpui::Styled::invisible)
                .when(header.keyboard, gpui::Styled::invisible)
                .child(avatar),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .when(!header.keyboard, |chevron| {
                    chevron
                        .invisible()
                        .group_hover(group, gpui::Styled::visible)
                })
                .child(
                    Icon::new(chevron)
                        .size(px(14.))
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .into_any_element()
}

/// A Project header's +, which makes a Workspace in Project `id`, named
/// `name`, through `app`, and turns while `creating`.
fn add_workspace(
    (id, create_in): (ProjectId, ProjectId),
    name: &str,
    creating: bool,
    app: gpui::Entity<AppState>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(ElementId::from(SharedString::from(format!(
            "project-new-{id}"
        ))))
        .flex_none()
        .probe(format!("project-add-{id}"))
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            // Inside the header with one inset on every side; its hit
            // target still the 28 px floor.
            Inner::icon(
                ElementId::from(SharedString::from(format!("project-add-{id}"))),
                IconName::Plus,
                ensemblr_ui::nested::size(HEADER_HEIGHT),
            )
            .selector(format!("project-add-{id}"))
            .busy(creating)
            .tip(words::new_in(name))
            .on_click(move |_, window, cx| {
                let handle = Some(window.window_handle());
                app.update(cx, |app, cx| {
                    app.create_workspace(create_in, handle, cx).detach();
                });
            }),
        )
}

/// A Project's header: its mark ([`project_mark`]), its name, its count
/// while folded over some Workspaces, Repository settings and Create
/// Workspace from… while hovered ([`super::header_actions`]), and +, which
/// makes a Workspace in this Project and says so. A click
/// folds it, a right click opens its menu, dragging it orders the
/// Projects.
fn project_header(
    sidebar: &Sidebar,
    facts: Header,
    cx: &mut Context<'_, Sidebar>,
) -> gpui::Stateful<gpui::Div> {
    let (id, ix, count) = (facts.id, facts.ix, facts.count);
    let group = SharedString::from(format!("project-{id}"));
    let mark = project_mark(sidebar, &facts, group.clone(), cx);
    let create_in = sidebar.create_in(id, cx);
    let actions = super::header_actions::actions(
        &sidebar.app,
        (id, create_in),
        (&group, facts.keyboard),
        hover_fill(cx),
    );
    let app = sidebar.app.read(cx);
    let project = sidebar
        .projects
        .iter()
        .find(|project| project.rep() == id)
        .cloned();
    let name: SharedString = project
        .as_ref()
        .map(|project| project.name.as_str().to_owned())
        .unwrap_or_default()
        .into();
    let creating = project.as_ref().map_or_else(
        || app.is_creating(id),
        |project| project.clones.iter().any(|clone| app.is_creating(clone.id)),
    );
    // The header a menu is open for keeps the pointer's fill meanwhile.
    let targeted = sidebar.project_menu_for == Some(id);
    let fold = sidebar.layout.clone();
    let reorder = (sidebar.app.clone(), sidebar.layout.clone());
    let creator = sidebar.app.clone();
    header(ElementId::from(group.clone()), cx)
        // The + keeps one inset on every side, the trailing one too.
        .pr(px(ensemblr_ui::nested::inset(HEADER_HEIGHT)))
        .debug_selector({
            let name = group.to_string();
            move || name
        })
        .probe(group.clone())
        .group(group)
        .cursor_pointer()
        // The keyboard's header takes the pointer's fill, which its actions
        // sit on, as a Workspace row does.
        .when(targeted || facts.keyboard, |header| {
            header.bg(hover_fill(cx))
        })
        .hover(|style| style.bg(hover_fill(cx)))
        .child(mark)
        .child(div().flex_1().min_w_0().truncate().child(name.clone()))
        // The count stands in for the rows a fold hides; unfolded, the rows
        // say it, and a fold that hides nothing has nothing to count.
        .when(facts.collapsed && count > 0, |header| {
            header.child(
                div()
                    .flex_none()
                    .text_small()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(ensemblr_ui::ink::meta(cx))
                    .child(count.to_string()),
            )
        })
        .child(actions)
        .child(add_workspace((id, create_in), &name, creating, creator))
        .on_click(move |_, _, cx| {
            let Some(project) = &project else {
                return;
            };
            fold.update(cx, |layout, cx| {
                layout.update(
                    |saved| {
                        let folded = saved.is_collapsed(project);
                        saved.set_collapsed(project, !folded);
                    },
                    cx,
                );
            });
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.open_project_menu(id, event.position, window, cx);
            }),
        )
        .on_drag(DraggedProject { id, ix, name }, |dragged, _, _, cx| {
            cx.new(|_| dragged.clone())
        })
        .drag_over::<DraggedProject>(move |style, dragged, _, cx| {
            if dragged.id == id {
                style
            } else {
                landing(style, dragged.ix, ix, cx)
            }
        })
        // The dragged Project takes this one's place in the user's order.
        .on_drop(move |dragged: &DraggedProject, _, cx| {
            let moved = dragged.id;
            dropped(&reorder, cx, |_, projects, _| {
                let order = projects_placed(projects, moved, id)?;
                Some(move |saved: &mut SavedLayout| saved.project_order = order)
            });
        })
}

/// The app and the layout a drop reads and changes.
type DropOn = (gpui::Entity<AppState>, gpui::Entity<Layout>);

/// Keeps what a drop changes in the layout: `placed` reads the store, the
/// Projects and the layout and answers the change, or `None` when the drop
/// moves nothing.
fn dropped<F: FnOnce(&mut SavedLayout)>(
    (app, layout): &DropOn,
    cx: &mut App,
    placed: impl FnOnce(&Store, &[AppProject], &SavedLayout) -> Option<F>,
) {
    let (app, saved) = (app.read(cx), layout.read(cx).saved());
    let Some(change) = placed(app.store(), &app.projects(saved), saved) else {
        return;
    };
    layout.update(cx, |layout, cx| layout.update(change, cx));
}

/// From this sidebar width up a row shows its change stats; a narrower
/// sidebar leaves the name their room (the design language, §3.5).
const STATS_FROM: f32 = 252.;

/// A Workspace's row, as Ensemblr 0.2's: its mark, its name on one line
/// (the accent's dot after it while unread) and its change stats at the
/// line's end, then its branch. A click selects it, a right click opens
/// its menu, dragging orders it within its Project, or within the pinned
/// group. `ix` is its row in the list.
fn workspace_row(
    sidebar: &Sidebar,
    (id, ix): (WorkspaceId, usize),
    pinned: bool,
    keyboard: bool,
    cx: &Context<'_, Sidebar>,
) -> Option<gpui::Stateful<gpui::Div>> {
    let app = sidebar.app.read(cx);
    let summary = app.store().workspace(id)?;
    let selected = app.view() == View::Workspace && app.selected() == Some(id);
    // The row a menu is open for keeps the pointer's fill meanwhile.
    let targeted = sidebar.menu_for == Some(id);
    let activity = &summary.activity;
    // The selected row's name is semibold, where the user is; every other
    // name is medium. Unread is the accent's dot, as on a chat tab and a
    // Board card, never a heavier name.
    let weight = if selected {
        FontWeight::SEMIBOLD
    } else {
        FontWeight::MEDIUM
    };
    let unread = matches!(status::weight(activity.unread), Weight::Unread);
    let name: SharedString = summary.name.as_str().to_owned().into();
    let standing = app.standing(id);
    let (mark, said) = crate::ui::status_mark::of_workspace(
        summary,
        crate::model::chat::tabs::failed_session(app.store().sessions_of(id)),
    );
    let hover_group: SharedString = format!("row-{id}").into();
    let group = if pinned {
        Group::Pinned
    } else {
        group_of(app.store(), &sidebar.projects, id)?
    };
    let dragged = DraggedRow {
        id,
        group,
        ix,
        name: name.clone(),
    };
    let (select, reorder) = (
        sidebar.app.clone(),
        (sidebar.app.clone(), sidebar.layout.clone()),
    );
    let hover = hover_fill(cx);
    let glyphs = glyphs(
        sidebar,
        id,
        pinned || summary.pinned,
        (&hover_group, keyboard),
        if selected { selected_fill(cx) } else { hover },
        cx,
    );
    let wide = sidebar.layout.read(cx).saved().sidebar_width >= STATS_FROM;
    let stats = wide
        .then(|| crate::ui::review::parts::change_stats_in_color(summary.changes.as_ref(), cx))
        .flatten();
    let row = v_flex()
        .id(ElementId::from(SharedString::from(format!(
            "workspace-{id}"
        ))))
        .probe(format!("workspace-{id}"))
        .group(hover_group.clone())
        .w_full()
        .h(px(ROW_HEIGHT))
        .justify_center()
        .gap_1()
        .px(px(ensemblr_ui::nav_row::INSET))
        .rounded_md()
        .cursor_pointer()
        .text_color(cx.theme().sidebar_foreground)
        // Where the user is: a fill clearly past hover's, the accent mark
        // and the name in semibold.
        .relative()
        .when(selected, |row| {
            row.bg(selected_fill(cx))
                .child(ensemblr_ui::nav_row::selected_mark(cx))
        })
        // The keyboard on a row shows its pin and menu, on the fill the
        // pointer would give it.
        .when(!selected && (targeted || keyboard), |row| row.bg(hover))
        .when(!selected, |row| row.hover(|style| style.bg(hover)))
        .child(title_line(
            summary,
            (mark, said, standing.busy()),
            (weight, unread),
            stats,
            cx,
        ))
        .child(second_line(app, summary, cx))
        .child(glyphs)
        // The press gives the row the keyboard (`taking_focus`), inside the
        // list's own keys (⌥↑, ⌥↓).
        .on_click(move |_, _, cx| select.update(cx, |app, cx| app.select(id, cx)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.open_menu(id, event.position, window, cx);
            }),
        )
        .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
        .drag_over::<DraggedRow>(move |style, dragged, _, cx| {
            if dragged.group == group && dragged.id != id {
                landing(style, dragged.ix, ix, cx)
            } else {
                style
            }
        })
        // The dragged row takes this one's place in their group's order;
        // a drop on another group's row moves nothing.
        .on_drop(move |dragged: &DraggedRow, _, cx| {
            let moved = dragged.id;
            dropped(&reorder, cx, |store, projects, saved| {
                let placed = workspace_placed(store, projects, saved, moved, id)?;
                let projects = projects.to_vec();
                Some(move |saved: &mut SavedLayout| keep(saved, &projects, placed))
            });
        });
    Some(row)
}

/// A row's first line: its mark, a spinner while it is `busy`, its name
/// cut to one line, the unread dot and `stats` at the line's end. The
/// name's tooltip gives it whole, with what the agent last said and what
/// runs in its dock.
fn title_line(
    summary: &ensemblr_client::WorkspaceSummary,
    (mark, said, busy): (
        crate::model::workspace_mark::WorkspaceMark,
        SharedString,
        Option<crate::model::work_state::Busy>,
    ),
    (weight, unread): (FontWeight, bool),
    stats: Option<gpui::Div>,
    cx: &App,
) -> gpui::Div {
    let id = summary.id;
    let name: SharedString = summary.name.as_str().to_owned().into();
    let (glyph, said) = match busy {
        Some(busy) => (
            crate::ui::status_mark::busy_glyph(cx),
            crate::strings::work_state::doing(busy).into(),
        ),
        None => (crate::ui::status_mark::workspace_glyph(mark, cx), said),
    };
    h_flex()
        .w_full()
        .gap_2()
        .child(
            div()
                .id(ElementId::from(SharedString::from(format!("mark-{id}"))))
                .flex_none()
                .w(px(SLOT))
                .flex()
                .justify_center()
                .tip(said)
                .child(glyph),
        )
        .child(
            div()
                .id(ElementId::from(SharedString::from(format!("name-{id}"))))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_body()
                .font_weight(weight)
                .tip(super::running::with_running(
                    format!("{name}\n{}", status_text(summary)),
                    &summary.running,
                ))
                .child(name),
        )
        .when(unread, |line| {
            line.child(ensemblr_ui::tab_strip::unread_dot(cx))
        })
        .children(stats)
}

/// A sidebar row's fill under the pointer, the nav row's, opaque on the
/// sidebar.
pub(super) fn hover_fill(cx: &App) -> gpui::Hsla {
    ensemblr_ui::nav_row::hover_bg(cx)
}

/// The selected row's fill, the nav row's, opaque on the sidebar.
pub(super) fn selected_fill(cx: &App) -> gpui::Hsla {
    ensemblr_ui::nav_row::selected_bg(cx)
}

/// How far the pin and menu sit from the row's right edge and from its
/// bottom: the inner controls' inset in a row this tall
/// (`ensemblr_ui::nested`), 8 px round 28 px buttons, the nav row's inset.
pub(super) const ACTION_INSET: f32 = ensemblr_ui::nested::inset(ROW_HEIGHT);

const _: () = assert!(ensemblr_ui::nested::size(ROW_HEIGHT) == ensemblr_ui::parts::DENSE_CONTROL);
const _: () = assert!(ACTION_INSET == ensemblr_ui::nav_row::INSET);

/// How wide the fade is that the pin and menu's backing starts with, so
/// the text it covers trails off rather than being cut.
const ACTION_FADE: f32 = 16.;

/// A row's second line under its name: what is happening to it while it is
/// busy or its worktree is gone, else its branch in the secondary ink,
/// whole in its tooltip; then what runs in its dock (`super::running`) and
/// its Environment.
fn second_line(app: &AppState, summary: &ensemblr_client::WorkspaceSummary, cx: &App) -> gpui::Div {
    let work = crate::ui::move_to::progress::row_line(app, summary.id, cx)
        .or_else(|| crate::ui::status_mark::work_line(app.standing(summary.id), cx))
        .map(IntoElement::into_any_element);
    let line = work.unwrap_or_else(|| {
        let branch: SharedString = summary.branch.as_str().to_owned().into();
        div()
            .id(ElementId::from(SharedString::from(format!(
                "branch-{}",
                summary.id
            ))))
            .w_full()
            .truncate()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .tip(Tip::code(branch.clone()))
            .child(branch)
            .into_any_element()
    });
    let mark = super::environments::mark_text(app, summary.id);
    h_flex()
        .w_full()
        .pl(px(SLOT + 7.5))
        .gap_2()
        .child(div().flex_1().min_w_0().child(line))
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

/// What the agent last said, as text: its last line, or its mark's name.
fn status_text(summary: &ensemblr_client::WorkspaceSummary) -> String {
    match &summary.activity.last_line {
        Some(said) => preview_line(said),
        None => words::mark_name(status::name(&summary.activity.mark)).to_owned(),
    }
}

/// A Board card's second line: always a status in the UI face, the agent's
/// last line or, before it has said anything, its mark's name.
pub(crate) fn status_line(summary: &ensemblr_client::WorkspaceSummary, cx: &App) -> gpui::Div {
    let line = div()
        .w_full()
        .truncate()
        .text_small()
        .text_color(cx.theme().muted_foreground);
    match &summary.activity.last_line {
        Some(said) => line.child(preview_line(said)),
        None => line.child(words::mark_name(status::name(&summary.activity.mark))),
    }
}

/// The pin and menu glyphs a row shows under the pointer or the keyboard,
/// centred on the row's two lines and [`ACTION_INSET`] from its right edge
/// and its bottom, so their fills stay inside the row's. They sit on the
/// row's own `fill`, which fades in over the lines' ends, so they cover
/// the change stats and the branch's end rather than the lines leaving
/// them room all the time.
/// They turn visible rather than appear: an element that hover takes out of
/// `display: none` is painted in a frame that never laid it out, and GPUI
/// panics ("must call prepaint before paint").
fn glyphs(
    sidebar: &Sidebar,
    id: WorkspaceId,
    pinned: bool,
    (group, keyboard): (&SharedString, bool),
    fill: gpui::Hsla,
    cx: &Context<'_, Sidebar>,
) -> impl IntoElement {
    let pin_app = sidebar.app.clone();
    // A button keeps its press to itself; the rest of the backing selects
    // the row, as the text under it would.
    let slot = |name: String, button: Button| {
        div()
            .id(ElementId::from(SharedString::from(format!("{name}-slot"))))
            .flex_none()
            .probe(name)
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(button)
    };
    let pin = Button::new(ElementId::from(SharedString::from(format!("pin-{id}"))))
        .ghost()
        .dense()
        .icon(if pinned {
            gpui::assets::IconName::PinOff
        } else {
            gpui::assets::IconName::Pin
        })
        .tip(crate::strings::commands::pin(pinned))
        .on_click(move |_, window, cx| {
            command::handlers::run(CommandId::PinWorkspace, &pin_app, id, window, cx);
        });
    let menu = Button::new(ElementId::from(SharedString::from(format!("menu-{id}"))))
        .ghost()
        .dense()
        .icon(IconName::Ellipsis)
        .tip(words::ROW_MENU)
        // From the keyboard the pointer can be anywhere: the event's place
        // is under the button then.
        .on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
            this.open_menu(id, event.position(), window, cx);
        }));
    h_flex()
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .group_hover(group.clone(), |glyphs| glyphs.opacity(1.))
        // Clear, not hidden, while they wait for the pointer: a hidden
        // control is no tab stop, so Shift+Tab would pass them by.
        .when(!keyboard, |glyphs| glyphs.opacity(0.))
        .child(div().w(px(ACTION_FADE)).h_full().bg(gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(fill.opacity(0.), 0.),
            gpui::linear_color_stop(fill, 1.),
        )))
        .child(
            h_flex()
                .h_full()
                .pr(px(ACTION_INSET))
                .gap_1()
                // The row's corners: a rounded row clips none of its
                // children.
                .rounded_r_md()
                .bg(fill)
                .child(slot(format!("pin-{id}"), pin))
                .child(slot(format!("menu-{id}"), menu)),
        )
}
