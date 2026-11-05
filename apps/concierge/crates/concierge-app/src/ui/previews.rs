//! Previews of files in the Task's history: each turn's Outputs as picture
//! tiles and file cards, and the pictures the user sent as thumbnails. A
//! click on one opens its file as the file's menu's Open does, and a right
//! click opens that menu (`ui::file_menu`). An Output found gone shows
//! faded and opens nothing on a click until it is back; its menu says so.
//!
//! A picture's tile has a fixed size, read or not. A text file's card folds
//! its first lines away until the user opens them, and once open keeps room
//! for them until they're read; the Task view measures a turn's Outputs
//! again whenever a preview arrives or the user opens or folds a card. An
//! opened Markdown file reads as a document: its start formatted, across
//! the row, with a quiet switch to its source.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use concierge_core::OutputChange;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ObjectFit, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, div, img, px, rems,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use crate::model::previews::{Found, PreviewKind, SNIPPET_LINES, file_line};
use crate::model::rows::{OutputFile, tally};
use crate::state::app::AppState;
use crate::state::previews::{Content, Preview, Previews};
use crate::ui::file_menu::{FileTarget, MenuHost, file_element, with_menu};
use crate::ui::keyboard::{Reach as _, Reachable};
use crate::ui::markdown;
use crate::ui::parts::{file_icon, file_name, no_text_selection};

/// The space between tiles and cards.
const GAP: f32 = 8.;

/// A picture tile's size when a turn made several pictures, three to a row
/// of the history, and when it made one, two or four: two to a row, so
/// they make whole rows rather than leave one tile alone under three.
const TILE: (f32, f32) = (232., 150.);
const LONE_TILE: (f32, f32) = (352., 220.);

/// The height of the name under a picture tile.
const CAPTION_HEIGHT: f32 = 30.;

/// A file card's width, two to a row of the history.
const CARD_WIDTH: f32 = 352.;

/// An opened Markdown file's card: the whole row, to read as a document.
const DOCUMENT_WIDTH: f32 = CARD_WIDTH * 2. + GAP;

/// The height of one line of a text file's first lines.
const SNIPPET_LINE: f32 = 16.;

/// A picture the user sent, as a square thumbnail.
const THUMBNAIL_SIDE: f32 = 112.;

/// How opaque a missing file's tile or card is.
const GONE_OPACITY: f32 = 0.6;

/// What a press on a text file's card switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Toggle {
    /// Opens its first lines, or folds them again.
    Lines,
    /// Shows an opened Markdown file's source, or formatted again.
    Source,
}

/// Switches the card of the text file at the path it's given.
pub(crate) type ToggleLines = Rc<dyn Fn(&Path, Toggle, &mut App)>;

