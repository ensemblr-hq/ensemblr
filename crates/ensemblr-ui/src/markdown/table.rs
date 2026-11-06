//! Markdown tables in Claude's text, drawn here instead of by gpui-base
//! (ADR 0061). A table's columns share its box as
//! `model::table::column_widths` says, from what `measure` finds its words
//! and cells need. A table too wide for its box scrolls sideways inside it,
//! with a scrollbar under it.
//!
//! Every cell is a `TextView` of its own, so its text is selected and copied
//! as anywhere else, and a drag from one cell into the next carries on in
//! reading order. The cells take part in selections only while the pointer
//! rests on the table (`TableState::armed`), so a selection of the text
//! around the table never reaches them and copies the whole table in its
//! place, a line per row and a tab between cells. "Copy table", in the
//! box's corner, copies it whole as Markdown. `docs/gpui.md` has the
//! details.
//!
//! In the Task's history a table needing more width than the reading column
//! grows into the room beside it, about its middle, out to the edges the
//! history marks with `edges` (`model::table::grown_width`), before it
//! wraps; prose keeps the column.

mod measure;
mod parse;

use crate::tooltip::Tipped as _;
use std::collections::HashMap;

use gpui::{
    AnyElement, App, Div, Entity, Global, HitboxBehavior, MouseButton, MouseMoveEvent, Point,
    WindowId, prelude::FluentBuilder as _,
};
use gpui::{
    Axis, ClipboardItem, InteractiveElement as _, IntoElement, ParentElement as _, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, linear_color_stop,
    linear_gradient, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::{ScrollableMask, Scrollbar, ScrollbarMode};
use gpui_component::text::{MarkdownExtensions, MarkdownNode, TextView};
use gpui_component::{ActiveTheme as _, IconName};

use self::measure::{Measured, measure};
use crate::model::table::{
    Align, Cell, ColumnNeeds, ColumnWidths, Table, WORD_FLOOR_MAX, column_widths, grown_width,
    room_beside,
};
use crate::parts::Dense as _;

/// The name of the node a table is parsed into.
const NAME: &str = "concierge-table";
/// A cell's padding on either side, `px_2`.
const CELL_PADDING_X: f32 = 8.;
/// The line between two columns.
const DIVIDER: f32 = 1.;
/// The line around a table's box, `border_1`.
const BORDER: f32 = 1.;
/// The room under the rows of a table that scrolls, where its scrollbar
/// goes.
const SCROLLBAR_ROOM: f32 = 12.;

/// How wide the fade is at a table's right edge while it has more columns
/// to scroll to.
const EDGE_FADE: f32 = 28.;
/// The hover group of a table's box, which shows its "Copy table".
const GROUP: &str = "concierge-table";

/// What a table is drawn on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Surface {
    /// A box of its own on the theme's surface, as in the Task's history.
    Box,
    /// The surface around it, as in a pane that is its own box: the
    /// Question preview's, which is the theme's muted.
    Pane,
    /// A box of its own, as `Box`, that may grow past its column into the
    /// room the history leaves beside it: the Task's history.
    History,
}

/// The left and right edges of each window's Task history, in window
/// pixels, as its last frame drew them: how far a `Surface::History` table
/// may grow.
// shortcut: a closed window's entry stays, a few bytes each; drop it on
// close if windows ever come and go by the thousand.
#[derive(Default)]
struct HistoryEdges(HashMap<WindowId, (f32, f32)>);

impl Global for HistoryEdges {}

/// Marks its own bounds as the edges this window's history tables may grow
/// out to. Laid over the history, every frame, before its rows.
pub(super) fn edges() -> impl IntoElement {
    canvas(
        |bounds, window, cx| {
            let id = window.window_handle().window_id();
            let edges = (f32::from(bounds.left()), f32::from(bounds.right()));
            cx.default_global::<HistoryEdges>().0.insert(id, edges);
        },
        |_, (), _, _| {},
    )
    .size_full()
}

