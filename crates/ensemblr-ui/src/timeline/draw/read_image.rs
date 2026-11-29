//! What an opened image read shows, indented to the line's words: the
//! picture it read, fitted to the column and [`PREVIEW_HEIGHT`] tall at
//! most, on the surface step, its name and size under it; a quiet
//! placeholder that says why when it can't show. Its raw input and output
//! wait under a small Details disclosure, folded until opened.

use std::path::Path;

use crate::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, div, img, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, v_flex};

use super::{Column, READING_WIDTH, frame, tool_detail};
use crate::focus::Reach as _;
use crate::markdown::Opened;
use crate::probe::Probe as _;
use crate::timeline::actions::{FilePlace, TabShown};
use crate::timeline::model::{Id, ImageShown, Picture, ReadImage, ToolCall};
use crate::timeline::words;
use crate::type_ramp::TypeRamp as _;
use crate::words::msg;
use ensemblr_lang::Msg;

/// The tallest a read picture shows.
pub const PREVIEW_HEIGHT: f32 = 320.;

/// What a picture's preview says on hover.
const OPEN_PICTURE: Msg = msg("ui-timeline-draw-open-picture");

/// What the opened read `call` of `image` shows.
pub(super) fn detail(
    column: &Column,
    id: &Id,
    call: &ToolCall,
    image: &ReadImage,
    cx: &mut App,
) -> AnyElement {
    let shown = match &image.shown {
        ImageShown::Picture {
            picture,
            path,
            size,
        } => picture_of(column, id, call, (picture, path), (&image.name, *size), cx),
        ImageShown::Loading => placeholder(
            id,
            &image.name,
            words::LOADING.get(),
            gpui::assets::IconName::Image,
            cx,
        ),
        ImageShown::Unshown { reason } => placeholder(
            id,
            &image.name,
            &reason.text(),
            gpui::assets::IconName::ImageOff,
            cx,
        ),
    };
    v_flex()
        .child(
            v_flex()
                .ml(px(frame::INDENT))
                .mt_1()
                .gap_1()
                .child(shown)
                .child(details_toggle(column, id, image.details_open, cx)),
        )
        .when(image.details_open, |detail| {
            detail.child(tool_detail::detail(column, id, call, cx))
        })
        .into_any_element()
}

/// The picture, on the surface step, a click away from a preview tab when
/// the column opens tabs and the call names its file, else from the
/// system's viewer; its name and size under it.
///
/// An SVG never goes to the system's app: it offers no open there. With a
/// tab to open, hover draws a 1 px ring in the link ink inside the rounded
/// box (an overlay, so nothing shifts; GPUI clips no corner, so the overlay
/// rounds itself) and a press dims the picture.
///
/// `column` says what a click may do, `id` names the row, `call` holds the
/// file, `picture` and `path` are the image and where it lives, `name` and
/// `size` caption it. Returns the picture and its caption.
fn picture_of(
    column: &Column,
    id: &Id,
    call: &ToolCall,
    (picture, path): (&Picture, &Path),
    (name, size): (&SharedString, (u32, u32)),
    cx: &mut App,
) -> AnyElement {
    let (width, ratio) = fitted(size);
    let opened = path.to_path_buf();
    let resolver = column
        .actions
        .media
        .clone()
        .filter(|_| crate::markdown::openable(&opened));
    let key = id.key.clone();
    let caption = format!("{name} · {}", words::pixels(size));
    let opens_tab = column.actions.open_tab.clone().zip(call.file.clone());
    let owner = id.clone();
    let ring_group = SharedString::from(format!("read-picture-ring-{}", id.key));
    let link = cx.theme().link;
    let preview = div()
        .probe("read-picture")
        .id(frame::element_id("read-picture", id))
        .debug_selector(move || format!("read-picture-{key}"))
        .flex_none()
        .w(px(width))
        .h(px(width / ratio))
        .relative()
        .group(ring_group.clone())
        .rounded_lg()
        .bg(cx.theme().secondary)
        .child(
            img(picture.clone())
                .size_full()
                .rounded_lg()
                .object_fit(ObjectFit::Contain),
        );
    let tip = match &call.target_full {
        Some(full) => Tip::new(words::OPEN_IN_TAB.get()).detail(full.clone()),
        None => Tip::new(words::OPEN_IN_TAB.get()),
    };
    let preview = match (opens_tab, resolver) {
        (Some((open, file)), _) => preview
            .cursor_pointer()
            .active(|style| style.opacity(frame::PRESSED_OPACITY))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_lg()
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .group_hover(ring_group, move |style| style.border_color(link)),
            )
            .aria_label(words::open_file_in_tab(&file.to_string_lossy()))
            .tip(tip)
            .on_click(move |_, window, cx| {
                open(&owner, &file, TabShown::File { line: None }, window, cx);
            })
            .reachable()
            .into_any_element(),
        (None, Some(resolver)) => preview
            .cursor_pointer()
            .tip(OPEN_PICTURE)
            .on_click(move |_, _, cx| resolver.open(Opened::Picture(&opened), cx))
            .into_any_element(),
        (None, None) => preview.into_any_element(),
    };
    let preview = match (&call.file, &column.actions.wrap_file) {
        (Some(_), Some(wrap)) => wrap(id, path, FilePlace::Picture, preview, cx),
        _ => preview,
    };
    v_flex()
        .gap_1()
        .child(preview)
        .child(frame::tabular(
            div()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(caption),
        ))
        .into_any_element()
}

