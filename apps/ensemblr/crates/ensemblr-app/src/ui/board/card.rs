//! A Board card, 120 px on a 128 px pitch: the mark and the name on up to
//! two lines, the agent's last line on up to two, then the Project and the
//! change stats.
//! A card that needs the user wears the accent's soft edge and tint;
//! nothing else changes a card's frame. The selection adds the shared selected fill and a
//! neutral inset edge, so blue keeps meaning "needs you".

use ensemblr_core::WorkspaceId;
use ensemblr_core::activity::Mark;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, BoxShadow, Context, ElementId, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Point, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::BoardView;
use super::column::{HEADER, INSET};
use crate::model::board::{CARD_HEIGHT, PITCH};
use crate::model::status::{self, Tone, Weight};
use crate::model::workspace_mark::WorkspaceMark;
use crate::state::board::DraggedCard;
use crate::ui::status_mark::{color, workspace_status_mark};

/// The selected card's inset edge: the ink at this strength.
const SELECTED_EDGE: f32 = 0.55;

/// How strongly a card that needs the user takes the accent's tint.
const NEEDS_TINT: f32 = 0.06;

/// A card's padding above and below, and between its lines.
const PAD_Y: f32 = 8.;
const LINE_GAP: f32 = 4.;

/// Where the name starts, past the mark.
const NAME_INDENT: f32 = 12. + 8.;

/// The selected card's edge, inside it so its neighbours can't clip it.
/// Neutral: blue stays for a card that needs the user.
pub(super) fn selected_edge(cx: &App) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: cx.theme().foreground.opacity(SELECTED_EDGE),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: true,
    }]
}

/// What a card shows, read from the store.
struct Face {
    id: WorkspaceId,
    name: SharedString,
    mark: (WorkspaceMark, SharedString),
    unread: bool,
    second: gpui::Div,
    /// The second line is the agent's words, not the branch's name.
    said: bool,
    project: SharedString,
    stats: Option<gpui::Div>,
}

fn face(view: &BoardView, id: WorkspaceId, cx: &App) -> Option<Face> {
    let store = view.app.read(cx).store();
    let summary = store.workspace(id)?;
    Some(Face {
        id,
        name: summary.name.as_str().to_owned().into(),
        mark: crate::ui::status_mark::of_workspace(summary),
        unread: summary.activity.unread,
        second: crate::ui::sync::second_line(view.app.read(cx), summary, cx),
        said: summary.activity.last_line.is_some(),
        project: store
            .project(summary.project)
            .map(|project| project.name.as_str().to_owned())
            .unwrap_or_default()
            .into(),
        stats: crate::ui::review::parts::change_stats(summary.changes.as_ref(), cx),
    })
}

/// A card's surface: the name on up to two lines, then the agent's last
/// line, inside a fixed frame so the list keeps one pitch. The name starts
/// at the same inset on every card and the Project's line sits at the
/// foot, so names and feet line up across the columns.
fn surface(face: Face, cx: &App) -> gpui::Div {
    let needs = matches!(face.mark.0, WorkspaceMark::Agent(Mark::NeedsYou { .. }));
    let weight = match status::weight(face.unread) {
        Weight::Read => FontWeight::MEDIUM,
        Weight::Unread => FontWeight::SEMIBOLD,
    };
    v_flex()
        .h(px(CARD_HEIGHT))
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
                .child(div().pt(px(4.)).child(workspace_status_mark(
                    format!("card-mark-{}", face.id),
                    face.mark.clone(),
                    cx,
                )))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .line_clamp(2)
                        .text_ellipsis()
                        .text_body()
                        .font_weight(weight)
                        .child(face.name.clone()),
                ),
        )
        // The agent's last line may take two lines (what it ran or why it
        // failed is the part a cut hides); a branch's name stays on one.
        .child(if face.said {
            face.second
                .pl(px(NAME_INDENT))
                .whitespace_normal()
                .line_clamp(2)
                .text_ellipsis()
        } else {
            face.second.pl(px(NAME_INDENT))
        })
        .child(
            h_flex()
                .mt_auto()
                .pl(px(NAME_INDENT))
                .gap_2()
                .justify_between()
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .child(div().min_w_0().truncate().child(face.project.clone()))
                .children(face.stats),
        )
}

/// A card's own fill: the page, or a faint tint of the accent when it
/// needs the user.
fn card_fill(needs: bool, cx: &App) -> gpui::Hsla {
    if needs {
        cx.theme()
            .background
            .blend(color(Tone::Needs, cx).opacity(NEEDS_TINT))
    } else {
        cx.theme().background
    }
}

