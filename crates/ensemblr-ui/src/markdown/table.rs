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
//! A table is never wider than the column it sits in (ADR 0135): its
//! columns wrap inside it, short ones last, and only a table whose floors
//! don't fit scrolls.

mod measure;
mod parse;

use super::path_chips::PathChips;
use crate::tooltip::Tipped as _;
use gpui::{
    AnyElement, App, Div, Entity, HitboxBehavior, MouseButton, MouseMoveEvent, Point,
    prelude::FluentBuilder as _,
};
use gpui::{
    Axis, ClipboardItem, InteractiveElement as _, IntoElement, ParentElement as _, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, linear_color_stop,
    linear_gradient, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::{ScrollableMask, Scrollbar};
use gpui_component::text::{MarkdownExtensions, MarkdownNode, TextView};
use gpui_component::{ActiveTheme as _, IconName};

use self::measure::{Measured, measure};
use crate::model::table::{
    Align, Cell, ColumnNeeds, ColumnWidths, Table, WORD_FLOOR_MAX, column_widths, edge_fade,
};
use crate::parts::Dense as _;
use crate::words::msg;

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

/// The fade at a table's right edge while it has more columns to scroll
/// to: over the last whole column's end, then the ground, solid, over a
/// column the edge cuts (`edge_fade`), so no sliver of it shows.
const EDGE_FADE: f32 = 24.;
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
}

/// The Markdown extensions that parse tables into `Table`s and draw them on
/// `surface`.
///
/// `paths` is the answer's chip plugin, if it has one: each cell draws its
/// confirmed paths as chips too, since a cell is a `TextView` of its own.
pub(super) fn extensions(surface: Surface, paths: Option<PathChips>) -> MarkdownExtensions {
    MarkdownExtensions::default()
        .block_parser(parse::table)
        .block_renderer(
            NAME,
            move |node: &MarkdownNode, window: &mut Window, cx: &mut App| {
                render(node, (surface, paths.as_ref()), window, cx)
            },
        )
}

/// What a table keeps between frames.
struct TableState {
    /// Its column, as wide as the last frame drew it: the box's outside.
    width: Option<f32>,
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
    /// leaves the table, which ends the selection (gpui-base 0.9).
    fn armed(&mut self, inside: bool, held: bool) -> bool {
        let armed = if held { self.armed && inside } else { inside };
        let changed = armed != self.armed;
        self.armed = armed;
        changed
    }
}

/// Draws the table `node` holds on `surface`, its cells' paths drawn by
/// `paths` when given.
fn render(
    node: &MarkdownNode,
    (surface, paths): (Surface, Option<&PathChips>),
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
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
        measured: None,
        scroll: ScrollHandle::default(),
        armed: false,
        copied: false,
        over_copy: false,
    });
    let needs = needs(&state, table, window, cx);
    // The first frame doesn't know the column's width yet: the columns take
    // what their cells need and the box squeezes them to fit, until the next.
    let width = state.read(cx).width.map_or_else(
        || needs.iter().map(|column| column.cell).sum(),
        |column| (column - 2. * BORDER).max(0.),
    );
    let layout = column_widths(&needs, width, WORD_FLOOR_MAX);
    let (scroll, copied, over_copy) = {
        let state = state.read(cx);
        (state.scroll.clone(), state.copied, state.over_copy)
    };
    if !layout.scrolls && scroll.offset() != Point::default() {
        // A table that fits again shows its first column.
        scroll.set_offset(Point::default());
    }
    let rows = rows(table, &layout, (state.read(cx).armed, paths), cx);
    let frame = frame(&state, &layout, rows, &scroll, key, surface, cx);
    let leaving = state.clone();
    // "Copy table" floats above the box's top right while the pointer is
    // over the table: over no cell, and taking no room between the table and
    // the paragraph before it.
    let boxed = div()
        .id(("table", key))
        .debug_selector(move || format!("table-{key}"))
        .group(GROUP)
        .relative()
        .w_full()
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
    // The column, which the box fills.
    div()
        .relative()
        .w_full()
        .child(boxed)
        .child(measure_column(&state))
        .into_any_element()
}

/// What measures the table's column for the next frame.
fn measure_column(state: &Entity<TableState>) -> impl IntoElement {
    let measuring = state.clone();
    canvas(
        move |bounds, _, cx| {
            let width = f32::from(bounds.size.width);
            measuring.update(cx, |state, cx| {
                if state.width.is_none_or(|known| (known - width).abs() > 0.5) {
                    state.width = Some(width);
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
    // The view's width: the box's inside, as the scroll measured it.
    let view = f32::from(scroll.bounds().size.width);
    // The cut column's width, solid, plus the fade before its edge.
    let fade = EDGE_FADE
        + if view > 0. {
            edge_fade(&layout.widths, f32::from(-scroll.offset().x), view, 0.)
        } else {
            0.
        };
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
                .child(Scrollbar::horizontal(scroll))
        })
        .when(more, |frame| {
            frame.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    // Clear of the scrollbar's room, so its thumb shows whole.
                    .bottom(px(SCROLLBAR_ROOM))
                    .w(px(fade))
                    // A short fade, then the ground over the rest of a cut
                    // column: the table ends on a column edge.
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(ground.opacity(0.), 0.),
                        linear_color_stop(ground, (EDGE_FADE / fade).min(1.)),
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

/// The Markdown extensions of a cell: a picture in it is its words, as in
/// the answer around the table, so none loads outside the resolver.
///
/// `paths` is the chip plugin of the answer around the table, if any, already
/// keyed to this cell. Without it the extensions are built once, since a
/// `TextView` parses again for extensions it hasn't seen; with it they follow
/// its parser revision.
fn cell_extensions(paths: Option<PathChips>) -> MarkdownExtensions {
    static CELL: std::sync::LazyLock<MarkdownExtensions> =
        std::sync::LazyLock::new(|| super::rich::guard(MarkdownExtensions::default()));
    match paths {
        Some(paths) => {
            let revision = paths.revision();
            super::rich::guard(
                MarkdownExtensions::default()
                    .plugin(paths)
                    .parser_revision(revision),
            )
        }
        None => CELL.clone(),
    }
}

/// The rows of `table`, the header first, its columns `layout` wide, the
/// cells' text selectable when they are `armed`, their paths drawn by
/// `paths` when given. `(armed, paths)` is that pair.
fn rows(
    table: &Table,
    layout: &ColumnWidths,
    (armed, paths): (bool, Option<&PathChips>),
    cx: &App,
) -> Vec<AnyElement> {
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
                            .selectable(armed)
                            .markdown_extensions(cell_extensions(
                                paths.map(|paths| paths.in_cell(row, column)),
                            ))
                            .on_link_click(super::open_address),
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
                .tip(if copied {
                    msg("ui-markdown-table-copied")
                } else {
                    msg("ui-markdown-table-copy")
                })
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(markdown.clone()));
                    state.update(cx, |state, cx| {
                        state.copied = true;
                        cx.notify();
                    });
                }),
        )
}
