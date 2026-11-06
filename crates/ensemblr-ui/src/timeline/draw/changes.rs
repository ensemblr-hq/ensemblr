//! What a turn made or changed, under its answer: files as tiles under a
//! heading that tallies them, or a diff summary, each file with its +/−.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::tiles::{self, GAP};
use super::{Column, frame};
use crate::focus::Reach as _;
use crate::parts::no_text_selection;
use crate::timeline::actions::FileAction;
use crate::timeline::model::{Changes, FileDiff, FileTile, Id, TileKind};
use crate::type_ramp::TypeRamp as _;

/// `changes`, the turn `id`'s.
pub(super) fn changes(column: &Column, id: &Id, changes: &Changes, cx: &mut App) -> AnyElement {
    match changes {
        Changes::Files { tally, tiles } => files(column, id, tally, tiles, cx),
        Changes::Diff(files) => diff_summary(column, id, files, cx),
    }
}

/// The files as tiles: the pictures first, then every other file as a card.
fn files(
    column: &Column,
    id: &Id,
    tally: &SharedString,
    files: &[FileTile],
    cx: &mut App,
) -> AnyElement {
    let (pictures, others): (Vec<&FileTile>, Vec<&FileTile>) =
        files.iter().partition(|file| tiles::is_picture(file));
    let size = tiles::tile_size(pictures.len());
    let picture_tiles: Vec<AnyElement> = pictures
        .iter()
        .enumerate()
        .map(|(n, file)| {
            let picture = tiles::picture_of(file).cloned();
            tiles::picture_tile(column, id, (n, file), picture.as_ref(), size, cx)
        })
        .collect();
    let cards: Vec<AnyElement> = others
        .iter()
        .enumerate()
        .map(|(n, file)| match &file.kind {
            TileKind::File { icon, lines } => {
                tiles::file_card(column, id, (n, file), (*icon, lines.as_ref()), cx)
            }
            TileKind::Picture(_) => div().into_any_element(),
        })
        .collect();
    no_text_selection(v_flex().id(frame::element_id("outputs", id)))
        .gap(px(GAP))
        .pt_1()
        .child(
            h_flex()
                .gap_2()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(tally.clone()),
        )
        .when(!picture_tiles.is_empty(), |block| {
            block.child(h_flex().flex_wrap().gap(px(GAP)).children(picture_tiles))
        })
        .when(!cards.is_empty(), |block| {
            block.child(
                h_flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(GAP))
                    .children(cards),
            )
        })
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
                .child(crate::timeline::words::files_changed(files.len()))
                .child(frame::plus_minus(added, removed, cx)),
        )
        .children(files.iter().enumerate().map(|(n, file)| {
            let line = frame::line(
                "diff-file",
                &Id::new(format!("{}-{n}", id.key), id.source),
                cx,
            )
            .child(frame::icon(IconName::FileText, cx))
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
