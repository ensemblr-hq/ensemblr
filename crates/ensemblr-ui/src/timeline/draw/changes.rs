//! What a turn made or changed, under its answer: files as tiles under a
//! heading that tallies them, folded to their first row when there are
//! more, or a diff summary: a head with the tally and Restore, then the
//! files as a row of chips, or a line each once the user shows them all.

use std::path::{Path, PathBuf};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement, Styled as _, div, px, relative,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::grid::Grid;
use super::tiles::{self, ChipFill, GAP};
use super::{Column, frame};
use crate::composer_frame::quiet;
use crate::file_icon::FileIcon;
use crate::focus::{Reach as _, Reachable};
use crate::parts::{Dense as _, no_text_selection};
use crate::state::Fill;
use crate::timeline::actions::{FileAction, FilesPress};
use crate::timeline::model::{Changes, ChipLabel, FileDiff, FileTile, Id, TileKind, chip_labels};
use crate::timeline::words;
use crate::tooltip::{Tip, Tipped as _};
use crate::type_ramp::{SMALL, TypeRamp as _};

/// The most chips a folded diff summary shows before "N more".
const MAX_CHIPS: usize = 4;

/// How many files an opened diff summary shows before a "Show fewer" line
/// ends it, so a short list isn't followed by a control that saves nothing.
const FOLD_AFTER: usize = 8;

/// The widest an opened row's file name gets, as a share of the row: the
/// folder after it shrinks first.
const NAME_SHARE: f32 = 0.6;

/// `changes`, the turn `id`'s.
pub(super) fn changes(column: &Column, id: &Id, changes: &Changes, cx: &mut App) -> AnyElement {
    match changes {
        Changes::Files { tally, tiles, all } => files(column, id, (tally, tiles), *all, cx),
        Changes::Diff {
            files,
            all,
            restore,
        } => diff_summary(column, id, (files, *all, *restore), cx),
    }
}

/// The files as tiles: the pictures, then the other files, then those
/// found missing (`grid`). More than fit the first row fold to it, ending
/// at that whole row, and a control under it shows them all; shown whole, the control under them folds them again, and so does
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
        block.child(h_flex().items_start().gap(px(GAP)).children(row))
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
        (IconName::ChevronUp, words::SHOW_FEWER.to_string())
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
        words::FOLD_FILES.to_string()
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
    let hover = Fill::Quiet.color(cx);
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

/// The diff summary: a head with the tally and Restore, then the files as
/// one row of chips, or a line each once the user showed them all. Without
/// an app to fold them, the chips stay and nothing presses.
fn diff_summary(
    column: &Column,
    id: &Id,
    (files, all, restore): (&[FileDiff], bool, bool),
    cx: &App,
) -> AnyElement {
    let open = all && column.actions.files.is_some();
    let key = id.key.clone();
    let block = no_text_selection(v_flex().id(frame::element_id("diff", id)))
        .debug_selector(move || format!("diff-{key}"))
        .relative()
        .gap_1()
        .child(column.width_probe())
        .child(head(column, id, (files, open, restore), cx));
    if open {
        block
            .children(
                files
                    .iter()
                    .enumerate()
                    .map(|(n, file)| file_row(column, id, (n, file), cx)),
            )
            .when(files.len() > FOLD_AFTER, |block| {
                block.child(control(column, id, false, files.len(), cx))
            })
            .into_any_element()
    } else {
        block
            .child(chip_row(column, id, files, cx))
            .into_any_element()
    }
}

/// The head: the tally with the files' +/− and a chevron, one control that
/// shows all the files or folds them, and Restore at the far end, outside
/// the control's reach. Without an app to fold them, the tally is plain
/// text.
fn head(
    column: &Column,
    id: &Id,
    (files, open, restore): (&[FileDiff], bool, bool),
    cx: &App,
) -> AnyElement {
    let (added, removed) = files
        .iter()
        .fold((0, 0), |(a, r), file| (a + file.added, r + file.removed));
    let tally = div()
        .min_w_0()
        .truncate()
        .child(words::files_changed(files.len()));
    let toggle = if column.actions.files.is_some() {
        let key = id.key.clone();
        let line = frame::line("diff-heading", id, cx)
            .debug_selector(move || format!("diff-heading-{key}"))
            .flex_shrink(1.)
            .min_w_0()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .child(tally)
            .child(frame::plus_minus(added, removed, cx))
            .child(frame::icon(
                if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                },
                cx,
            ));
        presses(line, column, id, FilesPress::Heading, cx)
            .tip(tooltip(!open, files.len()))
            .into_any_element()
    } else {
        h_flex()
            .min_w_0()
            .gap_2()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().muted_foreground)
            .child(tally)
            .child(frame::plus_minus(added, removed, cx))
            .into_any_element()
    };
    h_flex()
        .h(px(frame::LINE))
        .items_center()
        .justify_between()
        .gap_2()
        .child(toggle)
        .children(restore.then(|| restore_button(column, id, cx)).flatten())
        .into_any_element()
}

