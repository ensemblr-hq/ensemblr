//! Files as the timeline shows them: a turn's pictures as tiles and its
//! other files as cards, a prompt's pictures as thumbnails and its other
//! files as chips. A tile opens its file in one click; a text file's card
//! folds its first lines away until opened, and an opened Markdown file
//! reads as a document, with a quiet switch to its source.

use crate::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ObjectFit, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, div, img, px, rems,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::Column;
use crate::file_icon::{FileIcon, Glyph};
use crate::focus::{Reach as _, Reachable};
use crate::markdown;
use crate::parts::{Dense as _, file_name};
use crate::state::Fill;
use crate::timeline::actions::{FileAction, FilePlace};
use crate::timeline::model::{Attachment, FileLines, FileTile, Id, Picture, TileKind};
use crate::type_ramp::TypeRamp as _;
use crate::words::msg;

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
pub(super) const CHIP_NAME: f32 = 220.;

/// What a chip is wider than its words: both borders, both paddings, the gap
/// and the icon beside them.
pub(super) const CHIP_CHROME: f32 = 2. + 16. + 8. + crate::icon_size::META;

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

/// How a chip is filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChipFill {
    /// The secondary fill and ink: a file.
    Solid,
    /// No fill, muted ink: a chip that stands for the rest, such as "9 more".
    Clear,
}

/// The pill every chip is, as a look only: `parts` in a row, filled by
/// `fill`. The border is on an inner row, so the keyboard ring of a chip made
/// of it spans the whole pill rather than what the border leaves.
pub(super) fn pill(
    id: impl Into<ElementId>,
    fill: ChipFill,
    parts: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let ink = match fill {
        ChipFill::Solid => theme.secondary_foreground,
        ChipFill::Clear => theme.muted_foreground,
    };
    h_flex()
        .id(id.into())
        .h(px(crate::parts::DENSE_CONTROL))
        .max_w_full()
        .rounded_full()
        .when(fill == ChipFill::Solid, |chip| chip.bg(theme.secondary))
        .text_small()
        .text_color(ink)
        .child(
            h_flex()
                .h_full()
                .min_w_0()
                .gap_2()
                .px_2()
                .rounded_full()
                .border_1()
                .border_color(theme.border)
                .children(parts),
        )
}

/// A [`pill`] that presses: a pointer on it, the quiet fill under the
/// pointer, `tip` on hover, one tab stop. The caller adds what a press does.
pub(super) fn chip(
    id: impl Into<ElementId>,
    fill: ChipFill,
    tip: impl Into<Tip>,
    parts: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> Reachable {
    let theme = cx.theme();
    let chip_hover = match fill {
        ChipFill::Solid => Fill::Quiet.on(theme.secondary, cx),
        ChipFill::Clear => Fill::Quiet.color(cx),
    };
    pill(id, fill, parts, cx)
        .cursor_pointer()
        .hover(move |style| style.bg(chip_hover))
        .tip(tip.into())
        .reachable()
}

/// A file's chip name, cut at [`CHIP_NAME`] wide.
pub(super) fn chip_name(name: impl Into<SharedString>) -> Div {
    div()
        .max_w(px(CHIP_NAME))
        .min_w_0()
        .truncate()
        .child(name.into())
}

/// A chip's file icon, `glyph` at the meta size.
pub(super) fn chip_icon(glyph: Glyph, cx: &App) -> AnyElement {
    glyph.render(px(crate::icon_size::META), cx.theme().muted_foreground)
}

/// A file a prompt carries that isn't a picture, or one it mentions: its
/// icon and name on a pill.
pub(super) fn attachment_chip(id: &str, file: &Attachment, cx: &App) -> AnyElement {
    let tooltip = SharedString::from(file.path.display().to_string());
    chip(
        SharedString::from(format!("{id}-chip")),
        ChipFill::Solid,
        Tip::code(tooltip),
        [
            chip_icon(file.icon, cx),
            chip_name(
                file.label
                    .clone()
                    .unwrap_or_else(|| file_name(&file.path).into()),
            )
            .into_any_element(),
        ],
        cx,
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
                gpui::assets::IconName::FileImage.into(),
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
    (icon, lines): (FileIcon, Option<&FileLines>),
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
                        .child(icon.render(px(crate::icon_size::INLINE))),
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
        (
            IconName::ChevronDown,
            msg("ui-timeline-draw-hide-first-lines"),
        )
    } else {
        (
            IconName::ChevronRight,
            msg("ui-timeline-draw-show-first-lines"),
        )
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
        (
            msg("ui-timeline-draw-formatted"),
            msg("ui-timeline-draw-show-formatted"),
        )
    } else {
        (
            msg("ui-timeline-draw-source"),
            msg("ui-timeline-draw-show-source"),
        )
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
                        markdown::text_style(crate::type_ramp::BODY)
                            .paragraph_gap(rems(0.5))
                            .heading_font_size(|level, base| match level {
                                1 | 2 => base + px(1.),
                                _ => base,
                            }),
                    )
                    .inline_code_style(markdown::inline_code())
                    .markdown_extensions(markdown::pane_tables())
                    .on_link_click(markdown::open_address),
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
                    .child(msg("ui-timeline-draw-showing-start")),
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
    icon: Glyph,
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
            .child(icon.render(px(crate::icon_size::HERO), cx.theme().muted_foreground))
            .into_any_element(),
    }
}

/// Whether `tile` is a picture.
pub(super) const fn is_picture(tile: &FileTile) -> bool {
    matches!(tile.kind, TileKind::Picture(_))
}