/// Card `id` in its list: a click selects it, a double click opens it, a
/// right click opens its menu, and it drags to another place.
pub(super) fn card(view: &BoardView, id: WorkspaceId, cx: &Context<'_, BoardView>) -> AnyElement {
    let Some(face) = face(view, id, cx) else {
        return div().h(px(PITCH)).into_any_element();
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
    };
    let rest = card_fill(
        matches!(face.mark.0, WorkspaceMark::Agent(Mark::NeedsYou { .. })),
        cx,
    );
    let bounds = view.cursor_bounds.clone();
    let board = cx.entity().downgrade();
    let focus = view.focus.clone();
    let drag_focus = view.focus.clone();
    div()
        .h(px(PITCH))
        .child(
            surface(face, cx)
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
                    card.bg(Fill::Selected.on(cx.theme().background, cx))
                        // Inside the card, so its neighbours can't clip it.
                        .shadow(selected_edge(cx))
                        .child(
                            canvas(
                                move |area, _, cx| {
                                    // A menu asked for from the keyboard waits for this.
                                    if bounds.replace(Some(area)).is_none() {
                                        let _gone = board.update(cx, |_, cx| cx.notify());
                                    }
                                },
                                |_, (), _, _| {},
                            )
                            .absolute()
                            .size_full(),
                        )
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
    let Some(face) = face(view, id, cx) else {
        return div().h(px(COMPACT_PITCH)).into_any_element();
    };
    let app = view.app.read(cx);
    let selected = app.cursor() == Some(id);
    let from = app
        .store()
        .workspace(id)
        .map(|summary| summary.column)
        .unwrap_or_default();
    let weight = match status::weight(face.unread) {
        Weight::Read => FontWeight::NORMAL,
        Weight::Unread => FontWeight::SEMIBOLD,
    };
    let dragged = DraggedCard {
        workspace: id,
        from,
        name: face.name.clone(),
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
                    row.bg(Fill::Selected.color(cx)).shadow(selected_edge(cx))
                })
                .child(workspace_status_mark(
                    format!("list-mark-{}", face.id),
                    face.mark.clone(),
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(weight)
                        .child(face.name.clone()),
                )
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

/// Where a dragged card would land: a dashed box of a card's size.
pub(super) fn placeholder(cx: &App) -> AnyElement {
    div()
        .h(px(PITCH))
        .child(
            div()
                .h(px(CARD_HEIGHT))
                .rounded_lg()
                .border_1()
                .border_dashed()
                .border_color(cx.theme().input),
        )
        .into_any_element()
}

/// The drag's chip a snapshot draws over the placeholder, a little off
/// it, as a real drag's preview is.
pub(super) fn lifted(view: &BoardView, cx: &App) -> AnyElement {
    let Some(spot) = view.state.over else {
        return div().into_any_element();
    };
    let Some(summary) = view.app.read(cx).store().workspace(spot.workspace) else {
        return div().into_any_element();
    };
    let name = SharedString::from(summary.name.as_str().to_owned());
    let index = f32::from(u16::try_from(spot.index).unwrap_or(u16::MAX));
    let left = super::column::left_of(view, spot.column) + INSET + LIFT.x;
    let top = super::toolbar::height(view, cx) + HEADER + index * PITCH + LIFT.y;
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .child(chip(name, cx))
        .into_any_element()
}

/// How far a lifted card sits off its placeholder.
const LIFT: Point<f32> = Point { x: 18., y: 14. };

/// A lifted card's width.
const LIFTED_WIDTH: f32 = 240.;

impl Render for DraggedCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        chip(self.name.clone(), cx)
    }
}

/// A dragged card's preview: its name on a lifted chip.
fn chip(name: SharedString, cx: &App) -> gpui::Div {
    div()
        .w(px(LIFTED_WIDTH))
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        // Drawn at the window's root, so it inherits no ink.
        .text_color(cx.theme().foreground)
        .shadow_lg()
        .truncate()
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .child(name)
}

#[cfg(test)]
mod tests {
    use ensemblr_ui::type_ramp::{BODY, SMALL};

    use super::{LINE_GAP, PAD_Y};
    use crate::model::board::CARD_HEIGHT;

    #[test]
    fn the_fullest_card_fits_its_height_with_nothing_to_spare() {
        // Its edges, its padding, a two-line name, a two-line agent's line
        // and the Project's line, with the gaps between.
        let fullest =
            2. + 2. * PAD_Y + 2. * BODY.line + 2. * SMALL.line + SMALL.line + 2. * LINE_GAP;
        assert!((fullest - CARD_HEIGHT).abs() < f32::EPSILON, "{fullest}");
    }
}
