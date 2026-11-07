//! Files as the timeline shows them: a turn's pictures as tiles and its
//! other files as cards, a prompt's pictures as thumbnails and its other
//! files as chips. A tile opens its file in one click; a text file's card
//! folds its first lines away until opened, and an opened Markdown file
//! reads as a document, with a quiet switch to its source.

use crate::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ObjectFit, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, div, img, px, rems,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::Column;
use crate::focus::{Reach as _, Reachable};
use crate::markdown;
use crate::parts::{Dense as _, file_name};
use crate::state::Fill;
use crate::timeline::actions::{FileAction, FilePlace};
use crate::timeline::model::{Attachment, FileLines, FileTile, Id, Picture, TileKind};
use crate::type_ramp::TypeRamp as _;

/// The space between tiles and cards.
pub(super) const GAP: f32 = 8.;

/// A picture tile's size when a turn made several pictures, three to a row,
/// and when it made one, two or four: two to a row, so they make whole rows.
/// No taller than 160: a preview, one click from the picture itself, that
/// leaves the answer room.
pub const TILE: (f32, f32) = (232., 150.);
/// See [`TILE`].
pub const LONE_TILE: (f32, f32) = (352., 160.);

/// The height of the name under a picture tile.
const CAPTION_HEIGHT: f32 = 30.;

/// A file card's width, two to a row.
pub(super) const CARD_WIDTH: f32 = 352.;

/// An opened Markdown file's card: the whole row, to read as a document.
pub(super) const DOCUMENT_WIDTH: f32 = CARD_WIDTH * 2. + GAP;

/// The height of one of a text file's first lines.
const SNIPPET_LINE: f32 = 16.;

/// How many first lines a text file's card shows.
pub const SNIPPET_LINES: usize = 6;

/// A picture a prompt carries, as a square thumbnail.
const THUMBNAIL_SIDE: f32 = 112.;

/// The widest a chip's name gets before it is cut.
const CHIP_NAME: f32 = 220.;

/// How opaque a faded tile is.
const FADED: f32 = 0.6;

/// The tile size for `pictures` pictures.
#[must_use]
pub const fn tile_size(pictures: usize) -> (f32, f32) {
    if matches!(pictures, 1 | 2 | 4) {
        LONE_TILE
    } else {
        TILE
    }
}

/// A picture a prompt carries.
pub(super) fn thumbnail(id: String, file: &Attachment, cx: &App) -> AnyElement {
    let tooltip = SharedString::from(file.path.display().to_string());
    let hover = cx.theme().muted_foreground.opacity(0.5);
    div()
        .id(SharedString::from(id))
        .reachable()
        .cursor_pointer()
        .hover(move |style| style.border_color(hover))
        .tip(Tip::code(tooltip.clone()))
        .size(px(THUMBNAIL_SIDE))
        .flex_none()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .child(picture(
            file.picture.as_ref(),
            file.icon,
            Corners::All,
            1.,
            cx,
        ))
        .into_any_element()
}

/// A file a prompt carries that isn't a picture, or one it mentions: its
/// icon and name on a pill.
pub(super) fn chip(id: &str, file: &Attachment, cx: &App) -> AnyElement {
    let tooltip = SharedString::from(file.path.display().to_string());
    h_flex()
        .id(SharedString::from(format!("{id}-chip")))
        .reachable()
        .cursor_pointer()
        .tip(Tip::code(tooltip.clone()))
        .h(px(crate::parts::DENSE_CONTROL))
        .max_w_full()
        .gap_2()
        .px_2()
        .rounded_full()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .hover(|style| style.bg(Fill::Quiet.on(cx.theme().secondary, cx)))
        .text_small()
        .text_color(cx.theme().secondary_foreground)
        .child(
            Icon::new(file.icon)
                .xsmall()
                .flex_none()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            div()
                .max_w(px(CHIP_NAME))
                .min_w_0()
                .truncate()
                .child(file_name(&file.path)),
        )
        .into_any_element()
}

