//! The sidebar's list: Project headers, the pinned group and Workspace
//! rows (two lines, 44 px: the mark, the name, the change stats, then the
//! agent's last line), and what shows instead while connecting, without a
//! daemon, with no Project or when the filter matches nothing.

use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_ui::focus::{Reach as _, keyboard_within};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::Sidebar;
use super::keys::Stop;
use crate::command::{self, CommandId, OpenProject};
use crate::model::sidebar::{HEADER_HEIGHT, ROW_HEIGHT, Row, workspaces_of};
use crate::model::status::{self, Weight};
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::strings::sidebar as words;
use crate::ui::avatar::project_avatar;
use crate::ui::status_mark::status_mark;

/// Below this width the change stats leave the rows (the design language,
/// §3.1).
const STATS_FROM: f32 = 252.;

/// The slot a header's chevron and a row's mark sit in, so names line up.
const SLOT: f32 = 14.;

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
        .then(|| quiet(words::NO_MATCHES, cx))
}

/// The final layout with flat bars at real heights: no shimmer, no shift
/// once the rows arrive (the design language, §4.1).
fn skeleton(cx: &App) -> AnyElement {
    let bar = |width: f32, height: f32| {
        div()
            .w(px(width))
            .h(px(height))
            .rounded_sm()
            .bg(cx.theme().sidebar_accent)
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
            .gap_1p5()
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
        .px_2()
        .pt_2()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(words::NO_PROJECTS)
        .child(
            h_flex().child(
                Button::new("open-project")
                    .dense()
                    .text()
                    .label(words::OPEN_PROJECT)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenProject), cx)),
            ),
        )
        .into_any_element()
}

/// A sentence where the rows would be.
fn quiet(text: &'static str, cx: &App) -> AnyElement {
    div()
        .px_2()
        .pt_2()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// Row `ix` of the list.
pub(super) fn row(
    sidebar: &mut Sidebar,
    ix: usize,
    width: f32,
    window: &mut Window,
    cx: &mut Context<'_, Sidebar>,
) -> AnyElement {
    match sidebar.rows.get(ix).copied() {
        Some(Row::PinnedHeader) => pinned_header(cx),
        Some(Row::ProjectHeader {
            id,
            count,
            collapsed,
        }) => {
            let focus = sidebar.row_focus.of(Stop::Project(id), cx);
            let header = Header {
                id,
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
            match workspace_row(sidebar, id, pinned, width, keyboard, cx) {
                Some(row) => row.reachable_by(&focus).taking_focus().into_any_element(),
                None => div().h(px(ROW_HEIGHT)).into_any_element(),
            }
        }
        None => div().into_any_element(),
    }
}

/// A Project header's facts, as its row in the list holds them.
#[derive(Clone, Copy)]
struct Header {
    id: ProjectId,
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
        .text_step(ensemblr_ui::type_ramp::SMALL)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
}

/// The pinned group's header.
fn pinned_header(cx: &App) -> AnyElement {
    header(ElementId::from("pinned"), cx)
        .child(
            div().flex_none().w(px(SLOT)).flex().justify_center().child(
                Icon::new(gpui::assets::IconName::Pin)
                    .size(px(13.))
                    .text_color(cx.theme().muted_foreground),
            ),
        )
        .child(div().flex_1().min_w_0().truncate().child(words::PINNED))
        .into_any_element()
}

/// A Project being dragged to another place in the sidebar.
#[derive(Debug, Clone)]
struct DraggedProject {
    id: ProjectId,
    name: SharedString,
}

impl Render for DraggedProject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        preview(self.name.clone(), cx)
    }
}

/// A Workspace row being dragged to another place in its Project.
#[derive(Debug, Clone)]
struct DraggedRow {
    id: WorkspaceId,
    project: ProjectId,
    name: SharedString,
}

impl Render for DraggedRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        preview(self.name.clone(), cx)
    }
}

/// What follows the pointer while a row is dragged: its name.
fn preview(name: SharedString, cx: &App) -> impl IntoElement {
    div()
        .max_w(px(220.))
        .px_2()
        .py_1()
        .rounded_md()
        .truncate()
        .text_sm()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .border_1()
        .border_color(cx.theme().border)
        .shadow_md()
        .child(name)
}