/// Restore, a quiet button with its icon: muted ink at rest, the quiet fill
/// and plain ink under the pointer. It puts the files back as the turn's
/// Checkpoint had them, through the app's confirm. The button owns its
/// hover style, so the ink changes on its contents, through a hover group
/// on the wrapper. `None` without an app to ask.
fn restore_button(column: &Column, id: &Id, cx: &App) -> Option<AnyElement> {
    let act = column.actions.restore.clone()?;
    let key = id.key.clone();
    let group = SharedString::from(format!("restore-group-{key}"));
    let (muted, ink) = (cx.theme().muted_foreground, cx.theme().foreground);
    let target = id.clone();
    let content = h_flex()
        .id(frame::element_id("restore-content", id))
        .gap_1()
        .text_color(muted)
        .group_hover(group.clone(), move |style| style.text_color(ink))
        .child(Icon::new(IconName::Undo2).size(px(crate::icon_size::META)))
        .child(words::RESTORE);
    let button = quiet(
        Button::new(frame::element_id("restore", id))
            .dense()
            .child(content),
        cx,
    )
    .tip(words::RESTORE_TIP)
    .on_click(move |_, window, cx| act(&target, window, cx));
    Some(
        div()
            .group(group)
            .flex_none()
            .mr(px(-frame::INSET))
            .debug_selector(move || format!("diff-restore-{key}"))
            .child(button)
            .into_any_element(),
    )
}

/// The folded files: one row that never wraps, as many chips as fit the
/// column (one at least, [`MAX_CHIPS`] at most), then "N more" for the rest.
fn chip_row(column: &Column, id: &Id, files: &[FileDiff], cx: &App) -> AnyElement {
    let labels = chip_labels(files);
    let widths: Vec<f32> = labels.iter().map(|label| chip_width(label, cx)).collect();
    let shown = chips_that_fit(&widths, |left| more_width(left, cx), column.width());
    h_flex()
        .gap(px(GAP))
        .overflow_hidden()
        .children(
            files
                .iter()
                .zip(&labels)
                .take(shown)
                .enumerate()
                .map(|(n, (file, label))| file_chip(column, id, (n, file, label), cx)),
        )
        .when(shown < files.len(), |row| {
            row.child(more_chip(
                column,
                id,
                (files.len() - shown, files.len()),
                cx,
            ))
        })
        .into_any_element()
}

/// How many of `widths` fit one row `room` wide, with the "more" chip after
/// them (`more` gives its width for the files left) when some are left out:
/// at least one, at most [`MAX_CHIPS`]. The chips and the gaps between them
/// are measured, so the row never needs to wrap.
pub(super) fn chips_that_fit(widths: &[f32], more: impl Fn(usize) -> f32, room: f32) -> usize {
    let total = widths.len();
    (1..=total.min(MAX_CHIPS))
        .rev()
        .find(|&shown| {
            let chips = widths
                .iter()
                .take(shown)
                .fold(-GAP, |used, width| used + GAP + width);
            let tail = if shown < total {
                GAP + more(total - shown)
            } else {
                0.
            };
            chips + tail <= room
        })
        .unwrap_or_else(|| total.min(1))
}

/// How wide `label`'s chip draws: its chrome and its words, cut at the
/// name's cap.
fn chip_width(label: &ChipLabel, cx: &App) -> f32 {
    let words = label
        .prefix
        .iter()
        .chain([&label.name])
        .map(|part| text_width(part, cx))
        .sum::<f32>();
    tiles::CHIP_CHROME + words.min(tiles::CHIP_NAME)
}

/// How wide the "N more" chip draws for `left` files.
fn more_width(left: usize, cx: &App) -> f32 {
    tiles::CHIP_CHROME + text_width(&words::more_files(left), cx)
}

