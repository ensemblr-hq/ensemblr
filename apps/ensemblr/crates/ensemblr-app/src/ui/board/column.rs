//! The Board's five wells: sunken, `radius.lg`, 12 apart, full height, each
//! a drop target. An expanded one lists its cards in a `list`, each card as
//! tall as its content; a collapsed one, 132 wide, lists its cards compactly, a
//! mark and a name on a 28 px pitch, under a header whose chevron says a
//! click opens it, and still takes a drop. An empty expanded one says so
//! in muted text, no frame, so it never reads as a button.

use ensemblr_core::BoardColumn;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, DragMoveEvent, ElementId, FontWeight, InteractiveElement as _,
    IntoElement, ListState, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, UniformListScrollHandle, div, linear_color_stop, linear_gradient, list, px,
    uniform_list,
};
use gpui_component::scroll::Scrollbar;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::BoardView;
use super::issue::DraggedIssue;
use super::{card, issue};
use crate::model::board::{
    CARD_GAP, COLLAPSED, COLUMNS, CardRef, Column, EXPANDED_MIN, GAP, PADDING, Page, RAIL,
    content_width, drop_index, expanded, expanded_width, is_expanded,
};
use crate::state::board::DraggedCard;
use crate::strings::board as words;

/// A well's header.
pub(super) const HEADER: f32 = 36.;

/// Inside a well, around its cards.
pub(super) const INSET: f32 = 8.;

/// An empty well's dashed box.
const EMPTY_HEIGHT: f32 = 38.;

/// The page a Board too narrow for its five wells shows, or `None`.
pub(super) fn paged(view: &BoardView) -> Option<Page> {
    crate::model::board::page(view.width.get(), view.first)
}

/// How wide each well is: `None` collapsed.
pub(super) fn widths(view: &BoardView) -> [Option<f32>; 5] {
    let inner = view.width.get();
    let base = expanded(inner);
    let opened_extra = view.opened.is_some_and(|column| !is_expanded(column, base));
    let width = expanded_width(inner, base + u8::from(opened_extra));
    COLUMNS.map(|kind| (is_expanded(kind, base) || view.opened == Some(kind)).then_some(width))
}

/// How wide a card in `column`'s well is: the well inside its insets, or,
/// for a collapsed well, the narrowest an expanded one gets.
pub(super) fn card_width(view: &BoardView, column: BoardColumn) -> f32 {
    let well = paged(view).map_or_else(
        || widths(view)[position(column)].unwrap_or(EXPANDED_MIN),
        |page| page.width,
    );
    well - 2. * INSET
}

/// `column`'s place among the five.
pub(super) fn position(column: BoardColumn) -> usize {
    COLUMNS.iter().position(|kind| *kind == column).unwrap_or(0)
}

/// Where `column`'s well starts, from the Board's left edge.
pub(super) fn left_of(view: &BoardView, column: BoardColumn) -> f32 {
    COLUMNS
        .iter()
        .zip(widths(view))
        .take_while(|(kind, _)| **kind != column)
        .map(|(_, width)| width.unwrap_or(COLLAPSED) + GAP)
        .sum::<f32>()
        + PADDING
}

/// How wide the fade is at an edge the wells run past.
const EDGE_FADE: f32 = 48.;

/// Whether the wells run past the Board's edges: more to the left, more to
/// the right.
pub(super) fn overflow(view: &BoardView) -> (bool, bool) {
    if let Some(page) = paged(view) {
        let (left, right) = page.hidden();
        return (left > 0, right > 0);
    }
    if content_width(&widths(view)) <= view.width.get() + 0.5 {
        return (false, false);
    }
    let scroll = &view.columns_scroll;
    let start = -scroll.offset().x;
    let max = scroll.max_offset().x;
    // Before the first layout the handle knows no end: the right runs on.
    let right = max <= px(0.) || start < max - px(1.);
    (start > px(1.), right)
}

