//! What frames the open Question: the header, with a step for each Question
//! and the review when there is more than one, the review itself, and the
//! line that says an answer didn't go out.

use ensemblr_ui::icon_size::Row as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::Sizable as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::QuestionCard;
use crate::model::question::{Answers as _, Draft, QuestionForm, Step};
use crate::ui::keyboard::Reach as _;
use crate::ui::parts::{brand, no_answer};
use crate::words::{tr, tr_with};

/// How wide the review's column of headers is, so the questions line up.
const REVIEW_HEADER_WIDTH: f32 = 88.;

/// The least a review row's text keeps beside its header; under it the text
/// drops below the header.
const REVIEW_TEXT_ROOM: f32 = 140.;

/// How thick the line under the step the card is on is.
const STEP_MARK: f32 = 2.;

/// The card's header. One Question: that `agent` has a question. More: a
/// step for each and the review, and how far the answers have got.
pub(super) fn header(
    form: &QuestionForm,
    agent: &str,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let icon = Icon::new(Lucide::MessageCircleQuestionMark)
        .medium()
        .text_color(muted);
    if !form.has_review() {
        return h_flex()
            .gap_2()
            .child(icon)
            .child(
                div()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(muted)
                    .child(tr_with(
                        "question-has-a-question",
                        &[("agent", agent.into())],
                    )),
            )
            .into_any_element();
    }
    h_flex()
        .items_center()
        .gap_4()
        .child(icon.flex_none())
        .child(
            div()
                .id("question-steps")
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                .child(steps(form, cx)),
        )
        .child(
            div()
                .flex_none()
                .text_small()
                .text_color(muted)
                .child(progress(form)),
        )
        .into_any_element()
}

/// Where the user is: the Question of how many, or how many are answered.
fn progress(form: &QuestionForm) -> String {
    let count = form.questions().len();
    match form.step() {
        Step::Question(index) => tr_with(
            "question-progress",
            &[("index", (index + 1).into()), ("count", count.into())],
        ),
        Step::Review => {
            let answered = (0..count)
                .filter(|&index| form.draft(index).is_some_and(Draft::is_answered))
                .count();
            if answered == count {
                tr("question-progress-all-answered").to_owned()
            } else {
                tr_with(
                    "question-progress-answered",
                    &[("answered", answered.into()), ("count", count.into())],
                )
            }
        }
    }
}

/// A step for each Question, checked once it has an answer, then the review.
fn steps(form: &QuestionForm, cx: &mut Context<'_, QuestionCard>) -> impl IntoElement {
    let mut steps: Vec<AnyElement> = form
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let answered = form.draft(index).is_some_and(Draft::is_answered);
            let at = Step::Question(index);
            let label = question.header.clone();
            step(index, label, at, form.step() == at, answered, cx)
        })
        .collect();
    let review = form.questions().len();
    steps.push(step(
        review,
        tr("question-next-review").to_owned(),
        Step::Review,
        form.step() == Step::Review,
        false,
        cx,
    ));
    h_flex().flex_none().gap_4().children(steps)
}

/// One step: its label, muted unless the card is on it, with a check once
/// answered and a line in the accent under the one the card is on.
fn step(
    index: usize,
    label: String,
    at: Step,
    active: bool,
    answered: bool,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let theme = cx.theme();
    let (foreground, muted) = (theme.foreground, theme.muted_foreground);
    v_flex()
        .id(("question-tab", index))
        .reachable()
        .gap_1()
        .pt(px(STEP_MARK + 4.))
        .cursor_pointer()
        .text_body()
        .map(|step| {
            if active {
                step.font_weight(FontWeight::MEDIUM).text_color(foreground)
            } else {
                step.text_color(muted)
                    .hover(move |style| style.text_color(foreground))
            }
        })
        .child(
            h_flex()
                .gap_1()
                .when(answered, |line| {
                    line.child(Icon::new(IconName::Check).xsmall())
                })
                .child(label),
        )
        .child(
            div()
                .h(px(STEP_MARK))
                .w_full()
                .rounded_full()
                .when(active, |mark| mark.bg(brand(cx))),
        )
        .tip(tr("question-steps-tip"))
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            window.focus(&card.focus, cx);
            card.armed = None;
            card.edit(|form| form.go_to(at), cx);
        }))
        .into_any_element()
}

/// Every Question with its answer, before sending them. A click opens the
/// Question to change its answer.
pub(super) fn review(form: &QuestionForm, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let rows: Vec<AnyElement> = (0..form.questions().len())
        .map(|index| review_row(form, index, cx))
        .collect();
    v_flex().gap_1().children(rows).into_any_element()
}

fn review_row(form: &QuestionForm, index: usize, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let Some(question) = form.questions().get(index) else {
        return div().into_any_element();
    };
    let theme = cx.theme();
    let (hover, muted) = (Fill::Quiet.color(cx), theme.muted_foreground);
    let notes = form
        .draft(index)
        .map(|draft| draft.notes().trim().to_owned())
        .filter(|notes| !notes.is_empty());
    h_flex()
        .id(("question-review", index))
        .flex_wrap()
        .items_start()
        .gap_x_4()
        .gap_y_1()
        .px_3()
        .py_2()
        .rounded_lg()
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(
            div()
                .w(px(REVIEW_HEADER_WIDTH))
                .flex_none()
                .pt(px(1.))
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .truncate()
                .child(question.header.clone()),
        )
        .child(
            v_flex()
                .flex_grow_1()
                .flex_basis(px(REVIEW_TEXT_ROOM))
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_body()
                        .text_color(muted)
                        .child(question.question.clone()),
                )
                .child(match form.summary(index) {
                    Some(answer) => div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(answer)
                        .into_any_element(),
                    None => no_answer(cx),
                })
                .children(
                    notes.map(|notes| div().text_small().italic().text_color(muted).child(notes)),
                ),
        )
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            window.focus(&card.focus, cx);
            card.armed = None;
            card.edit(|form| form.go_to(Step::Question(index)), cx);
        }))
        .into_any_element()
}

/// The answers didn't reach Claude; they stay for another try.
pub(super) fn failure(cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .rounded_lg()
        .bg(cx.theme().danger.opacity(0.08))
        .text_body()
        // Red text on its own tint reads too faintly in light mode; the
        // icon carries the colour.
        .text_color(cx.theme().foreground)
        .child(
            Icon::new(IconName::CircleAlert)
                .small()
                .flex_none()
                .text_color(cx.theme().danger),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(tr("question-send-failed")),
        )
        .into_any_element()
}
