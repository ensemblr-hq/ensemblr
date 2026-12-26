//! A Board card, as tall as its content: the mark and the name on up to
//! two lines, its status on one (the agent's last line, else its mark's
//! name), then the Project and the branch, and the change stats. On a
//! narrow card the lines under the name start under the mark.
//! A card that needs the user wears the attention edge and tint; nothing
//! else changes a card's frame. The selection lays the light hover fill on
//! and a neutral inset edge, so the attention colour keeps meaning "needs
//! you" and the selection never outweighs it.

use ensemblr_core::WorkspaceId;
use ensemblr_core::activity::Mark;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, BoxShadow, Context, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Point, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::BoardView;
use super::column::{HEADER, INSET};
use crate::model::board::{CARD_GAP, CARD_MIN_HEIGHT};
use crate::model::status::Tone;
use crate::model::workspace_mark::WorkspaceMark;
use crate::state::app::AppState;
use crate::state::board::DraggedCard;
use crate::ui::status_mark::{color, workspace_status_mark};

/// The selected card's inset edge: the ink at this strength.
const SELECTED_EDGE: f32 = 0.5;

/// The selected card's edge width.
const SELECTED_EDGE_WIDTH: f32 = 1.5;

/// How strongly a card that needs the user takes the accent's tint.
const NEEDS_TINT: f32 = 0.06;

/// A card's padding above and below, and between its lines.
const PAD_Y: f32 = ensemblr_ui::space::INLINE;
const LINE_GAP: f32 = ensemblr_ui::space::TIGHT;

/// Where the name starts, past the mark.
const NAME_INDENT: f32 = 12. + 8.;

/// The narrowest card whose lines under the name start where the name
/// does. A narrower one runs them from its own edge, under the mark, where
/// the room is worth more than the alignment.
const INDENT_FROM: f32 = 260.;

/// Where the lines under the name start on a card `width` wide.
fn indent(width: f32) -> f32 {
    if width < INDENT_FROM { 0. } else { NAME_INDENT }
}

/// The selected card's edge, inside it so its neighbours can't clip it.
/// Neutral: blue stays for a card that needs the user.
pub(super) fn selected_edge(cx: &App) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: cx.theme().foreground.opacity(SELECTED_EDGE),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(SELECTED_EDGE_WIDTH),
        inset: true,
    }]
}

/// What a card shows, read from the store.
struct Face {
    id: WorkspaceId,
    name: SharedString,
    mark: (WorkspaceMark, SharedString),
    /// What it waits for while it is busy: a spinner takes the mark's place.
    busy: Option<crate::model::work_state::Busy>,
    unread: bool,
    second: gpui::Div,
    project: SharedString,
    branch: SharedString,
    stats: Option<gpui::Div>,
    /// The count of its live child worktrees, while it has any.
    worktrees: Option<gpui::Stateful<gpui::Div>>,
    /// The Machine it runs on, while the app has more than one Environment.
    environment: Option<String>,
}

/// Returns what card `id` shows, read from `app` in `cx`; `None` for a
/// Workspace the store no longer holds.
fn face(app: &Entity<AppState>, id: WorkspaceId, cx: &App) -> Option<Face> {
    let state = app.read(cx);
    let store = state.store();
    let summary = store.workspace(id)?;
    let standing = state.standing(id);
    Some(Face {
        id,
        name: summary.name.as_str().to_owned().into(),
        mark: crate::ui::status_mark::of_workspace(
            summary,
            crate::model::chat::tabs::failed_session(store.sessions_of(id)),
            store
                .project(summary.project)
                .and_then(|project| project.forge.as_ref())
                .map(|forge| forge.forge),
        ),
        busy: standing.busy(),
        unread: summary.activity.unread,
        second: crate::ui::move_to::progress::card_line(app, id, cx)
            .or_else(|| crate::ui::status_mark::work_line(standing, cx))
            .unwrap_or_else(|| crate::ui::sidebar::rows::status_line(summary, cx)),
        branch: summary.branch.as_str().to_owned().into(),
        project: store
            .project(summary.project)
            .map(|project| project.name.as_str().to_owned())
            .unwrap_or_default()
            .into(),
        stats: crate::ui::review::parts::change_stats(summary.changes.as_ref(), cx),
        worktrees: crate::ui::worktree_marks::count_mark(
            format!("card-worktrees-{id}"),
            summary,
            cx,
        ),
        environment: crate::ui::sidebar::environments::mark_text(state, id),
    })
}