/// The Markdown extensions that parse tables into `Table`s and draw them on
/// `surface`.
pub(super) fn extensions(surface: Surface) -> MarkdownExtensions {
    MarkdownExtensions::default()
        .block_parser(parse::table)
        .block_renderer(
            NAME,
            move |node: &MarkdownNode, window: &mut Window, cx: &mut App| {
                render(node, surface, window, cx)
            },
        )
}

/// What a table keeps between frames.
struct TableState {
    /// Its column, as wide as the last frame drew it: the box's outside
    /// before it grows.
    width: Option<f32>,
    /// The room beside its column on either side it may grow into.
    room: f32,
    measured: Option<Measured>,
    scroll: ScrollHandle,
    /// Whether its cells take part in selections; see `armed`.
    armed: bool,
    /// Whether "Copy table" just copied it, until the pointer leaves.
    copied: bool,
    /// Whether the pointer is on "Copy table", which floats outside the
    /// table, so it stays while the pointer moves onto it.
    over_copy: bool,
}

impl TableState {
    /// Takes the pointer moving, `inside` the table or not, with the left
    /// button `held` or not. Returns whether the cells' part changed.
    ///
    /// The window orders selectable text by when it finished painting, and
    /// a cell finishes before the message around it, so a selection that
    /// took both would copy cells out of order. So the cells take part only
    /// while the pointer rests on the table: a drag from the text around it
    /// doesn't reach them, and copies the table whole from the message's own
    /// text, in its place. A drag that started in a cell drops them once it
    /// leaves the table.
    fn armed(&mut self, inside: bool, held: bool) -> bool {
        let armed = if held { self.armed && inside } else { inside };
        let changed = armed != self.armed;
        self.armed = armed;
        changed
    }
}

/// Draws the table `node` holds on `surface`.
fn render(node: &MarkdownNode, surface: Surface, window: &mut Window, cx: &mut App) -> AnyElement {
    let Some(table) = node.data::<Table>() else {
        return node.as_text().to_owned().into_any_element();
    };
    let columns = table.columns();
    if columns == 0 {
        return div().into_any_element();
    }
    let key = node.source_range().map_or(0, |range| range.start);
    let state = window.use_keyed_state((NAME, key), cx, |_, _| TableState {
        width: None,
        room: 0.,
        measured: None,
        scroll: ScrollHandle::default(),
        armed: false,
        copied: false,
        over_copy: false,
    });
    let needs = needs(&state, table, window, cx);
    let (column, room) = {
        let state = state.read(cx);
        (state.width, state.room)
    };
    // The first frame doesn't know the column's width yet: the columns take
    // what their cells need and the box squeezes them to fit, until the next.
    let inside = column.map(|column| (column - 2. * BORDER).max(0.));
    let width = match inside {
        Some(inside) if surface == Surface::History => grown_width(&needs, inside, room),
        Some(inside) => inside,
        None => needs.iter().map(|column| column.cell).sum(),
    };
    let grown = column
        .zip(inside)
        .map(|(column, inside)| column + (width - inside).max(0.))
        .filter(|grown| column.is_some_and(|column| *grown > column + 0.5));
    let layout = column_widths(&needs, width, WORD_FLOOR_MAX);
    let (scroll, copied, over_copy) = {
        let state = state.read(cx);
        (state.scroll.clone(), state.copied, state.over_copy)
    };
    if !layout.scrolls && scroll.offset() != Point::default() {
        // A table that fits again shows its first column.
        scroll.set_offset(Point::default());
    }
    let rows = rows(table, &layout, state.read(cx).armed, cx);
    let frame = frame(&state, &layout, rows, &scroll, key, surface, cx);
    let leaving = state.clone();
    // "Copy table" floats above the box's top right while the pointer is
    // over the table: over no cell, and taking no room between the table and
    // the paragraph before it.
    let boxed = div()
        .id(("table", key))
        .group(GROUP)
        .relative()
        .flex_none()
        .map(|boxed| match (grown, column) {
            // Grown about the column's middle, by as much on either side.
            (Some(grown), Some(column)) => boxed.w(px(grown)).ml(px((column - grown) / 2.)),
            _ => boxed.w_full(),
        })
        .on_hover(move |hovered, _, cx| {
            if !hovered {
                leaving.update(cx, |state, cx| {
                    if state.copied {
                        state.copied = false;
                        cx.notify();
                    }
                });
            }
        })
        .child(frame)
        .child(copy_table(
            &state,
            table,
            (copied, copied || over_copy),
            key,
        ));
    // The column, which never grows, so its width is the box's before it
    // does, and the room beside it.
    div()
        .relative()
        .w_full()
        .child(boxed)
        .child(measure_column(&state, surface == Surface::History))
        .into_any_element()
}

