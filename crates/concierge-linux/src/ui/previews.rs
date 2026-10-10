//! Previews of files in the Task's history: each turn's Outputs as picture
//! tiles and file cards, and the pictures the user sent as thumbnails. Every
//! one opens its file in the app the desktop picks.
//!
//! A picture's tile has a fixed size, read or not. A text file's card keeps
//! room for its first lines until it's read; the Task view measures a
//! turn's Outputs again whenever a preview arrives.

use std::path::Path;

use concierge_core::OutputChange;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, SharedString, Styled as _, StyledImage as _, div, img, px,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use crate::model::previews::{Found, PreviewKind, SNIPPET_LINES, file_line};
use crate::model::rows::{OutputFile, tally};
use crate::state::previews::{Content, Preview, Previews};
use crate::ui::parts::{file_icon, file_name, no_text_selection};

/// The space between tiles and cards.
const GAP: f32 = 8.;

/// A picture tile's size when a turn made several pictures, three to a row
/// of the history, and when it made one.
const TILE: (f32, f32) = (232., 150.);
const LONE_TILE: (f32, f32) = (352., 220.);

/// The height of the name under a picture tile.
const CAPTION_HEIGHT: f32 = 30.;

/// A file card's width, two to a row of the history.
const CARD_WIDTH: f32 = 352.;

/// The height of one line of a text file's first lines.
const SNIPPET_LINE: f32 = 16.;

/// A picture the user sent, as a square thumbnail.
const THUMBNAIL_SIDE: f32 = 112.;

