//! Questions Claude asked, in the Task's history: each Question under its
//! chip with what the user answered and the note they added, or that they
//! declined.

use gpui::assets::IconName as Lucide;
use gpui::{AnyElement, App, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use concierge_client::plain_label;

use crate::model::timeline::AnsweredQuestions;
use crate::ui::parts::brand;

/// How wide the chip column is, so the Questions line up.
const CHIP_WIDTH: f32 = 96.;

/// The Questions and their answers as one compact block.
pub(super) fn answered_questions(asked: &AnsweredQuestions, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let title = if asked.declined {
        "Claude asked · You declined to answer"
    } else {
        "Claude asked · You answered"
    };
    let rows = asked.questions.iter().map(|question| {
        let answer = match (&question.answer, asked.declined) {
            (Some(answer), false) => div()
                .font_weight(FontWeight::MEDIUM)
                .child(shown_answer(answer)),
            (_, true) => div()
                .italic()
                .text_color(theme.muted_foreground)
                .child("Declined"),
            (None, false) => div()
                .italic()
                .text_color(theme.muted_foreground)
                .child("No answer"),
        };
        h_flex()
            .items_start()
            .gap_3()
            .child(
                h_flex().w(px(CHIP_WIDTH)).flex_none().child(
                    div()
                        .min_w_0()
                        .px_2()
                        .py_0p5()
                        .rounded_full()
                        .bg(theme.secondary)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.secondary_foreground)
                        .child(div().truncate().child(question.header.clone())),
                ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .text_sm()
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .child(question.question.clone()),
                    )
                    .child(answer)
                    .children(question.notes.clone().map(|notes| {
                        h_flex()
                            .gap_1p5()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(Icon::new(Lucide::StickyNote).size(px(12.)))
                            .child(notes)
                    })),
            )
    });
    v_flex()
        .gap_2p5()
        .p_3()
        .rounded_xl()
        .border_1()
        .border_color(theme.border)
        .child(
            h_flex()
                .gap_2()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(
                    Icon::new(Lucide::MessageCircleQuestionMark)
                        .size(px(14.))
                        .text_color(brand()),
                )
                .child(title),
        )
        .children(rows)
        .into_any_element()
}

/// `answer` as the history shows it: each picked label without the
/// "(Recommended)" Claude added to it.
fn shown_answer(answer: &str) -> String {
    answer
        .split(", ")
        .map(plain_label)
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::shown_answer;

    #[test]
    fn the_recommended_mark_comes_off_each_answer() {
        assert_eq!(
            shown_answer("One table (Recommended), Payment status"),
            "One table, Payment status"
        );
    }
}
