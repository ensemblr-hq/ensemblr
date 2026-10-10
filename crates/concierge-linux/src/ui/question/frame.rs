//! What frames the open Question: the header with a tab for each Question
//! and the review, the review itself, and the footer with the keys and
//! the buttons.

use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::QuestionCard;
use crate::model::question::{Draft, QuestionForm, Step};
use crate::state::task::TaskModel;
use crate::ui::parts::brand;

/// How wide the review's chip column is, so the questions line up.
const REVIEW_CHIP_WIDTH: f32 = 104.;

/// The card's header: what Claude asks, and with more than one Question a
/// tab for each and for the review.
pub(super) fn header(form: &QuestionForm, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let count = form.questions().len();
    let title = if count == 1 {
        "Claude has a question".to_owned()
    } else {
        format!("Claude has {count} questions")
    };
    let lone_chip = (!form.has_review())
        .then(|| {
            form.questions()
                .first()
                .map(|question| chip(&question.header, cx))
        })
        .flatten();
    h_flex()
        .gap_2()
        .flex_wrap()
        .child(Icon::new(Lucide::MessageCircleQuestionMark).text_color(brand()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(lone_chip)
        .when(form.has_review(), |header| header.child(tabs(form, cx)))
        .into_any_element()
}

/// A tab for each Question, marked once it has an answer, then the review.
fn tabs(form: &QuestionForm, cx: &mut Context<'_, QuestionCard>) -> impl IntoElement {
    let questions: Vec<AnyElement> = form
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let answered = form.draft(index).is_some_and(Draft::is_answered);
            tab(
                index,
                question.header.clone(),
                Step::Question(index),
                form.step() == Step::Question(index),
                answered,
                cx,
            )
        })
        .collect();
    let review = tab(
        form.questions().len(),
        "Review".to_owned(),
        Step::Review,
        form.step() == Step::Review,
        false,
        cx,
    );
    h_flex().gap_1().children(questions).child(review)
}

fn tab(
    index: usize,
    label: String,
    step: Step,
    active: bool,
    answered: bool,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let theme = cx.theme();
    let hover = theme.secondary;
    h_flex()
        .id(("question-tab", index))
        .gap_1()
        .px_2()
        .py_0p5()
        .rounded_full()
        .border_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .map(|tab| {
            if active {
                tab.border_color(brand().opacity(0.5))
                    .bg(brand().opacity(0.14))
                    .text_color(brand())
            } else {
                tab.border_color(theme.border)
                    .text_color(theme.muted_foreground)
                    .hover(move |style| style.bg(hover))
            }
        })
        .when(answered, |tab| {
            tab.child(Icon::new(IconName::Check).size(px(11.)))
        })
        .child(label)
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            window.focus(&card.focus, cx);
            card.edit(|form| form.go_to(step), cx);
        }))
        .into_any_element()
}

/// A Question's header as a chip.
fn chip(header: &str, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .px_2()
        .py_0p5()
        .rounded_full()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().secondary_foreground)
        .child(header.to_owned())
        .into_any_element()
}

/// Every Question with its answer, before sending them. A click opens the
/// Question to change its answer.
pub(super) fn review(form: &QuestionForm, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let rows: Vec<AnyElement> = form
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let theme = cx.theme();
            let hover = theme.secondary;
            let answer = form.summary(index);
            let notes = form
                .draft(index)
                .map(|draft| draft.notes().trim().to_owned())
                .filter(|notes| !notes.is_empty());
            h_flex()
                .id(("question-review", index))
                .items_start()
                .gap_3()
                .px_2p5()
                .py_2()
                .rounded_lg()
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .child(
                    h_flex()
                        .w(px(REVIEW_CHIP_WIDTH))
                        .flex_none()
                        .child(chip(&question.header, cx)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(question.question.clone()),
                        )
                        .child(match answer {
                            Some(answer) => div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(answer),
                            None => div()
                                .text_sm()
                                .italic()
                                .text_color(theme.warning)
                                .child("No answer"),
                        })
                        .children(notes.map(|notes| {
                            h_flex()
                                .gap_1p5()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(Icon::new(Lucide::StickyNote).size(px(12.)))
                                .child(notes)
                        })),
                )
                .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
                    window.focus(&card.focus, cx);
                    card.edit(|form| form.go_to(Step::Question(index)), cx);
                }))
                .into_any_element()
        })
        .collect();
    v_flex()
        .gap_1()
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Review your answers"),
        )
        .children(rows)
        .into_any_element()
}

/// The keys to use, then Decline, Back and the button that goes on.
pub(super) fn footer(
    form: &QuestionForm,
    sending: bool,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let back = match form.step() {
        Step::Question(0) => None,
        Step::Question(_) | Step::Review => Some(
            Button::new("question-back")
                .ghost()
                .small()
                .label("Back")
                .disabled(sending)
                .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
                    window.focus(&card.focus, cx);
                    card.edit(|form| form.step_by(-1), cx);
                })),
        ),
    };
    h_flex()
        .gap_1()
        .pt_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(keys(form)),
        )
        .child(
            Button::new("question-decline")
                .ghost()
                .small()
                .label("Decline")
                .disabled(sending)
                .tooltip("Tell Claude you'd rather not answer")
                .on_click(cx.listener(|card, _: &ClickEvent, _, cx| {
                    card.model.update(cx, TaskModel::decline_questions);
                })),
        )
        .children(back)
        .child(
            Button::new("question-next")
                .primary()
                .small()
                .label(next_label(form))
                .loading(sending)
                .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
                    window.focus(&card.focus, cx);
                    card.model.update(cx, TaskModel::confirm_answers);
                })),
        )
        .into_any_element()
}

/// What the button that goes on says: where Enter goes from here.
fn next_label(form: &QuestionForm) -> &'static str {
    match form.step() {
        Step::Review => "Send answers",
        Step::Question(index) if index + 1 < form.questions().len() => "Next",
        Step::Question(_) if form.has_review() => "Review",
        Step::Question(_) => "Send answer",
    }
}

/// The keys that work where the prompt is.
fn keys(form: &QuestionForm) -> String {
    let Some((_, question, _)) = form.current() else {
        return "Enter sends · ← back · Esc declines".to_owned();
    };
    let last = question.options.len() + 1;
    let pick = if question.multi_select {
        format!("1–{last} or Space toggle")
    } else {
        format!("1–{last} pick")
    };
    let steps = if form.has_review() {
        " · ←→ questions"
    } else {
        ""
    };
    let enter = match next_label(form) {
        "Next" | "Review" => "Enter next",
        _ => "Enter sends",
    };
    format!("{pick} · ↑↓ move · {enter} · N note{steps} · Esc declines")
}
