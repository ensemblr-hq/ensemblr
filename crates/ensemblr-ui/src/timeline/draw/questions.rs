//! The agent's Questions in the column: while they wait, one line with the
//! diamond (the card that asks is the app's); once answered, one line per
//! Question, its answer straight after it in ink and the user's note in
//! italics; declined, one line that says so.

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use super::frame;
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::model::{Answered, Id, Questions};
use crate::type_ramp::TypeRamp as _;

/// What a Question left unanswered says.
const NO_ANSWER: &str = "No answer";

/// `questions` at `id`.
pub(super) fn questions(id: &Id, questions: &Questions, cx: &App) -> AnyElement {
    match questions {
        Questions::Waiting(label) => h_flex()
            .h(px(frame::LINE))
            .gap_2()
            .text_body()
            .child(marks::mark(Shape::NeedsYou, Tone::Needs, cx))
            .child(
                div()
                    .text_color(crate::theme::hues(cx).attention_text)
                    .child(label.clone()),
            )
            .into_any_element(),
        Questions::Answered(answered) => answered_lines(id, answered, cx),
    }
}

/// Each Question with its answer, or the one line a declined set gets.
fn answered_lines(id: &Id, answered: &Answered, cx: &App) -> AnyElement {
    let key = id.key.clone();
    let mark = || frame::icon(gpui::assets::IconName::MessageCircleQuestionMark, cx);
    let column = v_flex()
        .debug_selector(move || format!("answered-{key}"))
        .text_body()
        .text_color(cx.theme().muted_foreground);
    if answered.declined {
        return column
            .child(
                h_flex().h(px(frame::LINE)).gap_2().child(mark()).child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(answered.declined_line.clone()),
                ),
            )
            .into_any_element();
    }
    column
        .children(answered.asked.iter().map(|asked| {
            let answer = match &asked.answer {
                Some(answer) => frame::strong(answer.clone(), cx).min_w_0().truncate(),
                None => h_flex()
                    .flex_none()
                    .gap_1()
                    .child(
                        gpui_component::Icon::new(IconName::TriangleAlert)
                            .xsmall()
                            .text_color(cx.theme().warning),
                    )
                    .child(
                        div()
                            .italic()
                            .text_color(cx.theme().foreground)
                            .child(NO_ANSWER),
                    ),
            };
            h_flex()
                .min_h(px(frame::LINE))
                .gap_2()
                .child(mark())
                .child(div().min_w_0().truncate().child(asked.question.clone()))
                .child(answer)
                .children(asked.notes.clone().map(|notes| {
                    div()
                        .min_w_0()
                        .truncate()
                        .italic()
                        .text_small()
                        .child(notes)
                }))
        }))
        .into_any_element()
}