/// The widest a picture of `size` shows, so it is never wider than the
/// column or its own width nor taller than [`PREVIEW_HEIGHT`], and its
/// shape. Sized outright: GPUI's image measured by its aspect ratio alone
/// reports less height than it draws, and what follows overlaps it.
pub(crate) fn fitted((width, height): (u32, u32)) -> (f32, f32) {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a picture's side is capped far below f32's exact range"
    )]
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let ratio = width / height;
    let widest = width
        .min(PREVIEW_HEIGHT * ratio)
        .min(READING_WIDTH - frame::INDENT);
    (widest, ratio)
}

/// A quiet line in the picture's place: its name, and `why` it isn't
/// there, or that it is on its way.
fn placeholder(
    id: &Id,
    name: &SharedString,
    why: &str,
    icon: impl Into<Icon>,
    cx: &App,
) -> AnyElement {
    let key = id.key.clone();
    let theme = cx.theme();
    gpui_component::h_flex()
        .debug_selector(move || format!("read-placeholder-{key}"))
        .w_full()
        .gap_2()
        .px_3()
        .py_2()
        .rounded_lg()
        .bg(theme.muted.opacity(0.6))
        .text_small()
        .child(frame::icon(icon, cx))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(theme.foreground)
                .child(name.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(theme.muted_foreground)
                .child(why.to_owned()),
        )
        .into_any_element()
}

/// "Details" with its chevron: opens or folds the call's raw input and
/// output.
fn details_toggle(column: &Column, id: &Id, open: bool, cx: &App) -> Div {
    let details = column.actions.details.clone();
    let line_id = id.clone();
    let key = id.key.clone();
    let ink = cx.theme().foreground;
    div().flex().child(
        gpui_component::h_flex()
            .id(frame::element_id("read-details", id))
            .debug_selector(move || format!("read-details-{key}"))
            .gap_1()
            .rounded_md()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .cursor_pointer()
            .hover(move |style| style.text_color(ink))
            .child(frame::icon(
                if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                },
                cx,
            ))
            .child(words::DETAILS)
            .when_some(details, |toggle, details| {
                toggle.on_click(move |_, window, cx| details(&line_id, window, cx))
            })
            .reachable(),
    )
}

#[cfg(test)]
mod tests {
    use super::{PREVIEW_HEIGHT, fitted};
    use crate::timeline::READING_WIDTH;

    #[test]
    fn a_picture_fits_the_column_and_the_preview_height_keeping_its_shape() {
        let (width, ratio) = fitted((1_920, 1_080));
        assert!(width <= READING_WIDTH);
        assert!((width / ratio - PREVIEW_HEIGHT).abs() < 0.5);

        let (width, ratio) = fitted((1_080, 1_920));
        assert!((width / ratio - PREVIEW_HEIGHT).abs() < 0.5);
        assert!(width < PREVIEW_HEIGHT);

        assert_eq!(fitted((40, 30)).0, 40.);
    }
}