/// A Project header's slot: its GitHub owner's avatar, or a folder for a
/// Project with no GitHub remote, which the fold chevron replaces while
/// the header (`group`) is hovered.
fn project_mark(
    sidebar: &Sidebar,
    header: &Header,
    group: SharedString,
    cx: &mut Context<'_, Sidebar>,
) -> AnyElement {
    let (id, collapsed) = (header.id, header.collapsed);
    let remote = sidebar
        .app
        .read(cx)
        .store()
        .project(id)
        .and_then(|project| project.remote.clone());
    let avatar = project_avatar(&sidebar.app, remote.as_deref(), px(SLOT), cx);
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

/// A Project's header: its mark ([`project_mark`]), its name and count,
/// and +, which makes a Workspace in this Project and says so. A click
/// folds it, a right click opens its menu, dragging it orders the
/// Projects.
fn project_header(
    sidebar: &Sidebar,
    facts: Header,
    cx: &mut Context<'_, Sidebar>,
) -> gpui::Stateful<gpui::Div> {
    let (id, count) = (facts.id, facts.count);
    let group = SharedString::from(format!("project-{id}"));
    let mark = project_mark(sidebar, &facts, group.clone(), cx);
    let app = sidebar.app.read(cx);
    let name: SharedString = app
        .store()
        .project(id)
        .map(|project| project.name.as_str().to_owned())
        .unwrap_or_default()
        .into();
    let creating = app.is_creating(id);
    // The header a menu is open for keeps the pointer's fill meanwhile.
    let targeted = sidebar.project_menu_for == Some(id);
    let layout = sidebar.layout.clone();
    let (fold, reorder) = (layout.clone(), layout);
    let creator = sidebar.app.clone();
    header(ElementId::from(group.clone()), cx)
        .probe(group.clone())
        .group(group)
        .cursor_pointer()
        .when(targeted, |header| {
            header.bg(cx.theme().sidebar_accent.opacity(0.6))
        })
        .hover(|style| style.bg(cx.theme().sidebar_accent.opacity(0.6)))
        .child(mark)
        .child(div().flex_1().min_w_0().truncate().child(name.clone()))
        .child(
            div()
                .flex_none()
                .text_size(px(12.))
                .font_weight(FontWeight::NORMAL)
                .text_color(cx.theme().muted_foreground)
                .child(count.to_string()),
        )
        .child(
            div()
                .id(ElementId::from(SharedString::from(format!(
                    "project-new-{id}"
                ))))
                .flex_none()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    Button::new(ElementId::from(SharedString::from(format!(
                        "project-add-{id}"
                    ))))
                    .ghost()
                    .dense()
                    .icon(IconName::Plus)
                    .loading(creating)
                    .tooltip(words::new_in(&name))
                    .on_click(move |_, window, cx| {
                        let handle = Some(window.window_handle());
                        creator.update(cx, |app, cx| app.create_workspace(id, handle, cx).detach());
                    }),
                ),
        )
        .on_click(move |_, _, cx| {
            fold.update(cx, |layout, cx| {
                layout.update(
                    |saved| {
                        if !saved.collapsed.remove(&id) {
                            saved.collapsed.insert(id);
                        }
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
        .on_drag(DraggedProject { id, name }, |dragged, _, _, cx| {
            cx.new(|_| dragged.clone())
        })
        .drag_over::<DraggedProject>(|style, _, _, cx| style.bg(cx.theme().sidebar_accent))
        .on_drop(move |dragged: &DraggedProject, _, cx| {
            reorder_projects(&reorder, dragged.id, id, cx);
        })
}

/// Puts Project `moved` where `onto` is in the user's order.
fn reorder_projects(
    layout: &gpui::Entity<crate::state::layout::Layout>,
    moved: ProjectId,
    onto: ProjectId,
    cx: &mut App,
) {
    if moved == onto {
        return;
    }
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                let order = &mut saved.project_order;
                for project in [moved, onto] {
                    if !order.contains(&project) {
                        order.push(project);
                    }
                }
                order.retain(|project| *project != moved);
                let at = order
                    .iter()
                    .position(|project| *project == onto)
                    .unwrap_or(order.len());
                order.insert(at, moved);
            },
            cx,
        );
    });
}

/// A Workspace's row: its mark, its name (bolder while unread), its change
/// stats (pin and menu on hover), then its agent's last line. A click
/// selects it, a right click opens its menu, dragging orders it within its
/// Project.
fn workspace_row(
    sidebar: &Sidebar,
    id: WorkspaceId,
    pinned: bool,
    width: f32,
    keyboard: bool,
    cx: &Context<'_, Sidebar>,
) -> Option<gpui::Stateful<gpui::Div>> {
    let app = sidebar.app.read(cx);
    let summary = app.store().workspace(id)?;
    let selected = app.view() == View::Workspace && app.selected() == Some(id);
    // The row a menu is open for keeps the pointer's fill meanwhile.
    let targeted = sidebar.menu_for == Some(id);
    let activity = &summary.activity;
    let weight = match status::weight(activity.unread) {
        _ if selected => FontWeight::SEMIBOLD,
        Weight::Read => FontWeight::MEDIUM,
        Weight::Unread => FontWeight::SEMIBOLD,
    };
    let name: SharedString = summary.name.as_str().to_owned().into();
    let accessible: SharedString =
        words::row_name(&name, status::name(&activity.mark), activity.unread).into();
    let group: SharedString = format!("row-{id}").into();
    let dragged = DraggedRow {
        id,
        project: summary.project,
        name: name.clone(),
    };
    let (select, reorder) = (
        sidebar.app.clone(),
        (sidebar.app.clone(), sidebar.layout.clone()),
    );
    let shown = Shown {
        stats: width >= STATS_FROM,
        keyboard,
    };
    let trailing = trailing(sidebar, summary, pinned, shown, &group, cx);
    let hover = cx.theme().sidebar_accent.opacity(0.6);
    let row = v_flex()
        .id(ElementId::from(SharedString::from(format!(
            "workspace-{id}"
        ))))
        .probe(format!("workspace-{id}"))
        .group(group.clone())
        .w_full()
        .h(px(ROW_HEIGHT))
        .justify_center()
        .gap_0p5()
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .text_color(cx.theme().sidebar_foreground)
        // Where the user is: a fill clearly past hover's, and the name in
        // semibold.
        .when(selected, |row| row.bg(selected_fill(cx)))
        .when(!selected && targeted, |row| row.bg(hover))
        .when(!selected, |row| row.hover(|style| style.bg(hover)))
        .child(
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
                        .tooltip(move |window, cx| {
                            gpui_component::tooltip::Tooltip::new(accessible.clone())
                                .build(window, cx)
                        })
                        .child(status_mark(activity.mark, cx)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_weight(weight)
                        .child(name),
                ),
        )
        .child(second_row(
            crate::ui::sync::second_line(app, summary, cx),
            trailing,
        ))
        // The press gives the row the keyboard (`taking_focus`), inside the
        // list's own keys (⌥↑, ⌥↓).
        .on_click(move |_, _, cx| select.update(cx, |app, cx| app.select(id, cx)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.open_menu(id, event.position, window, cx);
            }),
        )
        .when(!pinned, |row| {
            row.on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                .drag_over::<DraggedRow>(|style, _, _, cx| style.bg(cx.theme().sidebar_accent))
                .on_drop(move |dragged: &DraggedRow, _, cx| {
                    let (app, layout) = &reorder;
                    reorder_row(app, layout, dragged, id, cx);
                })
        });
    Some(row)
}

/// What a row's end shows besides the pointer's glyphs.
#[derive(Clone, Copy)]
struct Shown {
    /// The change stats: the sidebar is wide enough.
    stats: bool,
    /// The pin and menu glyphs: the keyboard is on the row.
    keyboard: bool,
}

/// The selected row's fill: the sidebar's accent at about twice its
/// strength, well past hover's 60%.
fn selected_fill(cx: &App) -> gpui::Hsla {
    let accent = cx.theme().sidebar_accent;
    gpui::Hsla {
        a: (accent.a * 1.8).min(1.),
        ..accent
    }
}

/// A row's second line under its name: `line`, then `trailing`, the change
/// stats with the pin and menu over them on hover, so the name leads.
fn second_row(line: gpui::Div, trailing: impl IntoElement) -> gpui::Div {
    h_flex()
        .w_full()
        .gap_2()
        .pl(px(SLOT + 7.5))
        .child(div().flex_1().min_w_0().child(line))
        .child(trailing)
}

/// A row's or a card's second line: the agent's last line, or, before an
/// agent has said anything, the branch, in the code face.
pub(crate) fn second_line(summary: &ensemblr_client::WorkspaceSummary, cx: &App) -> gpui::Div {
    let line = div()
        .w_full()
        .truncate()
        .text_size(px(12.))
        .text_color(cx.theme().muted_foreground);
    match &summary.activity.last_line {
        Some(said) => line.child(said.clone()),
        None => line
            .font_family(cx.theme().mono_font_family.clone())
            .child(summary.branch.as_str().to_owned()),
    }
}

/// A row's end: its change stats, when the sidebar is wide enough, with the
/// pin and menu glyphs laid over them rather than replacing them, so
/// hovering changes no layout.
fn trailing(
    sidebar: &Sidebar,
    summary: &ensemblr_client::WorkspaceSummary,
    pinned: bool,
    shown: Shown,
    group: &SharedString,
    cx: &Context<'_, Sidebar>,
) -> impl IntoElement {
    let stats = shown
        .stats
        .then(|| crate::ui::review::parts::change_stats(summary.changes.as_ref(), cx))
        .flatten();
    div()
        .relative()
        .flex_none()
        // Room for the pin and menu, so on hover they never cover the line.
        .min_w(px(2. * ensemblr_ui::parts::DENSE_CONTROL + 2.))
        .flex()
        .justify_end()
        .when_some(stats, |slot, stats| {
            slot.child(
                stats
                    .group_hover(group.clone(), gpui::Styled::invisible)
                    .when(shown.keyboard, gpui::Styled::invisible),
            )
        })
        .child(glyphs(
            sidebar,
            summary.id,
            pinned || summary.pinned,
            (group, shown.keyboard),
            cx,
        ))
}

/// The pin and menu glyphs a row shows under the pointer, over its stats.
/// They turn visible rather than appear: an element that hover takes out of
/// `display: none` is painted in a frame that never laid it out, and GPUI
/// panics ("must call prepaint before paint").
fn glyphs(
    sidebar: &Sidebar,
    id: WorkspaceId,
    pinned: bool,
    (group, keyboard): (&SharedString, bool),
    cx: &Context<'_, Sidebar>,
) -> impl IntoElement {
    let pin_app = sidebar.app.clone();
    h_flex()
        .id(ElementId::from(SharedString::from(format!("glyphs-{id}"))))
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .items_center()
        .gap_0p5()
        // Clear, not hidden, while they wait for the pointer: a hidden
        // control is no tab stop, so Shift+Tab would pass them by.
        .when(!keyboard, |glyphs| {
            glyphs
                .opacity(0.)
                .group_hover(group.clone(), |glyphs| glyphs.opacity(1.))
        })
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            Button::new(ElementId::from(SharedString::from(format!("pin-{id}"))))
                .ghost()
                .dense()
                .icon(if pinned {
                    gpui::assets::IconName::PinOff
                } else {
                    gpui::assets::IconName::Pin
                })
                .tooltip(crate::strings::commands::pin(pinned))
                .on_click(move |_, window, cx| {
                    command::handlers::run(CommandId::PinWorkspace, &pin_app, id, window, cx);
                }),
        )
        .child(
            Button::new(ElementId::from(SharedString::from(format!("menu-{id}"))))
                .ghost()
                .dense()
                .icon(IconName::Ellipsis)
                .tooltip(words::ROW_MENU)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let at = window.mouse_position();
                    this.open_menu(id, at, window, cx);
                })),
        )
}

/// Puts `dragged` where `onto` is in its Project's order.
fn reorder_row(
    app: &gpui::Entity<AppState>,
    layout: &gpui::Entity<crate::state::layout::Layout>,
    dragged: &DraggedRow,
    onto: WorkspaceId,
    cx: &mut App,
) {
    let Some(project) = app.read(cx).store().workspace(onto).map(|w| w.project) else {
        return;
    };
    if project != dragged.project || dragged.id == onto {
        return;
    }
    let mut order = workspaces_of(app.read(cx).store(), layout.read(cx).saved(), project);
    order.retain(|id| *id != dragged.id);
    let at = order
        .iter()
        .position(|id| *id == onto)
        .unwrap_or(order.len());
    order.insert(at, dragged.id);
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.workspace_order.insert(project, order);
            },
            cx,
        );
    });
}
