//! The preview of the choice the keyboard is on: Markdown as Markdown, a
//! drawing as it is in monospace, on a quiet surface under a small label.

use concierge_client::Question;
use ensemblr_ui::parts::SmallText as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px, rems,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, v_flex};

use crate::model::question::{PreviewStyle, unwrapped};
use crate::ui::markdown;
use crate::words::{tr, tr_with};

/// How tall the preview gets before it scrolls: beside the choices, and
/// under them, where it would push the choices out of a short window.
pub(super) const PREVIEW_HEIGHT: f32 = 260.;
pub(super) const STACKED_PREVIEW_HEIGHT: f32 = 160.;

/// The padding inside a framed preview.
const FRAME_PADDING: f32 = 12.;

/// The preview of the choice `focus` names, when any of the Question's
/// options has one, on a quiet surface under a small label. It stays in
/// place while the keyboard is on a choice without one, so the list doesn't
/// jump. One code block needs no surface of its own: Markdown sets it on a
/// panel.
pub(super) fn preview(
    question: &Question,
    focus: usize,
    side_by_side: bool,
    cx: &App,
) -> Option<AnyElement> {
    // Something else has nothing to preview: its field takes the room.
    if focus >= question.options.len()
        || !question
            .options
            .iter()
            .any(|option| option.preview.is_some())
    {
        return None;
    }
    let text = question
        .options
        .get(focus)
        .and_then(|option| option.preview.clone());
    let framed = text
        .as_deref()
        .is_none_or(|text| PreviewStyle::of(text) != PreviewStyle::Code);
    let muted = cx.theme().muted_foreground;
    // Named for the choice it shows.
    let heading = question.options.get(focus).map_or_else(
        || tr("question-preview").to_owned(),
        |option| {
            tr_with(
                "question-preview-of",
                &[("label", option.label.as_str().into())],
            )
        },
    );
    let content = match text {
        Some(text) => preview_text(focus, &text, cx),
        None => div()
            .text_body()
            .text_color(muted)
            .child(tr("question-preview-none"))
            .into_any_element(),
    };
    let height = if side_by_side {
        PREVIEW_HEIGHT
    } else {
        STACKED_PREVIEW_HEIGHT
    };
    let pane = v_flex()
        .id("question-preview")
        // A frame's padding comes out of the height, so it is as tall framed.
        .max_h(px(if framed { height - 2. * FRAME_PADDING } else { height }))
        .gap_2()
        .overflow_y_scrollbar()
        .child(
            div()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .truncate()
                .child(heading),
        )
        .child(content);
    // The frame stays put around the scroller: the scrollbar wrapper
    // scrolls its element's own background and corners with the text.
    Some(if framed {
        div()
            .p(px(FRAME_PADDING))
            .rounded_lg()
            .bg(cx.theme().muted)
            .child(pane)
            .into_any_element()
    } else {
        pane.into_any_element()
    })
}

/// A preview's text: Markdown, its headings kept small to fit the pane, or
/// a drawing set as it is in monospace.
fn preview_text(focus: usize, text: &str, cx: &App) -> AnyElement {
    let text = unwrapped(text).to_owned();
    match PreviewStyle::of(&text) {
        PreviewStyle::Markdown | PreviewStyle::Code => div()
            .text_body()
            .child(
                TextView::markdown(("question-preview-text", focus), text)
                    .style(
                        markdown::text_style(ensemblr_ui::type_ramp::BODY)
                            .paragraph_gap(rems(0.5))
                            .heading_font_size(|level, base| match level {
                                1 | 2 => base,
                                _ => base - px(1.),
                            }),
                    )
                    .inline_code_style(markdown::inline_code())
                    // Tables on the pane's own surface, not on a box of their own.
                    .markdown_extensions(markdown::pane_tables())
                    // An agent wrote it: only a web or mail address opens.
                    .on_link_click(markdown::open_address),
            )
            .into_any_element(),
        PreviewStyle::Monospace => div()
            .id(("question-preview-drawing", focus))
            .font_family(cx.theme().mono_font_family.clone())
            .text_small()
            // Box-drawing lines join up only when the lines touch.
            .line_height(gpui::relative(1.15))
            .whitespace_nowrap()
            .overflow_x_scrollbar()
            .child(SharedString::from(text))
            .into_any_element(),
    }
}