/// The Outputs of one turn: a heading that tallies them, the pictures as
/// tiles, and every other file as a card.
pub(crate) fn outputs_block(
    row: usize,
    files: &[OutputFile],
    previews: &Entity<Previews>,
    cx: &mut App,
) -> AnyElement {
    let (pictures, others): (Vec<&OutputFile>, Vec<&OutputFile>) = files
        .iter()
        .partition(|file| PreviewKind::of(&file.path) == PreviewKind::Image);
    let tile = if pictures.len() == 1 { LONE_TILE } else { TILE };
    let tiles: Vec<AnyElement> = pictures
        .iter()
        .enumerate()
        .map(|(n, file)| {
            let preview = previews.update(cx, |previews, cx| {
                previews.get(&file.path, file.revision, cx)
            });
            picture_tile(
                SharedString::from(format!("output-picture-{row}-{n}")),
                file,
                preview.as_ref(),
                tile,
                cx,
            )
        })
        .collect();
    let cards: Vec<AnyElement> = others
        .iter()
        .enumerate()
        .map(|(n, file)| {
            let preview = previews.update(cx, |previews, cx| {
                previews.get(&file.path, file.revision, cx)
            });
            file_card(
                SharedString::from(format!("output-file-{row}-{n}")),
                file,
                preview.as_ref(),
                cx,
            )
        })
        .collect();
    no_text_selection(v_flex().id(("outputs", row)))
        .gap(px(GAP))
        .pt_1()
        .child(
            h_flex()
                .gap_1p5()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(tally(files)),
        )
        .when(!tiles.is_empty(), |block| {
            block.child(h_flex().flex_wrap().gap(px(GAP)).children(tiles))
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

/// A picture the user sent with a message.
pub(crate) fn attachment_thumbnail(
    id: impl Into<ElementId>,
    path: &Path,
    previews: &Entity<Previews>,
    cx: &mut App,
) -> AnyElement {
    let preview = previews.update(cx, |previews, cx| previews.latest(path, cx));
    opens(div().id(id), path, cx)
        .size(px(THUMBNAIL_SIDE))
        .flex_none()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .child(picture(path, preview.as_ref(), Corners::All, cx))
        .into_any_element()
}

/// One picture a turn made: the picture, then its name and what happened
/// to it.
fn picture_tile(
    id: SharedString,
    file: &OutputFile,
    preview: Option<&Preview>,
    (width, height): (f32, f32),
    cx: &App,
) -> AnyElement {
    opens(v_flex().id(id), &file.path, cx)
        .w(px(width))
        .flex_none()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .child(
            div()
                .w_full()
                .h(px(height))
                .child(picture(&file.path, preview, Corners::Top, cx)),
        )
        .child(
            h_flex()
                .h(px(CAPTION_HEIGHT))
                .px_2p5()
                .gap_2()
                .text_xs()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(file_name(&file.path)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(cx.theme().muted_foreground)
                        .child(verb(file.change)),
                ),
        )
        .into_any_element()
}

/// One other file a turn made: its icon, name and size, and for a text file
/// its first lines.
fn file_card(
    id: SharedString,
    file: &OutputFile,
    preview: Option<&Preview>,
    cx: &App,
) -> AnyElement {
    let found = preview.map_or(Found::Pending, |preview| preview.found);
    // A text file keeps room for its first lines until it's read, and loses
    // it when it turns out to be missing or not text after all.
    let lines = match preview.map(|preview| &preview.content) {
        Some(Content::Text(lines)) => Some(lines.clone()),
        Some(_) => None,
        None => (PreviewKind::of(&file.path) == PreviewKind::Text).then(Vec::new),
    };
    opens(v_flex().id(id), &file.path, cx)
        .w(px(CARD_WIDTH))
        .flex_none()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .when(found == Found::Missing, |card| card.opacity(0.6))
        .child(
            h_flex()
                .gap_2p5()
                .p_2()
                .child(
                    h_flex()
                        .size_8()
                        .flex_none()
                        .justify_center()
                        .rounded_md()
                        .bg(cx.theme().muted)
                        .child(
                            file_icon(&file.path)
                                .small()
                                .text_color(cx.theme().muted_foreground),
                        ),
                )
                .child(
                    v_flex()
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(file_name(&file.path)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .truncate()
                                .text_color(cx.theme().muted_foreground)
                                .child(file_line(&file.path, Some(file.change), found)),
                        ),
                ),
        )
        .when_some(lines, |card, lines| card.child(first_lines(lines, cx)))
        .into_any_element()
}

/// A text file's first lines, in a box as tall as the most it shows.
fn first_lines(lines: Vec<String>, cx: &App) -> impl IntoElement {
    #[expect(
        clippy::cast_precision_loss,
        reason = "SNIPPET_LINES is a handful of lines"
    )]
    let height = SNIPPET_LINE * SNIPPET_LINES as f32;
    div()
        .mx_2()
        .mb_2()
        .px_2p5()
        .py_1p5()
        .rounded_md()
        .bg(cx.theme().background)
        .font_family(cx.theme().mono_font_family.clone())
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(
            v_flex().h(px(height)).overflow_hidden().children(
                lines
                    .into_iter()
                    .map(|line| div().h(px(SNIPPET_LINE)).flex_none().truncate().child(line)),
            ),
        )
}

/// Which corners of its box a picture rounds.
#[derive(Clone, Copy)]
enum Corners {
    /// All four: the picture is the whole box.
    All,
    /// The top two: a caption sits under it.
    Top,
}

/// The picture at `path` filling its box, or its icon until it's read or
/// when it can't be.
fn picture(path: &Path, preview: Option<&Preview>, corners: Corners, cx: &App) -> AnyElement {
    match preview.map(|preview| &preview.content) {
        Some(Content::Image(image)) => {
            let picture = img(image.clone()).size_full().object_fit(ObjectFit::Cover);
            match corners {
                Corners::All => picture.rounded_lg(),
                Corners::Top => picture.rounded_t_lg(),
            }
            .into_any_element()
        }
        _ => h_flex()
            .size_full()
            .justify_center()
            .child(
                file_icon(path)
                    .large()
                    .text_color(cx.theme().muted_foreground),
            )
            .into_any_element(),
    }
}

/// `element`, opening the file at `path` on a click, with its whole path as
/// the tooltip.
fn opens<E>(element: E, path: &Path, cx: &App) -> E
where
    E: gpui::StatefulInteractiveElement + gpui::Styled,
{
    let opened = path.to_path_buf();
    let tooltip = SharedString::from(path.display().to_string());
    let hover = cx.theme().muted_foreground.opacity(0.5);
    element
        .cursor_pointer()
        .hover(move |style| style.border_color(hover))
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .on_click(move |_, _, cx| cx.open_with_system(&opened))
}

/// What the Task did to a file, in a word.
const fn verb(change: OutputChange) -> &'static str {
    match change {
        OutputChange::Created => "Created",
        OutputChange::Changed => "Changed",
    }
}
