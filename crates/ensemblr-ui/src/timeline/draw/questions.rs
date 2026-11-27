//! The agent's Questions in the column: while they wait, one line with the
//! diamond (the card that asks is the app's); once answered, one panel in
//! the frame of a sub-agent's card: the head says how many were answered
//! and how long it took, then each Question whole under a hairline, its
//! short header as a chip, its answer in ink with a check for each pick,
//! the user's note in italics. A declined set is the head alone.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::{Column, frame};
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::model::{Answered, Asked, Id, Questions};
use crate::timeline::words;
use crate::type_ramp::{self, TypeRamp as _};

/// What a Question left unanswered says.
const NO_ANSWER: &str = "No answer";

/// `questions` at `id`.
pub(super) fn questions(column: &Column, id: &Id, questions: &Questions, cx: &App) -> AnyElement {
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
        Questions::Answered(answered) => panel(column, id, answered, cx),
    }
}

/// The panel of `answered` at `id`: its head, then a block for each
/// Question.
fn panel(column: &Column, id: &Id, answered: &Answered, cx: &App) -> AnyElement {
    let key = id.key.clone();
    v_flex()
        .debug_selector(move || format!("answered-{key}"))
        .mx(px(-frame::INSET))
        .rounded_lg()
        .bg(cx.theme().secondary)
        .child(head(column, id, answered, cx))
        .when(!answered.declined, |panel| {
            panel.children(answered.asked.iter().map(|asked| block(asked, cx)))
        })
        .into_any_element()
}

/// The panel's head: the questions icon, what happened, and how long the
/// user took.
fn head(column: &Column, id: &Id, answered: &Answered, cx: &App) -> AnyElement {
    frame::line("answered", id, cx)
        .mx_0()
        .h(px(frame::LINE + 4.))
        .child(frame::icon(
            gpui::assets::IconName::MessageCircleQuestionMark,
            cx,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(answered.title.clone()),
        )
        .children(
            answered
                .took
                .map(|took| frame::timed(frame::figure(words::duration(took), cx), column)),
        )
        .into_any_element()
}

/// One Question's block under a hairline, set in to the head's words.
fn block(asked: &Asked, cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .gap_1()
        .py_3()
        .pl(px(frame::INSET + frame::INDENT))
        .pr(px(frame::INSET))
        .border_t_1()
        .border_color(cx.theme().border)
        .text_body()
        .children(asked.header.clone().map(|header| chip(header, cx)))
        .child(
            div()
                .min_w_0()
                .text_color(cx.theme().muted_foreground)
                .child(asked.question.clone()),
        )
        .child(answer(asked, cx))
        .children(asked.notes.clone().map(|notes| {
            div()
                .min_w_0()
                .italic()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(notes)
        }))
        .into_any_element()
}

/// A Question's short header as a chip.
fn chip(header: SharedString, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .self_start()
        .max_w_full()
        .px_2()
        .rounded_md()
        .bg(cx.theme().muted)
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(header)
}

/// What the user answered: a checked line for each pick, in ink, or
/// "No answer".
fn answer(asked: &Asked, cx: &App) -> AnyElement {
    if asked.picks.is_empty() {
        return pick_row(
            Icon::new(IconName::TriangleAlert)
                .xsmall()
                .text_color(cx.theme().warning),
            div()
                .italic()
                .text_color(cx.theme().foreground)
                .child(NO_ANSWER),
        );
    }
    v_flex()
        .gap_1()
        .children(asked.picks.iter().map(|pick| {
            pick_row(
                Icon::new(IconName::Check)
                    .xsmall()
                    .text_color(cx.theme().foreground),
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground)
                    .child(pick.clone()),
            )
        }))
        .into_any_element()
}

/// One line of an answer: `mark` hanging beside `words`, which wrap.
fn pick_row(mark: Icon, words: gpui::Div) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .child(
            h_flex()
                .flex_none()
                .h(px(type_ramp::BODY.line))
                .items_center()
                .child(mark),
        )
        .child(words.flex_1().min_w_0())
        .into_any_element()
}

#[cfg(test)]
mod tests;