/// What a text file's card opens to.
#[derive(Clone, Copy)]
enum Opened<'a> {
    /// Its first lines, as written.
    Lines(&'a [String]),
    /// The start of a Markdown file, and whether the file goes on past it.
    Markdown(&'a SharedString, bool),
}

/// The Outputs of one turn: a heading that tallies them, the pictures as
/// tiles, and every other file as a card.
pub(crate) fn outputs_block(
    row: usize,
    files: &[OutputFile],
    (previews, elsewhere): (&Entity<Previews>, &HashMap<PathBuf, String>),
    toggle_lines: &ToggleLines,
    app: &Entity<AppState>,
    cx: &mut App,
) -> AnyElement {
    let (pictures, others): (Vec<&OutputFile>, Vec<&OutputFile>) = files
        .iter()
        .partition(|file| PreviewKind::of(&file.path) == PreviewKind::Image);
    let tile = if matches!(pictures.len(), 1 | 2 | 4) {
        LONE_TILE
    } else {
        TILE
    };
    let tiles: Vec<AnyElement> = pictures
        .iter()
        .enumerate()
        .map(|(n, file)| {
            // A file only another Machine has has nothing to read here.
            let machine = elsewhere.get(&file.path).map(String::as_str);
            let preview = machine.is_none().then(|| {
                previews.update(cx, |previews, cx| {
                    previews.get(&file.path, file.revision, cx)
                })
            });
            let tile = picture_tile(
                SharedString::from(format!("output-picture-{row}-{n}")),
                file,
                (preview.flatten().as_ref(), machine),
                tile,
                cx,
            );
            output_element(tile, file, machine, FileTarget::of(&file.path), app)
        })
        .collect();
    let cards: Vec<AnyElement> = others
        .iter()
        .enumerate()
        .map(|(n, file)| {
            let machine = elsewhere.get(&file.path).map(String::as_str);
            let preview = machine.is_none().then(|| {
                previews.update(cx, |previews, cx| {
                    previews.get(&file.path, file.revision, cx)
                })
            });
            let card = file_card(
                SharedString::from(format!("output-file-{row}-{n}")).into(),
                file,
                (preview.flatten().as_ref(), machine),
                toggle_lines,
                cx,
            );
            output_element(card, file, machine, FileTarget::file(&file.path), app)
        })
        .collect();
    no_text_selection(v_flex().id(("outputs", row)))
        .gap(px(GAP))
        .pt_1()
        .child(
            h_flex()
                .gap_2()
                .text_small()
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

/// A picture the user sent with a message, its menu from `host`.
pub(crate) fn attachment_thumbnail(
    id: impl Into<ElementId>,
    path: &Path,
    previews: &Entity<Previews>,
    (host, app): (MenuHost, &Entity<AppState>),
    cx: &mut App,
) -> AnyElement {
    let preview = previews.update(cx, |previews, cx| previews.latest(path, cx));
    let thumbnail = clickable(div().id(id).reachable(), path, cx)
        .size(px(THUMBNAIL_SIDE))
        .flex_none()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .child(picture(path, preview.as_ref(), Corners::All, 1., cx));
    file_element(thumbnail, FileTarget::of(path), host, app)
}

/// One picture a turn made: the picture, then its name and what happened
/// to it.
fn picture_tile(
    id: SharedString,
    file: &OutputFile,
    (preview, machine): (Option<&Preview>, Option<&str>),
    (width, height): (f32, f32),
    cx: &App,
) -> Reachable {
    output_clickable(v_flex().id(id).reachable(), file, machine, cx)
        .w(px(width))
        .max_w_full()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .when(file.gone, |tile| tile.opacity(GONE_OPACITY))
        .child(
            div()
                .debug_selector(|| "picture-box".to_owned())
                .w_full()
                .h(px(height))
                .child(picture(
                    &file.path,
                    preview,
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
                        .child(file_name(&file.path)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(cx.theme().muted_foreground)
                        .child(match machine {
                            Some(machine) => format!("On {machine}"),
                            None if file.gone => "Missing".to_owned(),
                            None => verb(file.change).to_owned(),
                        }),
                ),
        )
}

/// One other file a turn made: its icon, name and size, and for a text file
/// a button that opens its first lines under them.
fn file_card(
    id: ElementId,
    file: &OutputFile,
    (preview, machine): (Option<&Preview>, Option<&str>),
    toggle_lines: &ToggleLines,
    cx: &App,
) -> Reachable {
    let found = if file.gone {
        Found::Missing
    } else {
        preview.map_or(Found::Pending, |preview| preview.found)
    };
    // A text file has first lines to open before it's read, and loses them
    // when it turns out to be missing or not text after all. A file found
    // gone has none to open, whatever its last preview showed.
    let opened: Option<Opened<'_>> = match preview.map(|preview| &preview.content) {
        _ if file.gone || machine.is_some() => None,
        Some(Content::Text(lines)) => Some(Opened::Lines(lines)),
        Some(Content::Markdown { text, more }) => Some(Opened::Markdown(text, *more)),
        Some(_) => None,
        None => (PreviewKind::of(&file.path) == PreviewKind::Text).then_some(Opened::Lines(&[])),
    };
    let document = file.open && matches!(opened, Some(Opened::Markdown(..)));
    let source = document.then(|| source_toggle(id.clone(), file, toggle_lines));
    let toggle = opened.map(|_| lines_toggle(id.clone(), file, toggle_lines));
    let body = opened.filter(|_| file.open).map(|opened| match opened {
        Opened::Lines(lines) => first_lines(lines, cx).into_any_element(),
        Opened::Markdown(text, more) => document_lines(&id, (text, more), file.source, cx),
    });
    output_clickable(v_flex().id(id).reachable(), file, machine, cx)
        .w(px(if document { DOCUMENT_WIDTH } else { CARD_WIDTH }))
        .max_w_full()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.4))
        .when(found == Found::Missing, |card| card.opacity(GONE_OPACITY))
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
                            file_icon(&file.path)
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
                                .child(file_name(&file.path)),
                        )
                        .child(
                            div()
                                .text_small()
                                .truncate()
                                .text_color(cx.theme().muted_foreground)
                                .child(match machine {
                                    Some(machine) => format!("On {machine}"),
                                    None => file_line(&file.path, Some(file.change), found),
                                }),
                        ),
                )
                .children(source)
                .children(toggle),
        )
        .children(body)
}

