//! The rows that aren't entries yet: what the Harness is still writing
//! (answer text as it grows, a thinking block's last sentence beside the
//! working mark, a tool call's input as it streams, its last 200
//! characters in mono under its line), and the flat bars where older
//! entries are loading, at a line's real height, with no shimmer.

use ensemblr_client::LiveKind;
use ensemblr_ui::markdown::Answers;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px, relative,
};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};
use serde_json::Value;

use super::frame::{self, INDENT, READ, SMALL};
use super::text::last_sentence;
use super::tool::{self, Status};
use crate::state::chat::timeline::{LiveView, SessionTimeline};
use crate::strings::chat::timeline as words;

/// The most lines of a streaming input shown under its line.
const INPUT_LINES: usize = 3;
/// The flat bars' widths, of the column, while older entries load.
const BARS: [f32; 3] = [0.42, 0.64, 0.31];

/// The live row: every block still being written, oldest first; nothing
/// while there is none.
pub(super) fn live(timeline: &Entity<SessionTimeline>, cx: &App) -> Option<AnyElement> {
    let blocks = timeline.read(cx).live();
    if blocks.is_empty() {
        return None;
    }
    let answers = timeline.read(cx).answers();
    let mut previous_line = None;
    let children: Vec<AnyElement> = blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let is_line = !matches!(block.kind, LiveKind::Text);
            let gap = match previous_line {
                None => 0.,
                Some(true) if is_line => 0.,
                Some(_) => 12.,
            };
            previous_line = Some(is_line);
            div()
                .pt(px(gap))
                .child(live_block(index, block, &answers, cx))
                .into_any_element()
        })
        .collect();
    Some(v_flex().w_full().children(children).into_any_element())
}

/// One block still being written.
fn live_block(index: usize, block: &LiveView, answers: &Answers, cx: &App) -> AnyElement {
    let id = ("live", index);
    match &block.kind {
        LiveKind::Text => {
            let text = div()
                .id(id)
                .w_full()
                .text_size(px(READ))
                .line_height(px(20.));
            match &block.view {
                Some(view) => text
                    .child(TextView::new(view).plugin(answers.clone()))
                    .into_any_element(),
                None => text.child(block.text.clone()).into_any_element(),
            }
        }
        LiveKind::Thinking => frame::line(id, cx)
            .child(
                div()
                    .flex_none()
                    .w(px(frame::ICON))
                    .flex()
                    .justify_center()
                    .child(frame::working(cx)),
            )
            .child(div().min_w_0().truncate().child(format!(
                "{}: {}",
                words::THINKING,
                last_sentence(&block.text)
            )))
            .into_any_element(),
        LiveKind::ToolInput { tool, .. } => {
            let input = serde_json::from_str::<Value>(&block.text)
                .unwrap_or_else(|_| partial_input(&block.text));
            let line = tool::ledger_line(id, tool, &input, Status::Running, None, cx);
            v_flex()
                .w_full()
                .child(line)
                // A shell's line already shows its command as it streams.
                .when(!block.text.is_empty() && !tool::is_shell(tool), |row| {
                    row.child(streaming_input(&block.text, cx))
                })
                .into_any_element()
        }
    }
}

/// The fields a line shows, read from input JSON still being written:
/// each known field's text as far as it got.
fn partial_input(text: &str) -> Value {
    const FIELDS: [&str; 6] = ["command", "file_path", "path", "pattern", "url", "query"];
    let fields = FIELDS
        .iter()
        .filter_map(|name| {
            let start = text.find(&format!("\"{name}\""))?;
            let rest = text.get(start + name.len() + 2..)?;
            let value = rest
                .trim_start()
                .strip_prefix(':')?
                .trim_start()
                .strip_prefix('"')?;
            let end = value
                .char_indices()
                .scan(false, |escaped, (at, c)| {
                    let ends = c == '"' && !*escaped;
                    *escaped = c == '\\' && !*escaped;
                    Some((at, ends))
                })
                .find_map(|(at, ends)| ends.then_some(at))
                .unwrap_or(value.len());
            let value = value.get(..end)?.replace("\\\"", "\"").replace("\\n", "\n");
            Some(((*name).to_owned(), Value::String(value)))
        })
        .collect();
    Value::Object(fields)
}

/// A tool call's input as it streams: its last lines, in mono, under its
/// line.
fn streaming_input(text: &SharedString, cx: &App) -> impl IntoElement {
    div()
        .pl(px(INDENT))
        .pb_1()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(SMALL))
        .line_height(px(17.))
        .text_color(cx.theme().muted_foreground)
        .line_clamp(INPUT_LINES)
        .child(text.clone())
}

/// Where older entries are loading: three lines of flat bars.
pub(super) fn loading_older(cx: &App) -> AnyElement {
    let bar = cx.theme().muted;
    v_flex()
        .id("loading-older")
        .w_full()
        .aria_label(words::LOADING_OLDER)
        .children(BARS.into_iter().map(|width| {
            h_flex()
                .h(px(frame::LINE))
                .gap_2()
                .px(px(frame::LINE_PAD))
                .child(div().flex_none().size(px(frame::ICON)).rounded_sm().bg(bar))
                .child(div().h(px(10.)).w(relative(width)).rounded_sm().bg(bar))
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::partial_input;

    #[test]
    fn a_streaming_input_shows_its_fields_as_far_as_they_got() {
        assert_eq!(
            partial_input(r#"{"command": "cargo nextest run -p ensemblr-app"#),
            json!({"command": "cargo nextest run -p ensemblr-app"})
        );
        assert_eq!(
            partial_input(r#"{"file_path": "src/a \"b\".rs", "old_"#),
            json!({"file_path": "src/a \"b\".rs"})
        );
        assert_eq!(partial_input("{"), json!({}));
    }
}