/// What measures the table's column, and when it `grows`, the room beside it
/// out to its window's history edges, for the next frame.
fn measure_column(state: &Entity<TableState>, grows: bool) -> impl IntoElement {
    let measuring = state.clone();
    canvas(
        move |bounds, window, cx| {
            let width = f32::from(bounds.size.width);
            let room = if grows {
                let id = window.window_handle().window_id();
                cx.try_global::<HistoryEdges>()
                    .and_then(|edges| edges.0.get(&id).copied())
                    .map_or(0., |edges| {
                        room_beside(f32::from(bounds.left()), f32::from(bounds.right()), edges)
                    })
            } else {
                0.
            };
            measuring.update(cx, |state, cx| {
                let moved = state.width.is_none_or(|known| (known - width).abs() > 0.5)
                    || (state.room - room).abs() > 0.5;
                if moved {
                    state.width = Some(width);
                    state.room = room;
                    cx.notify();
                }
            });
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The table's box: its rows, scrolling sideways under a scrollbar when
/// `layout` is wider than the box, and what tells the table the pointer is
/// on it.
fn frame(
    state: &Entity<TableState>,
    layout: &ColumnWidths,
    rows: Vec<AnyElement>,
    scroll: &ScrollHandle,
    key: usize,
    surface: Surface,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let tokens = theme.semantic_tokens();
    // What the frame stands on, for the fade at its edge.
    let ground = if surface == Surface::Pane {
        theme.background
    } else {
        tokens.colors.surface
    };
    // More columns to the right: the scrollbar may sit below the part of a
    // tall table in view, so the edge says so too.
    let more = layout.scrolls && -scroll.offset().x < scroll.max_offset().x - px(1.);
    let track = div()
        .flex()
        .flex_col()
        .map(|track| {
            if layout.scrolls {
                track.w(px(layout.total())).pb(px(SCROLLBAR_ROOM))
            } else {
                track.w_full()
            }
        })
        .children(rows);
    let hovering = state.clone();
    div()
        .relative()
        .w_full()
        .rounded(tokens.radius.md)
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
        .when(surface != Surface::Pane, |frame| {
            frame.bg(tokens.colors.surface)
        })
        .child(
            div()
                .id(("table-scroll", key))
                .w_full()
                .overflow_hidden()
                .track_scroll(scroll)
                .child(track),
        )
        .child(
            canvas(
                move |bounds, window, _| {
                    (window.insert_hitbox(bounds, HitboxBehavior::Normal), hovering)
                },
                |_, (hitbox, state), window, _| {
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase.capture() {
                            let inside = hitbox.is_hovered(window);
                            let held = event.pressed_button == Some(MouseButton::Left);
                            state.update(cx, |state, cx| {
                                if state.armed(inside, held) {
                                    cx.notify();
                                }
                            });
                        }
                    });
                },
            )
            // Over the rows, not after them where an absolute element
            // without offsets goes.
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .when(layout.scrolls, |frame| {
            frame
                // The mask takes a sideways swipe and Shift+wheel before the
                // history around the table can, and leaves it a plain wheel.
                .child(ScrollableMask::new(Axis::Horizontal, scroll).id(("table-mask", key)))
                .child(Scrollbar::horizontal(scroll).mode(ScrollbarMode::Always))
        })
        .when(more, |frame| {
            frame.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .h_full()
                    .w(px(EDGE_FADE))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(ground.opacity(0.), 0.),
                        linear_color_stop(ground, 1.),
                    )),
            )
        })
}