/// The five wells, side by side, scrolling sideways when even three
/// expanded ones don't fit; a fade at each edge they run past, and a
/// scrollbar under them, says so.
pub(super) fn columns(view: &BoardView, cx: &Context<'_, BoardView>) -> AnyElement {
    if let Some(page) = paged(view) {
        return paged_columns(view, page, cx);
    }
    let widths = widths(view);
    let (left, right) = overflow(view);
    let ground = cx.theme().background;
    let fade = |toward_right: bool| {
        let (from, to) = if toward_right {
            (ground.opacity(0.), ground)
        } else {
            (ground, ground.opacity(0.))
        };
        div()
            .absolute()
            .top_0()
            .bottom(px(PADDING))
            .w(px(EDGE_FADE))
            .map(|edge| {
                if toward_right {
                    edge.right_0()
                } else {
                    edge.left_0()
                }
            })
            .bg(linear_gradient(
                90.,
                linear_color_stop(from, 0.),
                linear_color_stop(to, 1.),
            ))
    };
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(
            h_flex()
                .id("board-columns")
                .size_full()
                .items_start()
                .gap(px(GAP))
                .px(px(PADDING))
                .pb(px(PADDING))
                .overflow_x_scroll()
                .track_scroll(&view.columns_scroll)
                .children(
                    view.columns
                        .iter()
                        .zip(view.scrolls.iter().zip(&view.lists))
                        .zip(widths)
                        .map(|((column, handles), width)| well(view, column, handles, width, cx)),
                ),
        )
        .when(left, |area| area.child(fade(false)))
        .when(right, |area| area.child(fade(true)))
        .when(left || right, |area| {
            area.child(Scrollbar::horizontal(&view.columns_scroll).id("board-columns-bar"))
        })
        .into_any_element()
}

/// A paged Board: whole wells only, and a rail at each edge with columns
/// past it, so no well is ever cut through its cards.
fn paged_columns(view: &BoardView, page: Page, cx: &Context<'_, BoardView>) -> AnyElement {
    let (left, right) = page.hidden();
    let wells = view
        .columns
        .iter()
        .zip(view.scrolls.iter().zip(&view.lists))
        .enumerate()
        .filter(|(at, _)| page.shows(*at))
        .map(|(_, (column, handles))| well(view, column, handles, Some(page.width), cx));
    let row = h_flex()
        .id("board-columns")
        .flex_1()
        .min_h_0()
        .items_start()
        .gap(px(GAP))
        .px(px(PADDING))
        .pb(px(PADDING))
        .when(left > 0, |row| {
            row.child(rail(
                &COLUMNS[..page.first],
                page.first.saturating_sub(page.count),
                false,
                cx,
            ))
        })
        .children(wells)
        .when(right > 0, |row| {
            row.child(rail(
                &COLUMNS[page.first + page.count..],
                page.first + page.count,
                true,
                cx,
            ))
        });
    v_flex()
        .flex_1()
        .min_h_0()
        .child(super::selector::selector(view, page, cx))
        .child(row)
        .into_any_element()
}

/// A paged Board's edge: a sunken strip as tall as the wells, with a
/// chevron and how many columns lie past it; a click shows them.
fn rail(
    past: &[BoardColumn],
    first: usize,
    toward_right: bool,
    cx: &Context<'_, BoardView>,
) -> impl IntoElement {
    let names: Vec<&str> = past.iter().map(|kind| words::column(*kind)).collect();
    let chevron = if toward_right {
        IconName::ChevronRight
    } else {
        IconName::ChevronLeft
    };
    v_flex()
        .id(if toward_right {
            "board-rail-right"
        } else {
            "board-rail-left"
        })
        .flex_none()
        .w(px(RAIL))
        .h_full()
        .items_center()
        .gap_1()
        .rounded(cx.theme().radius_lg)
        .bg(cx.theme().muted)
        .cursor_pointer()
        .hover(|style| style.bg(Fill::Hover.color(cx)))
        .active(|style| style.bg(Fill::Pressed.color(cx)))
        .tip(words::more_columns_tip(&names))
        .on_click(cx.listener(move |this, _, _, cx| this.show_page(first, cx)))
        .child(
            div()
                .flex_none()
                .h(px(HEADER))
                .flex()
                .items_center()
                .child(Icon::new(chevron).small().text_color(cx.theme().foreground)),
        )
        .child(
            div()
                .text_small()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ensemblr_ui::ink::meta(cx))
                .child(words::more_columns(past.len())),
        )
}