/// A card's mark under `id`'s prefix: the spinner while it is busy, saying
/// what for, else its Workspace's mark.
fn mark(face: &Face, id: &str, cx: &App) -> AnyElement {
    let id = format!("{id}-{}", face.id);
    match face.busy {
        Some(busy) => div()
            .id(SharedString::from(id))
            .flex_none()
            .tip(crate::strings::work_state::doing(busy))
            .child(crate::ui::status_mark::busy_glyph(cx))
            .into_any_element(),
        None => workspace_status_mark(id, face.mark.clone(), cx),
    }
}

/// A card's surface, `width` wide: the name on up to two lines, the agent's
/// last line on one, and the Project's line right under it, so a card holds
/// no blank band. The name starts at the same inset on every card; the
/// lines under it start there too unless the card is narrow.
fn surface(face: Face, width: f32, cx: &App) -> gpui::Div {
    let needs = matches!(face.mark.0, WorkspaceMark::Agent(Mark::NeedsYou { .. }));
    let under_name = px(indent(width));
    v_flex()
        .min_h(px(CARD_MIN_HEIGHT))
        .gap(px(LINE_GAP))
        .px_3()
        .py(px(PAD_Y))
        .rounded_lg()
        .border_1()
        // Needs you: the attention card's edge and a faint tint of the
        // accent, apart from the selection, which is a neutral inset edge.
        .border_color(if needs {
            color(Tone::Needs, cx).opacity(ensemblr_ui::timeline::NEEDS_YOU_EDGE)
        } else {
            cx.theme().border
        })
        .bg(card_fill(needs, cx))
        .text_color(cx.theme().foreground)
        // The name takes one line or two, from the top.
        .child(
            h_flex()
                .flex_none()
                .items_start()
                .gap_2()
                // The mark sits on the first line's centre.
                .child(div().pt(px(4.)).child(mark(&face, "card-mark", cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .line_clamp(2)
                        .text_ellipsis()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(face.name.clone()),
                )
                // One weight for every title: unread is the accent's dot,
                // as on a chat tab, on the first line's centre.
                .when(face.unread, |row| {
                    row.child(div().pt(px(7.)).child(ensemblr_ui::tab_strip::unread_dot(cx)))
                }),
        )
        // One line of status: the name leads, and the card stays compact.
        .child(face.second.pl(under_name))
        // The Machine it runs on, on a line of its own so the Project's
        // name keeps its room.
        .children(face.environment.as_ref().map(|name| {
            h_flex().pl(under_name).child(
                crate::ui::sidebar::environments::chip(
                    SharedString::from(format!("card-environment-{}", face.id)).into(),
                    name,
                    cx,
                ),
            )
        }))
        // The Project and the stats share one line at every width: the
        // stats keep their own column on the right, the Project truncates.
        .child(
            h_flex()
                .justify_between()
                .gap_x_2()
                .pl(under_name)
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("{} · {}", face.project, face.branch)),
                )
                .children(face.worktrees)
                .children(face.stats.map(gpui::Styled::flex_none)),
        )
}

/// A card's own fill, a step off its column's well: the page in light,
/// where the well is darker, and the secondary surface in dark, where the
/// page would sink below the well. A faint tint of the attention colour
/// when it needs the user.
fn card_fill(needs: bool, cx: &App) -> gpui::Hsla {
    let base = if cx.theme().is_dark() {
        cx.theme().secondary
    } else {
        cx.theme().background
    };
    if needs {
        base.blend(color(Tone::Needs, cx).opacity(NEEDS_TINT))
    } else {
        base
    }
}

/// Card `id` in its list: a click selects it, a double click opens it, a
/// right click opens its menu, and it drags to another place.
pub(super) fn card(view: &BoardView, id: WorkspaceId, cx: &Context<'_, BoardView>) -> AnyElement {
    let Some(face) = face(&view.app, id, cx) else {
        return div().h(px(CARD_MIN_HEIGHT)).into_any_element();
    };
    let app = view.app.read(cx);
    let selected = app.cursor() == Some(id);
    let from = app
        .store()
        .workspace(id)
        .map(|summary| summary.column)
        .unwrap_or_default();
    let width = super::column::card_width(view, from);
    let dragged = DraggedCard {
        workspace: id,
        from,
        name: face.name.clone(),
        app: view.app.clone(),
        width,
    };
    let rest = card_fill(
        matches!(face.mark.0, WorkspaceMark::Agent(Mark::NeedsYou { .. })),
        cx,
    );
    let focus = view.focus.clone();
    let drag_focus = view.focus.clone();
    div()
        .child(
            surface(face, width, cx)
                .id(ElementId::from(SharedString::from(format!("card-{id}"))))
                .cursor_pointer()
                .when(!selected, |card| {
                    card.hover(|style| {
                        style
                            .border_color(cx.theme().input)
                            .bg(Fill::Hover.on(rest, cx))
                    })
                })
                .when(selected, |card| {
                    // The light hover fill, not the sidebar's selected one:
                    // the edge carries the selection.
                    card.bg(Fill::Hover.on(rest, cx))
                        // Inside the card, so its neighbours can't clip it.
                        .shadow(selected_edge(cx))
                        .child(measure(view, id, cx))
                })
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        window.focus(&focus, cx);
                        if event.click_count() >= 2 {
                            this.app.update(cx, |app, cx| app.select(id, cx));
                        } else {
                            this.app.update(cx, |app, cx| app.set_cursor(Some(id), cx));
                        }
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                        this.open_menu(id, event.position, window, cx);
                    }),
                )
                .on_drag(dragged, move |dragged, _, window, cx| {
                    // The Board takes the keyboard, so Escape reaches it.
                    window.focus(&drag_focus, cx);
                    cx.new(|_| dragged.clone())
                }),
        )
        .into_any_element()
}

