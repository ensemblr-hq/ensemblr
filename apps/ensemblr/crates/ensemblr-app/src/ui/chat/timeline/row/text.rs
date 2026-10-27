//! The agent's words: its answer as Markdown on the panel, tables through
//! the shared table plugin, and text a stop cut short marked so; and its
//! thinking as one line, "Thought for 12s", that opens to the text in
//! secondary.

use ensemblr_core::timeline::TimelineSeq;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px, relative,
};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, v_flex};

use super::frame::{self, Drawn, INDENT, READ, SMALL};
use super::menu;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;

/// The part of a row an answer's or a thought's text is.
const PART: u32 = 0;

/// A block of the answer.
pub(super) fn answer(
    seq: TimelineSeq,
    text: &str,
    incomplete: bool,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> AnyElement {
    let state = timeline.update(cx, |timeline, cx| timeline.text(seq, PART, text, cx));
    if timeline.read(cx).is_parsing(seq, PART) {
        return parsing(seq, cx);
    }
    let body = div()
        .id(("answer", seq.0))
        .w_full()
        .text_size(px(READ))
        .line_height(px(20.))
        .child(
            TextView::new(&state)
                .selectable(true)
                .plugin(ensemblr_ui::markdown::Claude),
        );
    v_flex()
        .w_full()
        .child(menu::with_menu(body, state, None, None))
        .when(incomplete, |answer| {
            answer.child(
                div()
                    .mt_1p5()
                    .text_size(px(SMALL))
                    .text_color(cx.theme().muted_foreground)
                    .child(words::CUT_OFF),
            )
        })
        .into_any_element()
}

/// An answer still parsing in the background: flat bars at its line
/// height until it lands (the design language, §4.1: no shimmer).
fn parsing(seq: TimelineSeq, cx: &App) -> AnyElement {
    v_flex()
        .id(("answer-parsing", seq.0))
        .w_full()
        .gap(px(10.))
        .py(px(5.))
        .children([1., 0.92, 0.6].map(|width| {
            div()
                .h(px(10.))
                .w(relative(width))
                .rounded_sm()
                .bg(cx.theme().muted)
        }))
        .into_any_element()
}

/// A sealed thinking block: its line, and its text once opened.
pub(super) fn thinking(
    entry: &EntryRow,
    text: &str,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> AnyElement {
    let seq = entry.entry.seq;
    let read = timeline.read(cx);
    let open = frame::toggled(read, seq);
    let took = frame::before(read, seq).map(|before| entry.entry.at - before);
    let label = took.map_or_else(|| words::THINKING.to_owned(), words::thought_for);
    let line = frame::line(("thinking", seq.0), cx)
        .child(frame::icon(Drawn::Brain, cx))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(frame::chevron(open, cx));
    let line = frame::toggles(line, timeline, seq, cx);
    if !open {
        return line.into_any_element();
    }
    let state = timeline.update(cx, |timeline, cx| timeline.text(seq, PART, text, cx));
    let body = div()
        .id(("thought", seq.0))
        .pl(px(INDENT))
        .pb_1p5()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(TextView::new(&state).selectable(true));
    v_flex()
        .w_full()
        .child(line)
        .child(menu::with_menu(body, state, None, None))
        .into_any_element()
}

/// The last sentence of `text`: what a thinking block still being written
/// shows on its line.
pub(super) fn last_sentence(text: &str) -> &str {
    let text = text.trim_end();
    let cut = text
        .trim_end_matches(['.', '!', '?', '…'])
        .rfind(['.', '!', '?', '\n'])
        .map_or(0, |at| at + 1);
    text.get(cut..).unwrap_or(text).trim()
}

#[cfg(test)]
mod tests {
    use super::last_sentence;

    #[test]
    fn a_live_thought_shows_its_last_sentence() {
        assert_eq!(
            last_sentence("The list splices rows. So the clone must come from the fold"),
            "So the clone must come from the fold"
        );
        assert_eq!(last_sentence("One thought."), "One thought.");
        assert_eq!(last_sentence("First.\nSecond line…"), "Second line…");
        assert_eq!(last_sentence(""), "");
    }
}