/// The button on a text file's card that opens its first lines, or folds
/// them again. A press or a click on it is the button's, not the card's: it
/// doesn't open the file.
fn lines_toggle(card: ElementId, file: &OutputFile, toggle_lines: &ToggleLines) -> AnyElement {
    let (icon, tooltip) = if file.open {
        (IconName::ChevronDown, "Hide first lines")
    } else {
        (IconName::ChevronRight, "Show first lines")
    };
    let path = file.path.clone();
    let toggle_lines = Rc::clone(toggle_lines);
    own_press(
        (card.clone(), "lines"),
        Button::new((card, "lines-button"))
            .ghost()
            .dense()
            .icon(icon)
            .tooltip(tooltip)
            .on_click(move |_, _, cx| toggle_lines(&path, Toggle::Lines, cx)),
    )
}

/// The quiet switch on an opened Markdown file's card between the file
/// formatted and its source.
fn source_toggle(card: ElementId, file: &OutputFile, toggle_lines: &ToggleLines) -> AnyElement {
    let (label, tooltip) = if file.source {
        ("Formatted", "Show it formatted")
    } else {
        ("Source", "Show its source")
    };
    let path = file.path.clone();
    let toggle_lines = Rc::clone(toggle_lines);
    own_press(
        (card.clone(), "source"),
        Button::new((card, "source-button"))
            .ghost()
            .dense()
            .label(label)
            .tooltip(tooltip)
            .on_click(move |_, _, cx| toggle_lines(&path, Toggle::Source, cx)),
    )
}

/// `button` on a card, its press and click its own: they don't open the
/// file.
fn own_press(id: impl Into<ElementId>, button: Button) -> AnyElement {
    h_flex()
        .id(id.into())
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(button)
        .into_any_element()
}

/// An opened Markdown file: its start formatted as Claude's text is, on
/// the box's own surface, or its source, line by line, when the user asked
/// for it. As tall as it is; a note says when the file goes on, and a
/// click on the card opens all of it.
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
                    // Tables on the box's own surface, not on one of their own.
                    .markdown_extensions(markdown::pane_tables()),
            )
            .into_any_element()
    };
    v_flex()
        .debug_selector(|| "first-lines".to_owned())
        .mx_2()
        .mb_2()
        .px_3()
        .py_2()
        .gap_2()
        .rounded_md()
        .bg(cx.theme().background)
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
fn first_lines(lines: &[String], cx: &App) -> impl IntoElement {
    #[expect(
        clippy::cast_precision_loss,
        reason = "SNIPPET_LINES is a handful of lines"
    )]
    let height = SNIPPET_LINE * SNIPPET_LINES as f32;
    div()
        .debug_selector(|| "first-lines".to_owned())
        .mx_2()
        .mb_2()
        .px_2()
        .py_2()
        .rounded_md()
        .bg(cx.theme().background)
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

/// Which corners of its box a picture rounds.
#[derive(Clone, Copy)]
enum Corners {
    /// All four: the picture is the whole box.
    All,
    /// The top two: a caption sits under it.
    Top,
}