/// Records where card `id`, the selected one, is laid out in `view`: a menu
/// asked for from the keyboard opens beside it, and waits for this.
fn measure(view: &BoardView, id: WorkspaceId, cx: &Context<'_, BoardView>) -> impl IntoElement {
    let bounds = view.cursor_bounds.clone();
    let board = cx.entity().downgrade();
    canvas(
        move |area, _, cx| {
            let had = bounds.replace(Some((id, area)));
            if had.is_none_or(|(had, _)| had != id) {
                let _gone = board.update(cx, |_, cx| cx.notify());
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_full()
}

/// A compact card's pitch, in a collapsed well.
pub(super) const COMPACT_PITCH: f32 = 28.;

/// A compact card's row, inside its pitch.
const COMPACT_HEIGHT: f32 = 26.;

/// Card `id` in a collapsed well: the mark and the name on one line. It
/// clicks, opens its menu and drags as a full card does.
pub(super) fn compact(
    view: &BoardView,
    id: WorkspaceId,
    cx: &Context<'_, BoardView>,
) -> AnyElement {
    let Some(face) = face(&view.app, id, cx) else {
        return div().h(px(COMPACT_PITCH)).into_any_element();
    };
    let app = view.app.read(cx);
    let selected = app.cursor() == Some(id);
    let from = app
        .store()
        .workspace(id)
        .map(|summary| summary.column)
        .unwrap_or_default();
    let dragged = DraggedCard {
        workspace: id,
        from,
        name: face.name.clone(),
        app: view.app.clone(),
        width: super::column::card_width(view, from),
    };
    let (focus, drag_focus) = (view.focus.clone(), view.focus.clone());
    div()
        .h(px(COMPACT_PITCH))
        .child(
            h_flex()
                .id(ElementId::from(SharedString::from(format!("compact-{id}"))))
                .debug_selector(move || format!("compact-{id}"))
                .h(px(COMPACT_HEIGHT))
                .gap_2()
                .px_2()
                .rounded_md()
                .cursor_pointer()
                .text_body()
                .text_color(cx.theme().foreground)
                .when(!selected, |row| {
                    row.hover(|style| style.bg(Fill::Hover.color(cx)))
                })
                .when(selected, |row| {
                    row.relative()
                        .bg(Fill::Selected.color(cx))
                        .shadow(selected_edge(cx))
                        .child(measure(view, id, cx))
                })
                .child(mark(&face, "list-mark", cx))
                .child(div().flex_1().min_w_0().truncate().child(face.name.clone()))
                .when(face.unread, |row| {
                    row.child(ensemblr_ui::tab_strip::unread_dot(cx))
                })
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        window.focus(&focus, cx);
                        if event.click_count() >= 2 {
                            this.app.update(cx, |app, cx| app.select(id, cx));
                        } else {
                            this.app.update(cx, |app, cx| app.set_cursor(Some(id), cx));
                        }
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                        this.open_menu(id, event.position, window, cx);
                    }),
                )
                .on_drag(dragged, move |dragged, _, window, cx| {
                    window.focus(&drag_focus, cx);
                    cx.new(|_| dragged.clone())
                }),
        )
        .into_any_element()
}

/// Where a dragged card would land in a collapsed well.
pub(super) fn compact_placeholder(cx: &App) -> AnyElement {
    div()
        .h(px(COMPACT_PITCH))
        .child(
            div()
                .h(px(COMPACT_HEIGHT))
                .rounded_md()
                .border_1()
                .border_dashed()
                .border_color(cx.theme().input),
        )
        .into_any_element()
}

/// Where a dragged card would land: a dashed box of the shortest card's
/// size.
pub(super) fn placeholder(cx: &App) -> AnyElement {
    div()
        .h(px(CARD_MIN_HEIGHT))
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(cx.theme().input)
        .into_any_element()
}