/// One picture a turn made: the picture, then its name and what happened.
pub(super) fn picture_tile(
    column: &Column,
    id: &Id,
    (n, file): (usize, &FileTile),
    picture_of: Option<&Picture>,
    (width, height): (f32, f32),
    cx: &mut App,
) -> AnyElement {
    let element = openable(
        v_flex()
            .id(SharedString::from(format!("output-picture-{}-{n}", id.key)))
            .reachable(),
        column,
        id,
        file,
        cx,
    )
    .w(px(width))
    .max_w_full()
    .rounded_lg()
    .border_1()
    .border_color(cx.theme().border)
    .bg(cx.theme().muted.opacity(0.4))
    .when(file.faded, |tile| tile.opacity(FADED))
    .child(
        div()
            .debug_selector(|| "picture-box".to_owned())
            .w_full()
            .h(px(height))
            .child(picture(
                picture_of,
                gpui::assets::IconName::FileImage,
                Corners::Top,
                width / height,
                cx,
            )),
    )
    .child(
        h_flex()
            .h(px(CAPTION_HEIGHT))
            .px_2()
            .gap_2()
            .text_small()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(file.name.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(cx.theme().muted_foreground)
                    .child(file.detail.clone()),
            ),
    );
    wrap(column, id, file, element.into_any_element(), cx)
}

/// One other file a turn made: its icon, name and detail, and for a text
/// file a button that opens its first lines under them.
pub(super) fn file_card(
    column: &Column,
    id: &Id,
    (n, file): (usize, &FileTile),
    (icon, lines): (gpui::assets::IconName, Option<&FileLines>),
    cx: &mut App,
) -> AnyElement {
    let card: ElementId = SharedString::from(format!("output-file-{}-{n}", id.key)).into();
    let open = lines.filter(|lines| !matches!(lines, FileLines::Folded));
    let document = matches!(open, Some(FileLines::Markdown { .. }));
    let source = match open {
        Some(FileLines::Markdown { source, .. }) => {
            Some(source_toggle(column, id, (&card, file), *source))
        }
        _ => None,
    };
    let toggle = lines.map(|_| lines_toggle(column, id, (&card, file), open.is_some()));
    let body = open.map(|lines| match lines {
        FileLines::Markdown { text, source, more } => {
            document_lines(&card, (text, *more), *source, cx)
        }
        FileLines::Lines(lines) => first_lines(lines, cx).into_any_element(),
        FileLines::Folded => div().into_any_element(),
    });
    let element = openable(v_flex().id(card.clone()).reachable(), column, id, file, cx)
        .w(px(if document { DOCUMENT_WIDTH } else { CARD_WIDTH }))
        .max_w_full()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .when(file.faded, |card| card.opacity(FADED))
        .child(
            h_flex()
                .gap_2()
                .p_2()
                .child(
                    h_flex()
                        .size_8()
                        .flex_none()
                        .justify_center()
                        .rounded_md()
                        .bg(cx.theme().muted)
                        .child(
                            Icon::new(icon)
                                .small()
                                .text_color(cx.theme().muted_foreground),
                        ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_body()
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .child(file.name.clone()),
                        )
                        .child(
                            div()
                                .text_small()
                                .truncate()
                                .text_color(cx.theme().muted_foreground)
                                .child(file.detail.clone()),
                        ),
                )
                .children(source)
                .children(toggle),
        )
        .children(body);
    wrap(column, id, file, element.into_any_element(), cx)
}