/// One well: expanded at `width`, or collapsed.
fn well(
    view: &BoardView,
    column: &Column,
    (scroll, cards): (&UniformListScrollHandle, &ListState),
    width: Option<f32>,
    cx: &Context<'_, BoardView>,
) -> AnyElement {
    let kind = column.kind;
    let shown = view.state.shown(&view.columns, kind);
    let count = column.cards.len();
    let collapsed = width.is_none();
    let id = ElementId::from(SharedString::from(format!("well-{kind:?}")));
    let tracked = scroll.clone();
    let measured = cards.clone();
    // Concierge's Task list's drop: the hover fill.
    let drop_target = Fill::Hover.color(cx);
    v_flex()
        .id(id)
        .flex_none()
        .w(px(width.unwrap_or(COLLAPSED)))
        .h_full()
        .rounded(cx.theme().radius_lg)
        .bg(cx.theme().muted)
        .drag_over::<DraggedCard>(move |style, _, _, _| style.bg(drop_target))
        // An issue already waits in the Backlog: only the other wells take one.
        .when(kind != BoardColumn::Backlog, |well| {
            well.drag_over::<DraggedIssue>(move |style, _, _, _| style.bg(drop_target))
        })
        .on_drag_move(
            cx.listener(move |this, event: &DragMoveEvent<DraggedCard>, _, cx| {
                if !event.bounds.contains(&event.event.position) {
                    return;
                }
                let dragged = event.drag(cx).workspace;
                let y = f32::from(event.event.position.y);
                let shown = this.state.shown(&this.columns, kind);
                let index = if collapsed {
                    others(&shown, dragged).count()
                } else {
                    let first = measured.logical_scroll_top().item_ix;
                    let middles = others(&shown, dragged)
                        .map(|at| match measured.bounds_for_item(at) {
                            _ if at < first => f32::NEG_INFINITY,
                            Some(bounds) => f32::from(bounds.center().y),
                            None => f32::INFINITY,
                        })
                        .collect::<Vec<_>>();
                    drop_index(y, &middles)
                };
                this.drag_over(dragged, kind, index, cx);
            }),
        )
        .on_drop(cx.listener(|this, _: &DraggedCard, window, cx| this.dropped(window, cx)))
        .on_drop(cx.listener(move |this, issue: &DraggedIssue, window, cx| {
            this.drop_issue(issue.key.clone(), kind, window, cx);
        }))
        .child(header(
            kind,
            count,
            collapsed,
            view.opened == Some(kind),
            cx,
        ))
        .map(|well| {
            if collapsed {
                return well.child(compact_list(kind, shown.len(), &tracked, cx));
            }
            if shown.is_empty() {
                // With a filter or a facet, an empty well says nothing matched.
                let filtered = !view.filter_text.trim().is_empty() || view.facet.is_some();
                let says = if filtered {
                    words::NO_MATCHES
                } else if kind == BoardColumn::Backlog
                    && view.app.read(cx).trackers.backlog.freshness().is_empty()
                {
                    crate::strings::integrations::trackers::NO_TRACKERS
                } else {
                    words::empty(kind)
                };
                return well.child(empty(says, cx));
            }
            let total = shown.len();
            sync_count(cards, total);
            let board = cx.entity().downgrade();
            let list = list(cards.clone(), move |index, _, cx| {
                board
                    .update(cx, |this, cx| {
                        let shown = this.state.shown(&this.columns, kind);
                        let card = match shown.get(index).copied() {
                            Some(Some(CardRef::Workspace(id))) => card::card(this, id, cx),
                            Some(Some(CardRef::Issue(index))) => issue::card(this, index, cx),
                            Some(None) => card::placeholder(cx),
                            None => div().into_any_element(),
                        };
                        // The inset sits on each card: a `list` lays its items
                        // out across its whole width, past its own padding.
                        div()
                            .px(px(INSET))
                            .pb(px(CARD_GAP))
                            .child(card)
                            .into_any_element()
                    })
                    .unwrap_or_else(|_| div().into_any_element())
            })
            .flex_1();
            well.child(list)
        })
        .into_any_element()
}