/// `table`'s needs, measured again only when the table or its style changed.
fn needs(
    state: &Entity<TableState>,
    table: &Table,
    window: &Window,
    cx: &mut App,
) -> Vec<ColumnNeeds> {
    let style = window.text_style();
    let rem_size = window.rem_size();
    if let Some(measured) = &state.read(cx).measured
        && measured.holds(table, &style, rem_size)
    {
        return measured.needs.clone();
    }
    let measured = measure(table, window, cx);
    let needs = measured.needs.clone();
    state.update(cx, |state, _| state.measured = Some(measured));
    needs
}

/// The rows of `table`, the header first, its columns `layout` wide, the
/// cells' text selectable when they are `armed`.
fn rows(table: &Table, layout: &ColumnWidths, armed: bool, cx: &App) -> Vec<AnyElement> {
    let theme = cx.theme();
    let columns = layout.widths.len();
    let count = table.rows.len();
    table
        .rows
        .iter()
        .enumerate()
        .map(|(row, cells)| {
            let cells = layout.widths.iter().enumerate().map(|(column, &width)| {
                let markdown = cells.get(column).map(Cell::markdown).unwrap_or_default();
                let align = table.align.get(column).copied().unwrap_or_default();
                div()
                    .map(|cell| {
                        if layout.scrolls {
                            cell.w(px(width)).flex_none()
                        } else {
                            // Fills the box: by the fraction of a pixel the
                            // columns are rounded by once its width is known,
                            // and by whatever it takes before.
                            cell.flex_basis(px(width))
                                .flex_grow(1.)
                                .flex_shrink(1.)
                                .min_w_0()
                        }
                    })
                    .px(px(CELL_PADDING_X))
                    .py_1()
                    .overflow_hidden()
                    .when(column + 1 < columns, |cell| {
                        cell.border_r_1().border_color(theme.border)
                    })
                    .when(align == Align::Center, gpui::Styled::text_center)
                    .when(align == Align::Right, gpui::Styled::text_right)
                    .child(
                        TextView::markdown(("table-cell", row * columns + column), markdown)
                            .selectable(armed),
                    )
            });
            div()
                .flex()
                .flex_row()
                .w_full()
                .when(row + 1 < count, |line| {
                    line.border_b_1().border_color(theme.border)
                })
                .when(row == 0, |line| {
                    line.bg(theme.table_head)
                        .text_color(theme.table_head_foreground)
                })
                .children(cells)
                .into_any_element()
        })
        .collect()
}

/// "Copy table", floating just above the table's box at its right while the
/// pointer is over the table: copies the table as Markdown, built from its
/// cells, so that a table in a quote or a list copies without them.
fn copy_table(
    state: &Entity<TableState>,
    table: &Table,
    (copied, shown): (bool, bool),
    key: usize,
) -> impl IntoElement {
    let markdown = table.markdown.clone();
    let state = state.clone();
    let hovered = state.clone();
    div()
        .id(("copy-table-corner", key))
        .absolute()
        .bottom(gpui::relative(1.))
        .right_0()
        .on_hover(move |over, _, cx| {
            let over = *over;
            hovered.update(cx, |state, cx| {
                if state.over_copy != over {
                    state.over_copy = over;
                    cx.notify();
                }
            });
        })
        .when(!shown, |corner| {
            corner.invisible().group_hover(GROUP, gpui::Styled::visible)
        })
        .child(
            Button::new(("copy-table", key))
                .ghost()
                .dense()
                .icon(if copied {
                    IconName::Check
                } else {
                    IconName::Copy
                })
                .tip(if copied { "Copied" } else { "Copy table" })
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(markdown.clone()));
                    state.update(cx, |state, cx| {
                        state.copied = true;
                        cx.notify();
                    });
                }),
        )
}