/// The top of `file`'s tile, `width` wide, as the sliver of the next row a
/// folded grid shows under its first, in its `n`th column: no press, no
/// keyboard, no caption.
pub(super) fn ghost(file: &FileTile, width: f32, n: usize, cx: &App) -> AnyElement {
    let height = match &file.kind {
        TileKind::Picture(_) => TILE.1,
        TileKind::File { .. } => CAPTION_HEIGHT,
    };
    div()
        .debug_selector(move || format!("outputs-peek-{n}"))
        .flex_none()
        .w(px(width))
        .max_w_full()
        .h(px(height))
        .overflow_hidden()
        .rounded_t_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .when(file.faded, |tile| tile.opacity(FADED))
        .when_some(picture_of(file), |tile, image| {
            tile.child(picture(
                Some(image),
                gpui::assets::IconName::FileImage,
                Corners::Top,
                width / height,
                cx,
            ))
        })
        .into_any_element()
}

/// `element`, a tile: a click opens its file when it can be opened, and the
/// tooltip names it or says where it is.
fn openable(element: Reachable, column: &Column, id: &Id, file: &FileTile, cx: &App) -> Reachable {
    let tooltip = file.tooltip.clone();
    let element = element.tip(tooltip.clone());
    let element = match file.marker {
        Some(marker) => element.debug_selector(move || marker.to_owned()),
        None => element,
    };
    if !file.openable {
        return element;
    }
    let hover = cx.theme().muted_foreground.opacity(0.5);
    let element = element
        .cursor_pointer()
        .hover(move |style| style.border_color(hover));
    match column.actions.file.clone() {
        Some(act) => {
            let (id, path) = (id.clone(), file.path.clone());
            element.on_click(move |_, window, cx| act(&id, &path, FileAction::Open, window, cx))
        }
        None => element,
    }
}

/// `element` with what the app adds to a tile, such as its menu.
fn wrap(
    column: &Column,
    id: &Id,
    file: &FileTile,
    element: AnyElement,
    cx: &mut App,
) -> AnyElement {
    let place = if file.openable {
        FilePlace::Tile
    } else {
        FilePlace::ClosedTile
    };
    match &column.actions.wrap_file {
        Some(wrap) => wrap(id, &file.path, place, element, cx),
        None => element,
    }
}

/// The button on a text file's card that opens its first lines, or folds
/// them. Its press is its own: it doesn't open the file.
fn lines_toggle(
    column: &Column,
    id: &Id,
    (card, file): (&ElementId, &FileTile),
    open: bool,
) -> AnyElement {
    let (icon, tooltip) = if open {
        (IconName::ChevronDown, "Hide first lines")
    } else {
        (IconName::ChevronRight, "Show first lines")
    };
    let button = Button::new((card.clone(), "lines-button"))
        .ghost()
        .dense()
        .icon(icon)
        .tip(tooltip);
    own_press(
        (card.clone(), "lines"),
        on_file(button, column, id, file, FileAction::Lines),
    )
}

/// The quiet switch on an opened Markdown file's card between the file
/// formatted and its source.
fn source_toggle(
    column: &Column,
    id: &Id,
    (card, file): (&ElementId, &FileTile),
    source: bool,
) -> AnyElement {
    let (label, tooltip) = if source {
        ("Formatted", "Show it formatted")
    } else {
        ("Source", "Show its source")
    };
    let button = Button::new((card.clone(), "source-button"))
        .ghost()
        .dense()
        .label(label)
        .tip(tooltip);
    own_press(
        (card.clone(), "source"),
        on_file(button, column, id, file, FileAction::Source),
    )
}

/// `button`, asking `action` of `file` on a click.
fn on_file(
    button: Button,
    column: &Column,
    id: &Id,
    file: &FileTile,
    action: FileAction,
) -> Button {
    match column.actions.file.clone() {
        Some(act) => {
            let (id, path) = (id.clone(), file.path.clone());
            button.on_click(move |_, window, cx| act(&id, &path, action, window, cx))
        }
        None => button,
    }
}

/// `button` on a card, its press and click its own.
fn own_press(id: impl Into<ElementId>, button: Button) -> AnyElement {
    h_flex()
        .id(id.into())
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(button)
        .into_any_element()
}