/// The places in `shown` of the cards other than `dragged` and the
/// placeholder: where a drop can land between.
fn others(
    shown: &[Option<CardRef>],
    dragged: ensemblr_core::WorkspaceId,
) -> impl Iterator<Item = usize> + '_ {
    shown
        .iter()
        .enumerate()
        .filter(move |(_, card)| card.is_some_and(|card| card != CardRef::Workspace(dragged)))
        .map(|(at, _)| at)
}

/// Grows or shrinks `cards` to `total` at its end, so the list keeps its
/// scroll and the heights it measured.
fn sync_count(cards: &ListState, total: usize) {
    let had = cards.item_count();
    if total > had {
        cards.splice(had..had, total - had);
    } else if total < had {
        cards.splice(total..had, 0);
    }
}

/// A collapsed well's cards, compact and virtualized.
fn compact_list(
    kind: BoardColumn,
    total: usize,
    scroll: &UniformListScrollHandle,
    cx: &Context<'_, BoardView>,
) -> impl IntoElement {
    uniform_list(
        ElementId::from(SharedString::from(format!("compact-{kind:?}"))),
        total,
        cx.processor(
            move |this: &mut BoardView, range: std::ops::Range<usize>, _, cx| {
                let shown = this.state.shown(&this.columns, kind);
                range
                    .filter_map(|index| shown.get(index).copied())
                    .map(|card| match card {
                        Some(CardRef::Workspace(id)) => card::compact(this, id, cx),
                        Some(CardRef::Issue(index)) => issue::compact(this, index, cx),
                        None => card::compact_placeholder(cx),
                    })
                    .collect::<Vec<_>>()
            },
        ),
    )
    .track_scroll(scroll)
    .flex_1()
    .px(px(INSET / 2.))
}

/// A well's header: its name and count, and on one that a click opens or
/// closes, a chevron saying which way.
fn header(
    kind: BoardColumn,
    count: usize,
    collapsed: bool,
    opened: bool,
    cx: &Context<'_, BoardView>,
) -> impl IntoElement {
    let chevron = if collapsed {
        Some(IconName::ChevronRight)
    } else if opened {
        Some(IconName::ChevronLeft)
    } else {
        None
    };
    h_flex()
        .id(ElementId::from(SharedString::from(format!(
            "well-head-{kind:?}"
        ))))
        .flex_none()
        .h(px(HEADER))
        .gap_2()
        .px_3()
        .text_body()
        .text_color(cx.theme().foreground)
        // A header a click opens or closes says so under the pointer.
        .when(chevron.is_some(), |head| {
            head.rounded_md()
                .cursor_pointer()
                .hover(|style| style.bg(Fill::Quiet.color(cx)))
                .active(|style| style.bg(Fill::QuietPressed.color(cx)))
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            if collapsed || this.opened == Some(kind) {
                this.toggle_opened(kind, cx);
            }
        }))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(words::column(kind)),
        )
        .child(
            div()
                .flex_none()
                .text_small()
                .text_color(ensemblr_ui::ink::meta(cx))
                .child(count.to_string()),
        )
        .when_some(chevron, |head, chevron| {
            head.child(div().flex_1()).child(
                Icon::new(chevron)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
        })
}

/// An empty well's words in a dashed box, wrapped inside it: the box grows
/// with a longer sentence rather than letting it run past the well.
fn empty(says: &'static str, cx: &Context<'_, BoardView>) -> impl IntoElement {
    div().px(px(INSET)).child(
        div()
            .min_h(px(EMPTY_HEIGHT))
            .px_3()
            .py_2()
            .flex()
            .items_center()
            .justify_center()
            .text_center()
            .whitespace_normal()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            // A width of its own, so the words wrap inside the box.
            .child(div().w_full().min_w_0().child(says)),
    )
}
