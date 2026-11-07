//! What a turn made or changed, under its answer: files as tiles under a
//! heading that tallies them, folded to their first row when there are
//! more, or a diff summary, each file with its +/−.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div, linear_color_stop,
    linear_gradient, px,
};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::grid::Grid;
use super::tiles::{self, GAP};
use super::{Column, frame};
use crate::focus::{Reach as _, Reachable};
use crate::parts::no_text_selection;
use crate::timeline::actions::{FileAction, FilesPress};
use crate::timeline::model::{Changes, FileDiff, FileTile, Id, TileKind};
use crate::timeline::words;
use crate::tooltip::Tipped as _;
use crate::type_ramp::TypeRamp as _;

/// `changes`, the turn `id`'s.
pub(super) fn changes(column: &Column, id: &Id, changes: &Changes, cx: &mut App) -> AnyElement {
    match changes {
        Changes::Files { tally, tiles, all } => files(column, id, (tally, tiles), *all, cx),
        Changes::Diff(files) => diff_summary(column, id, files, cx),
    }
}

/// How much of the next row a folded grid shows under its first, faded
/// out: enough to say there is more.
const PEEK: f32 = 24.;

/// The files as tiles: the pictures, then the other files, then those
/// found missing (`grid`). More than fit the first row fold to it, with a
/// sliver of the next row fading out under it and a control to show them
/// all; shown whole, the control under them folds them again, and so does
/// their heading either way.
fn files(
    column: &Column,
    id: &Id,
    (tally, files): (&SharedString, &[FileTile]),
    all: bool,
    cx: &mut App,
) -> AnyElement {
    let grid = Grid::of(files);
    let width = column.width();
    let foldable = column.actions.files.is_some() && grid.folds(width);
    let folded = foldable && !all;
    let key = id.key.clone();
    let block = no_text_selection(v_flex().id(frame::element_id("outputs", id)))
        .debug_selector(move || format!("outputs-{key}"))
        .relative()
        .gap(px(GAP))
        .pt_1()
        .child(column.width_probe())
        .child(heading(
            column,
            id,
            tally,
            (foldable, folded),
            grid.len(),
            cx,
        ));
    let block = if folded {
        // One count drives the first row and the peek under it.
        let first = grid.first_row(width);
        let row: Vec<AnyElement> = grid
            .first(first)
            .enumerate()
            .map(|(n, file)| {
                div()
                    .flex_none()
                    .max_w_full()
                    .debug_selector(move || format!("outputs-first-{n}"))
                    .child(tile(column, id, (n, file), &grid, cx))
                    .into_any_element()
            })
            .collect();
        block
            .child(h_flex().items_start().gap(px(GAP)).children(row))
            .child(peek(&grid, first, cx))
    } else {
        let mut n = 0;
        let runs: Vec<AnyElement> = grid
            .runs()
            .into_iter()
            .filter(|run| !run.is_empty())
            .map(|run| {
                let tiles: Vec<AnyElement> = run
                    .iter()
                    .map(|file| {
                        n += 1;
                        tile(column, id, (n - 1, file), &grid, cx)
                    })
                    .collect();
                h_flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(GAP))
                    .children(tiles)
                    .into_any_element()
            })
            .collect();
        block.children(runs)
    };
    block
        .when(foldable, |block| {
            block.child(control(column, id, folded, grid.len(), cx))
        })
        .into_any_element()
}

/// `file`'s tile, the `n`th the grid draws.
fn tile(
    column: &Column,
    id: &Id,
    (n, file): (usize, &FileTile),
    grid: &Grid<'_>,
    cx: &mut App,
) -> AnyElement {
    match &file.kind {
        TileKind::Picture(picture) => tiles::picture_tile(
            column,
            id,
            (n, file),
            picture.as_ref(),
            grid.picture_size,
            cx,
        ),
        TileKind::File { icon, lines } => {
            tiles::file_card(column, id, (n, file), (*icon, lines.as_ref()), cx)
        }
    }
}

/// The heading that tallies the files; one that folds them presses like
/// a line, its chevron saying which way.
fn heading(
    column: &Column,
    id: &Id,
    tally: &SharedString,
    (foldable, folded): (bool, bool),
    count: usize,
    cx: &App,
) -> AnyElement {
    if !foldable {
        return h_flex()
            .gap_2()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().muted_foreground)
            .child(tally.clone())
            .into_any_element();
    }
    let key = id.key.clone();
    let line = frame::line("outputs-heading", id, cx)
        .debug_selector(move || format!("outputs-heading-{key}"))
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .child(div().min_w_0().truncate().child(tally.clone()))
        .child(frame::icon(
            if folded {
                IconName::ChevronRight
            } else {
                IconName::ChevronDown
            },
            cx,
        ));
    presses(line, column, id, FilesPress::Heading, cx)
        .tip(tooltip(folded, count))
        .into_any_element()
}