/// An opened Markdown file: its start formatted, or its source line by
/// line; a note says when the file goes on.
fn document_lines(
    card: &ElementId,
    (text, more): (&SharedString, bool),
    source: bool,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let shown = if source {
        div()
            .font_family(cx.theme().mono_font_family.clone())
            .text_small()
            .text_color(muted)
            .children(text.lines().map(|line| {
                div()
                    .min_h(px(SNIPPET_LINE))
                    .child(SharedString::from(line.to_owned()))
            }))
            .into_any_element()
    } else {
        div()
            .debug_selector(|| "formatted-lines".to_owned())
            .text_body()
            .child(
                TextView::markdown((card.clone(), "formatted"), text.clone())
                    // Headings stay small: the card's name is above them.
                    .style(
                        TextViewStyle::default()
                            .paragraph_gap(rems(0.5))
                            .heading_font_size(|level, base| match level {
                                1 | 2 => base + px(1.),
                                _ => base,
                            }),
                    )
                    .markdown_extensions(markdown::pane_tables()),
            )
            .into_any_element()
    };
    sunken_lines(cx)
        .px_3()
        .gap_2()
        .child(shown)
        .when(more, |lines| {
            lines.child(
                div()
                    .text_small()
                    .text_color(muted)
                    .child("Showing the start. Open the file to read all of it."),
            )
        })
        .into_any_element()
}

/// A text file's first lines, in a box as tall as the most it shows.
fn first_lines(lines: &[SharedString], cx: &App) -> Div {
    #[expect(
        clippy::cast_precision_loss,
        reason = "SNIPPET_LINES is a handful of lines"
    )]
    let height = SNIPPET_LINE * SNIPPET_LINES as f32;
    sunken_lines(cx)
        .px_2()
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(
            v_flex()
                .h(px(height))
                .overflow_hidden()
                .children(lines.iter().map(|line| {
                    div()
                        .h(px(SNIPPET_LINE))
                        .flex_none()
                        .truncate()
                        .child(line.clone())
                })),
        )
}

/// The box a card's opened lines sit in.
fn sunken_lines(cx: &App) -> Div {
    v_flex()
        .debug_selector(|| "first-lines".to_owned())
        .mx_2()
        .mb_2()
        .py_2()
        .rounded_md()
        .bg(cx.theme().background)
}

/// Which corners of its box a picture rounds.
#[derive(Clone, Copy)]
enum Corners {
    /// All four: the picture is the whole box.
    All,
    /// The top two: a caption sits under it.
    Top,
}

/// `picture` filling its box, whose width is `shape` times its height, or
/// `icon` until it is read or when it can't be.
fn picture(
    picture: Option<&Picture>,
    icon: gpui::assets::IconName,
    corners: Corners,
    shape: f32,
    cx: &App,
) -> AnyElement {
    match picture {
        Some(image) => {
            // Taffy makes an image at least its width over its aspect ratio
            // tall, and GPUI takes that ratio from the picture, so a picture
            // taller than its box would stretch past it. Given its box's
            // shape it can't; Contain shows the whole of it on the matte.
            let picture = img(image.clone())
                .debug_selector(|| "picture".to_owned())
                .size_full()
                .aspect_ratio(shape)
                .object_fit(ObjectFit::Contain);
            match corners {
                Corners::All => picture.rounded_lg(),
                Corners::Top => picture.rounded_t_lg(),
            }
            .into_any_element()
        }
        None => h_flex()
            .size_full()
            .justify_center()
            .child(
                Icon::new(icon)
                    .large()
                    .text_color(cx.theme().muted_foreground),
            )
            .into_any_element(),
    }
}

/// Whether `tile` is a picture.
pub(super) const fn is_picture(tile: &FileTile) -> bool {
    matches!(tile.kind, TileKind::Picture(_))
}

/// A picture tile's picture, once read.
pub(super) const fn picture_of(tile: &FileTile) -> Option<&Picture> {
    match &tile.kind {
        TileKind::Picture(picture) => picture.as_ref(),
        TileKind::File { .. } => None,
    }
}
