//! What frames the open Question: the header, with a step for each Question
//! and the review when there is more than one, and the review itself.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::form::{Draft, Form, Step};
use super::{Question, QuestionCard};
use crate::focus::Reach as _;
use crate::parts::no_answer;
use crate::state::Fill;
use crate::status_mark::{self, Shape, Tone};
use crate::tooltip::Tipped as _;
use crate::type_ramp::TypeRamp as _;
use crate::words::{tr, tr_with};

/// How wide the review's column of headers is, so the questions line up.
const REVIEW_HEADER_WIDTH: f32 = 88.;

/// The least a review row's text keeps beside its header; under it the text
/// drops below the header.
const REVIEW_TEXT_ROOM: f32 = 140.;

/// How thick the line under the open step is.
const STEP_MARK: f32 = 2.;

/// The widest a step's label grows, and the narrowest it is cut to when the
/// steps share the strip.
const STEP_MAX: f32 = 160.;
const STEP_MIN: f32 = 48.;

/// The longest header a step shows whole: Claude Code's own limit for one.
const SHORT_HEADER: usize = 12;

/// The card's header. One Question: that `agent` has a question. More: a step
/// for each and the review, and how far the answers have got.
pub(super) fn header(form: &Form, agent: &str, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let diamond = status_mark::mark(Shape::NeedsYou, Tone::Needs, cx);
    if !form.has_review() {
        return h_flex()
            .gap_2()
            .child(diamond)
            .child(
                div()
                    .text_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr_with(
                        "ui-question-has-a-question",
                        &[("agent", agent.into())],
                    )),
            )
            .into_any_element();
    }
    h_flex()
        .gap_3()
        .child(diamond)
        .child(
            h_flex()
                .id("question-steps")
                .flex_1()
                .min_w_0()
                .gap_4()
                .overflow_x_scroll()
                .children(steps(form, cx)),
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
fn progress(form: &Form) -> String {
    let count = form.questions().len();
    match form.step() {
        Step::Question(index) => tr_with(
            "ui-question-progress",
            &[("index", (index + 1).into()), ("count", count.into())],
        ),
        Step::Review => {
            let answered = (0..count)
                .filter(|&index| form.draft(index).is_some_and(Draft::is_answered))
                .count();
            if answered == count {
                tr("ui-question-progress-all-answered").to_owned()
            } else {
                tr_with(
                    "ui-question-progress-answered",
                    &[("answered", answered.into()), ("count", count.into())],
                )
            }
        }
    }
}

/// A step for each Question, checked once it has an answer, then the review.
fn steps(form: &Form, cx: &mut Context<'_, QuestionCard>) -> Vec<AnyElement> {
    let mut steps: Vec<AnyElement> = form
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let answered = form.draft(index).is_some_and(Draft::is_answered);
            let at = Step::Question(index);
            step(
                index,
                Tab::Question(question),
                at,
                (form.step() == at, answered),
                cx,
            )
        })
        .collect();
    let review = form.questions().len();
    steps.push(step(
        review,
        Tab::Review,
        Step::Review,
        (form.step() == Step::Review, false),
        cx,
    ));
    steps
}

/// What a step stands for.
#[derive(Clone, Copy)]
enum Tab<'a> {
    Question(&'a Question),
    Review,
}

/// One step, the `index`th: its label, muted unless the card is on it, with a
/// check once answered and an ink line under the one the card is on. A
/// Question's step shrinks to share the strip and cuts its label; a header too
/// long for a tab reads "Question 2", while its accessible name stays whole and
/// its tooltip is the Question.
fn step(
    index: usize,
    tab: Tab<'_>,
    at: Step,
    (open, answered): (bool, bool),
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let theme = cx.theme();
    let (foreground, muted) = (theme.foreground, theme.muted_foreground);
    let (label, name): (String, String) = match tab {
        Tab::Question(question) => {
            let short =
                !question.header.is_empty() && question.header.chars().count() <= SHORT_HEADER;
            let shown = if short {
                question.header.clone()
            } else {
                tr_with("ui-question-step-title", &[("number", (index + 1).into())])
            };
            let name = if question.header.is_empty() {
                shown.clone()
            } else {
                question.header.clone()
            };
            (shown, name)
        }
        Tab::Review => {
            let review = tr("ui-question-next-review").to_owned();
            (review.clone(), review)
        }
    };
    v_flex()
        .id(("question-step", index))
        .reachable()
        .role(gpui::Role::Tab)
        .aria_label(SharedString::from(name))
        .map(|step| match tab {
            Tab::Question(question) => step
                .min_w(px(STEP_MIN))
                .max_w(px(STEP_MAX))
                .tip(SharedString::from(question.question.clone())),
            Tab::Review => step.flex_none(),
        })
        .gap_1()
        .pt(px(STEP_MARK + 2.))
        .cursor_pointer()
        .text_body()
        .map(|step| {
            if open {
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
                    line.child(Icon::new(IconName::Check).xsmall().flex_none())
                })
                .child(div().min_w_0().truncate().child(label)),
        )
        .child(
            div()
                .h(px(STEP_MARK))
                .w_full()
                .rounded_full()
                .when(open, |mark| mark.bg(foreground)),
        )
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            card.click(|form| form.go_to(at), window, cx);
        }))
        .into_any_element()
}

/// Every Question with its answer, before sending them. A click opens the
/// Question to change its answer.
pub(super) fn review(form: &Form, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let rows: Vec<AnyElement> = form
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| review_row(form, index, question, cx))
        .collect();
    v_flex().gap_1().children(rows).into_any_element()
}

/// The review's row of `question`, the `index`th: its header, text, answer and
/// note.
fn review_row(
    form: &Form,
    index: usize,
    question: &Question,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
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
            card.click(|form| form.go_to(Step::Question(index)), window, cx);
        }))
        .into_any_element()
}