/// The picture at `path` filling its box, whose width is `shape` times its
/// height, or its icon until it's read or when it can't be.
fn picture(
    path: &Path,
    preview: Option<&Preview>,
    corners: Corners,
    shape: f32,
    cx: &App,
) -> AnyElement {
    match preview.map(|preview| &preview.content) {
        Some(Content::Image(image)) => {
            // Taffy makes an image at least its width over its aspect ratio
            // tall, and GPUI takes that ratio from the picture, so a picture
            // taller than its box would stretch past it, over the caption
            // and the cards under it. Given its box's shape it can't come
            // out taller than the box; Contain shows the whole of it, a portrait on
            // the tile's matte rather than cut to a landscape.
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

/// `element`, looking like it opens the file at `path` on a click, with its
/// whole path as the tooltip.
fn clickable<E>(element: E, path: &Path, cx: &App) -> E
where
    E: gpui::StatefulInteractiveElement + gpui::Styled,
{
    let tooltip = SharedString::from(path.display().to_string());
    let hover = cx.theme().muted_foreground.opacity(0.5);
    element
        .cursor_pointer()
        .hover(move |style| style.border_color(hover))
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
}

/// `element`, looking like it opens `file` as [`clickable`] does, unless it
/// is gone or only on `machine`, another Machine: then it doesn't react to
/// the pointer, and the tooltip says where it is.
fn output_clickable<E>(element: E, file: &OutputFile, machine: Option<&str>, cx: &App) -> E
where
    E: gpui::StatefulInteractiveElement + gpui::Styled,
{
    if let Some(machine) = machine {
        let tooltip = SharedString::from(format!("On {machine}: {}", file.path.display()));
        element
            .debug_selector(|| "elsewhere-output".to_owned())
            .opacity(GONE_OPACITY)
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
    } else if file.gone {
        element.debug_selector(|| "gone-output".to_owned())
    } else {
        clickable(element, &file.path, cx)
    }
}

/// `element`, one of a turn's Outputs, opening `file` on a click and its
/// menu on a right click; a gone one keeps only its menu, which says so, and
/// one on another Machine neither: there is nothing here to open or show.
fn output_element(
    element: Reachable,
    file: &OutputFile,
    machine: Option<&str>,
    target: FileTarget,
    app: &Entity<AppState>,
) -> AnyElement {
    if machine.is_some() {
        element.into_any_element()
    } else if file.gone {
        with_menu(element, target, MenuHost::Own, app)
    } else {
        file_element(element, target, MenuHost::Own, app)
    }
}

/// What the Task did to a file, in a word.
const fn verb(change: OutputChange) -> &'static str {
    match change {
        OutputChange::Created => "Created",
        OutputChange::Changed => "Changed",
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use concierge_core::OutputChange;
    use gpui::{Context, IntoElement, Render, RenderImage, TestAppContext, Window};
    use image::{Frame, RgbaImage};

    use super::{LONE_TILE, TILE, picture_tile};
    use crate::model::previews::Found;
    use crate::model::rows::OutputFile;
    use crate::state::previews::{Content, Preview};

    /// One picture's tile, at `size`.
    struct Tile {
        preview: Preview,
        size: (f32, f32),
    }

    impl Render for Tile {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            let file = OutputFile {
                path: "/s/picture.png".into(),
                change: OutputChange::Created,
                revision: 1,
                open: false,
                source: false,
                gone: false,
            };
            picture_tile(
                "tile".into(),
                &file,
                (Some(&self.preview), None),
                self.size,
                cx,
            )
        }
    }

    #[gpui::test]
    fn a_picture_of_any_shape_fills_its_tile_and_no_more(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        for size in [TILE, LONE_TILE] {
            for (width, height) in [(100, 400), (300, 300), (400, 100)] {
                let thumbnail = RgbaImage::new(width, height);
                let image = Arc::new(RenderImage::new(vec![Frame::new(thumbnail)]));
                let preview = Preview {
                    found: Found::Size(1),
                    content: Content::Image(image),
                };
                let (_, cx) = cx.add_window_view(|_, _| Tile { preview, size });
                cx.run_until_parked();
                cx.update(|window, cx| {
                    let _drawn = window.draw(cx);
                });

                let space = cx.debug_bounds("picture-box");
                assert!(space.is_some());
                assert_eq!(
                    cx.debug_bounds("picture"),
                    space,
                    "a {width} × {height} picture in a {size:?} tile"
                );
            }
        }
    }
}