/// The control under the grid: "Show all 106 files" while it is folded,
/// "Show fewer" once it shows whole.
fn control(column: &Column, id: &Id, folded: bool, count: usize, cx: &App) -> AnyElement {
    let key = id.key.clone();
    let (icon, label) = if folded {
        (IconName::ChevronDown, words::show_all_files(count))
    } else {
        (IconName::ChevronUp, words::SHOW_FEWER.to_owned())
    };
    let line = frame::line("outputs-toggle", id, cx)
        .debug_selector(move || format!("outputs-toggle-{key}"))
        .child(frame::icon(icon, cx))
        .child(div().min_w_0().truncate().child(label));
    presses(line, column, id, FilesPress::End, cx)
        .tip(tooltip(folded, count))
        .into_any_element()
}

/// What a fold control's tooltip says.
fn tooltip(folded: bool, count: usize) -> String {
    if folded {
        words::show_all_files(count)
    } else {
        words::FOLD_FILES.to_owned()
    }
}

/// `line`, which shows all the files or folds them on a click, Enter or
/// Space, the keyboard's ring on it while it has it.
fn presses(
    line: Stateful<Div>,
    column: &Column,
    id: &Id,
    press: FilesPress,
    cx: &App,
) -> Reachable {
    let hover = cx.theme().muted.opacity(0.5);
    let ink = cx.theme().foreground;
    let act = column.actions.files.clone();
    let id = id.clone();
    line.cursor_pointer()
        .hover(move |style| style.bg(hover).text_color(ink))
        .when_some(act, |line, act| {
            line.on_click(move |_, window, cx| act(&id, press, window, cx))
        })
        .reachable()
}

/// The sliver of the row after the first that a folded grid shows,
/// fading out into the history: the next tiles in the first row's slots,
/// as many and as wide, so the two rows share their columns.
fn peek(grid: &Grid<'_>, first: usize, cx: &App) -> AnyElement {
    let ground = cx.theme().background;
    let slots = grid.first(first).map(|file| grid.width_of(file));
    let tiles: Vec<AnyElement> = grid
        .after(first)
        .zip(slots)
        .enumerate()
        .map(|(n, (file, width))| tiles::ghost(file, width, n, cx))
        .collect();
    div()
        .debug_selector(|| "outputs-peek".to_owned())
        .relative()
        .h(px(PEEK))
        .overflow_hidden()
        .child(h_flex().items_start().gap(px(GAP)).children(tiles))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(ground.opacity(0.3), 0.),
                    linear_color_stop(ground, 1.),
                )),
        )
        .into_any_element()
}

/// The diff summary: one line per file, its path in mono and its +/−,
/// each opening its diff.
fn diff_summary(column: &Column, id: &Id, files: &[FileDiff], cx: &App) -> AnyElement {
    let (added, removed) = files
        .iter()
        .fold((0, 0), |(a, r), file| (a + file.added, r + file.removed));
    v_flex()
        .child(
            h_flex()
                .h(px(frame::LINE))
                .gap_2()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(words::files_changed(files.len()))
                .child(frame::plus_minus(added, removed, cx)),
        )
        .children(files.iter().enumerate().map(|(n, file)| {
            let line = frame::line(
                "diff-file",
                &Id::new(format!("{}-{n}", id.key), id.source),
                cx,
            )
            .child(frame::icon(
                crate::file_icon::file_at(std::path::Path::new(file.path.as_ref())),
                cx,
            ))
            .child(
                frame::mono(file.path.clone(), cx)
                    .flex_1()
                    .text_color(cx.theme().foreground),
            )
            .child(frame::plus_minus(file.added, file.removed, cx));
            match column.actions.file.clone() {
                Some(act) => {
                    let (id, path) = (id.clone(), std::path::PathBuf::from(file.path.as_ref()));
                    let hover = cx.theme().muted.opacity(0.5);
                    line.cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .on_click(move |_, window, cx| {
                            act(&id, &path, FileAction::Open, window, cx);
                        })
                        .reachable()
                        .into_any_element()
                }
                None => line.into_any_element(),
            }
        }))
        .into_any_element()
}
