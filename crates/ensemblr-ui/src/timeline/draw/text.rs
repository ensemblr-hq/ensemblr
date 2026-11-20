//! A line's text: the app's own drawing when it supplies one, so a
//! selection can span its messages, or else a selectable `TextView`.

use gpui::{
    AnyElement, App, ElementId, IntoElement, SharedString, StyleRefinement, Styled as _,
    transparent_black,
};
use gpui_component::ActiveTheme as _;
use gpui_component::text::{TextView, TextViewStyle};

use super::Column;
use crate::markdown;
use crate::timeline::actions::TextPart;
use crate::timeline::chips;
use crate::timeline::model::{Id, Prompt};
use crate::type_ramp::TypeRamp as _;

/// `text`, `part` of the line `id`.
pub(super) fn text(
    column: &Column,
    id: &Id,
    part: TextPart,
    text: &SharedString,
    cx: &mut App,
) -> AnyElement {
    if let Some(draw) = &column.actions.text {
        return draw(id, part, text, cx);
    }
    let key = ElementId::from(SharedString::from(format!(
        "{}-{}",
        part_name(part),
        id.key
    )));
    let view = match part {
        TextPart::Prompt => TextView::markdown(key, markdown::verbatim(text))
            .selectable(true)
            .style(verbatim_style(cx))
            // A prompt with a link is a paragraph, not a code block: it
            // takes the bubble's ink here.
            .text_color(cx.theme().secondary_foreground),
        TextPart::Streaming => TextView::markdown(key, text.clone()).plugin(column.answers()),
        TextPart::Answer | TextPart::Report => TextView::markdown(key, text.clone())
            .selectable(true)
            .plugin(column.answers()),
        // Both sit in body text, under their label.
        TextPart::Printed | TextPart::Thinking => TextView::markdown(key, text.clone())
            .selectable(true)
            .plugin(markdown::BodyAnswer),
    };
    // No app handler reaches this view: a file link opens nothing.
    view.on_link_click(markdown::open_address)
        .into_any_element()
}

/// A prompt's words `marked` with its tokens as chips, for an app that
/// draws no text of its own: the chips show its files, and open nothing.
pub(super) fn chipped(id: &Id, prompt: &Prompt, marked: &chips::Marked, cx: &App) -> AnyElement {
    let key = ElementId::from(SharedString::from(format!(
        "{}-{}",
        part_name(TextPart::Prompt),
        id.key
    )));
    let files = prompt.attachments.iter().map(chips::Chip::from).collect();
    TextView::markdown(key, marked.markdown.clone())
        .selectable(true)
        .style(verbatim_style(cx))
        .text_color(cx.theme().secondary_foreground)
        .plugin(chips::Chips::new(id.key.clone(), files, None))
        .on_link_click(markdown::open_address)
        .into_any_element()
}

/// The name a part's element is keyed by.
const fn part_name(part: TextPart) -> &'static str {
    match part {
        TextPart::Prompt => "prompt-text",
        TextPart::Answer => "answer-text",
        TextPart::Streaming => "streaming-text",
        TextPart::Printed => "printed-text",
        TextPart::Report => "report-text",
        TextPart::Thinking => "thinking-text",
    }
}

/// How a prompt is drawn (`markdown::verbatim`): all of it as paragraphs,
/// which take the bubble's ink from the view's text colour. A code block
/// here (none comes from a prompt) takes the code face on the bubble's own
/// fill.
#[must_use]
pub fn verbatim_style(cx: &App) -> TextViewStyle {
    let block = StyleRefinement::default()
        .p_0()
        .bg(transparent_black())
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().secondary_foreground);
    markdown::text_style(crate::type_ramp::SMALL)
        .code_block(markdown::code_box_with(crate::type_ramp::SMALL, &block))
}