/// How wide `text` is on one line at the small step in the UI font: the sum
/// of its characters' advances from the text system. `App` reaches only the
/// system's per-character metrics, not its line shaper, so kerning and
/// fallback fonts are missed; the chips are fitted to the column from these,
/// which is within a pixel or two for a file name.
fn text_width(text: &str, cx: &App) -> f32 {
    let system = cx.text_system();
    let font = system.resolve_font(&gpui::font(cx.theme().font_family.clone()));
    text.chars()
        .map(|ch| f32::from(system.layout_width(font, px(SMALL.size), ch)))
        .sum()
}

/// `file`'s chip, the `n`th: its icon and name, the folders that tell it from
/// a file of the same name before the name in muted ink. A press opens its
/// diff.
fn file_chip(
    column: &Column,
    id: &Id,
    (n, file, label): (usize, &FileDiff, &ChipLabel),
    cx: &App,
) -> AnyElement {
    let key = id.key.clone();
    let chip_id = Id::new(format!("{}-{n}", id.key), id.source);
    let words = h_flex()
        .max_w(px(tiles::CHIP_NAME))
        .min_w_0()
        .children(label.prefix.clone().map(|prefix| {
            div()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().muted_foreground)
                .child(prefix)
        }))
        .child(tiles::chip_name(label.name.clone()).flex_none());
    let chip = tiles::chip(
        frame::element_id("diff-chip", &chip_id),
        ChipFill::Solid,
        Tip::code(file.path.clone()),
        [
            tiles::chip_icon(file_icon(file).into(), cx),
            words.into_any_element(),
        ],
        cx,
    )
    .debug_selector(move || format!("diff-chip-{key}-{n}"));
    opens(chip, column, id, file).into_any_element()
}

/// The chip that ends a folded row: "9 more" with a chevron, in no fill. A
/// press shows all the files, as the head does.
fn more_chip(column: &Column, id: &Id, (left, total): (usize, usize), cx: &App) -> AnyElement {
    let key = id.key.clone();
    let act = column.actions.files.clone();
    let target = id.clone();
    tiles::chip(
        frame::element_id("diff-more", id),
        ChipFill::Clear,
        Tip::from(words::show_all_files(total)),
        [
            div().child(words::more_files(left)).into_any_element(),
            tiles::chip_icon(IconName::ChevronDown.into(), cx),
        ],
        cx,
    )
    .debug_selector(move || format!("diff-more-{key}"))
    .when_some(act, |chip, act| {
        chip.on_click(move |_, window, cx| act(&target, FilesPress::Heading, window, cx))
    })
    .into_any_element()
}

/// `file`'s line when the files show whole: icon, name in mono, its folder
/// after it (which shrinks first), then +/−. A press opens its diff.
fn file_row(column: &Column, id: &Id, (n, file): (usize, &FileDiff), cx: &App) -> AnyElement {
    let key = id.key.clone();
    let row_id = Id::new(format!("{}-{n}", id.key), id.source);
    let line = frame::line("diff-file", &row_id, cx)
        .debug_selector(move || format!("diff-row-{key}-{n}"))
        .child(file_icon(file).render(px(frame::ICON)))
        .child(
            frame::mono(file.name(), cx)
                .flex_none()
                .max_w(relative(NAME_SHARE))
                .text_color(cx.theme().foreground),
        )
        .child(frame::mono(file.folder().unwrap_or_default(), cx).flex_1())
        .child(frame::plus_minus(file.added, file.removed, cx))
        .child(frame::chevron_slot());
    opens(
        line.cursor_pointer()
            .hover({
                let hover = Fill::Quiet.color(cx);
                move |style| style.bg(hover)
            })
            .reachable()
            .tip(Tip::code(file.path.clone())),
        column,
        id,
        file,
    )
    .into_any_element()
}

/// The icon of `file`'s type.
fn file_icon(file: &FileDiff) -> FileIcon {
    crate::file_icon::file_at(Path::new(file.path.as_ref()))
}

/// `element`, which opens `file`'s diff on a click, Enter or Space; plain
/// without an app to open it.
fn opens<E: StatefulInteractiveElement>(
    element: E,
    column: &Column,
    id: &Id,
    file: &FileDiff,
) -> E {
    match column.actions.file.clone() {
        Some(act) => {
            let (id, path) = (id.clone(), PathBuf::from(file.path.as_ref()));
            element.on_click(move |_, window, cx| act(&id, &path, FileAction::Open, window, cx))
        }
        None => element,
    }
}