/// The dragged card a snapshot draws over the placeholder, a little off
/// it, as a real drag's preview is.
pub(super) fn lifted(view: &BoardView, cx: &App) -> AnyElement {
    let Some(spot) = view.state.over else {
        return div().into_any_element();
    };
    let at = super::column::position(spot.column);
    let placed = view
        .lists
        .get(at)
        .and_then(|list| list.bounds_for_item(spot.index));
    // Off the placeholder as last laid out; before that, where the
    // shortest cards would put it.
    let (left, top) = if let Some(placed) = placed {
        let origin = view.origin.get();
        (
            f32::from(placed.left() - origin.x) + INSET + LIFT.x,
            f32::from(placed.top() - origin.y) + LIFT.y,
        )
    } else {
        let index = f32::from(u16::try_from(spot.index).unwrap_or(u16::MAX));
        (
            super::column::left_of(view, spot.column) + INSET + LIFT.x,
            super::toolbar::height(view, cx)
                + HEADER
                + index * (CARD_MIN_HEIGHT + CARD_GAP)
                + LIFT.y,
        )
    };
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .child(ghost(
            &view.app,
            spot.workspace,
            super::column::card_width(view, spot.column),
            cx,
        ))
        .into_any_element()
}

/// How far a lifted card sits off its placeholder in a snapshot: down and
/// right, so the slot's outline shows above and left of it.
const LIFT: Point<f32> = Point { x: 12., y: 24. };

impl Render for DraggedCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        ghost(&self.app, self.workspace, self.width, cx)
    }
}

/// How much of what lies under a dragged card shows through it: enough
/// for the slot's outline it is dropped into to stay in sight.
const GHOST_OPACITY: f32 = 0.88;

/// A dragged card's preview: the whole card at its width, lifted off the
/// Board with the raised shadow. GPUI draws it where the pointer grabbed
/// it, so it doesn't jump as the drag starts.
fn ghost(app: &Entity<AppState>, id: WorkspaceId, width: f32, cx: &App) -> AnyElement {
    let Some(face) = face(app, id, cx) else {
        return div().into_any_element();
    };
    let card = surface(face, width, cx)
        .w(px(width))
        .opacity(GHOST_OPACITY)
        .shadow_lg()
        .cursor_grabbing();
    ensemblr_ui::chrome::floating(card, cx).into_any_element()
}

#[cfg(test)]
mod tests {
    use ensemblr_ui::type_ramp::{BODY, SMALL};

    use ensemblr_client::{ForgeInfo, WorkspacesEvent};
    use ensemblr_core::forge::{Forge, ForgeCapabilities};
    use ensemblr_core::review::pr::PrPill;
    use gpui::{AppContext as _, TestAppContext};

    use super::{LINE_GAP, PAD_Y, face};
    use crate::model::board::CARD_MIN_HEIGHT;
    use crate::model::workspaces::testing::{project, workspace, workspace_id};
    use crate::state::app::{AppState, Feed};

    #[gpui::test]
    fn a_gitlab_workspaces_card_says_merge_request(cx: &mut TestAppContext) {
        cx.update(ensemblr_ui::theme::init);
        let app = cx.new(|_| AppState::offline());
        let mut gitlab = project(1, "ensemblr");
        gitlab.forge = Some(ForgeInfo {
            forge: Forge::Gitlab,
            host: "gitlab.com".to_owned(),
            path: "you/ensemblr".to_owned(),
            web_url: "https://gitlab.com/you/ensemblr".to_owned(),
            capabilities: ForgeCapabilities::default(),
        });
        let mut reviewed = workspace(1, 1, "Build");
        reviewed.pr = Some(PrPill::Open);
        reviewed.pr_number = Some(12);
        app.update(cx, |app, cx| {
            app.receive(
                Feed::Event(WorkspacesEvent::Resubscribed {
                    projects: vec![gitlab],
                    workspaces: vec![reviewed],
                    sessions: Vec::new(),
                    harnesses: Vec::new(),
                }),
                cx,
            );
        });

        let said = cx.read(|cx| face(&app, workspace_id(1), cx).map(|face| face.mark.1));

        assert!(said.is_some_and(|said| said.contains("!12")));
    }

    #[test]
    fn the_shortest_card_fits_its_minimum_with_nothing_to_spare() {
        // Its edges, its padding, a one-line name, the status line and the
        // Project's line, with the gaps between: no blank band in any card.
        let shortest = 2. + 2. * PAD_Y + BODY.line + 2. * SMALL.line + 2. * LINE_GAP;
        assert!(
            (shortest - CARD_MIN_HEIGHT).abs() < f32::EPSILON,
            "{shortest}"
        );
    }
}
