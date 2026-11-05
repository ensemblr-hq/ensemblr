//! Questions Claude asked, in the Task's history, as a quiet block that
//! reads like the rest of the conversation: each Question small and muted
//! with what the user answered under it, the note they added in italics, or
//! that they declined.

use ensemblr_ui::parts::SmallText as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_component::Sizable as _;
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use concierge_client::plain_label;

use crate::model::timeline::AnsweredQuestions;
use crate::ui::parts::no_answer;

/// The size of the icon before the block's title, and the gap after it:
/// how far the Questions sit in, to line up with the title.
const ICON_SIZE: f32 = ensemblr_ui::icon_size::INLINE;
const ICON_GAP: f32 = 8.;

/// The Questions and their answers as one compact block.
pub(super) fn answered_questions(asked: &AnsweredQuestions, agent: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let count = asked.questions.len();
    let title = match (asked.declined, count) {
        (true, 1) => format!("You declined to answer {agent}'s question"),
        (true, _) => format!("You declined to answer {agent}'s questions"),
        (false, 1) => format!("{agent} asked a question"),
        (false, count) => format!("{agent} asked {count} questions"),
    };
    let rows = asked.questions.iter().map(|question| {
        let answer = match (&question.answer, asked.declined) {
            (_, true) => None,
            (Some(answer), false) => Some(
                div()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.foreground)
                    .child(shown_answer(answer))
                    .into_any_element(),
            ),
            (None, false) => Some(no_answer(cx)),
        };
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_small()
                    .text_color(muted)
                    .child(question.question.clone()),
            )
            .children(answer)
            .children(
                question
                    .notes
                    .clone()
                    .map(|notes| div().text_small().italic().text_color(muted).child(notes)),
            )
    });
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .gap(px(ICON_GAP))
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .child(
                    Icon::new(Lucide::MessageCircleQuestionMark)
                        .small()
                        .flex_none(),
                )
                .child(div().min_w_0().child(title)),
        )
        .child(
            v_flex()
                // Declined, each Question is one line.
                .map(|rows| if asked.declined { rows.gap_1() } else { rows.gap_3() })
                .pl(px(ICON_SIZE + ICON_GAP))
                .children(rows),
        )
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
