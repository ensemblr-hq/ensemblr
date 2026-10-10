//! What frames the open Question: the header with a tab for each Question
//! and the review, the review itself, the line that says an answer didn't
//! go out, and the footer with the note button, the keys to use and the
//! buttons.

use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::tooltip::Tooltip;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::choices::header_chip;
use super::{Look, Placement, QuestionCard};
use crate::model::question::{Draft, QuestionForm, Step};
use crate::state::task::TaskModel;
use crate::ui::parts::{brand, brand_text, keycap, no_answer};

/// How wide the review's chip column is, so the questions line up.
const REVIEW_CHIP_WIDTH: f32 = 104.;

/// What the footer's other parts are guessed to take, so the key hints
/// that don't fit beside them can be left out: the card's padding, the
/// note button, a button's padding, a character of a button's label, a
/// character of a key or of a hint, and the space between two hints.
const CARD_PADDING: f32 = 26.;
const NOTE_BUTTON: f32 = 124.;
const BUTTON_PADDING: f32 = 30.;
const BUTTON_CHAR: f32 = 7.5;
const KEY_CHAR: f32 = 7.5;
const HINT_CHAR: f32 = 6.5;
const HINT_GAP: f32 = 20.;

/// The card's header: how many Questions Claude asks, or that this is the
/// review, and with more than one Question a tab for each and the review.
pub(super) fn header(form: &QuestionForm, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let count = form.questions().len();
    let title = match (form.step(), count) {
        (Step::Review, _) => "Review your answers".to_owned(),
        (_, 1) => "Claude has a question".to_owned(),
        (_, count) => format!("Claude has {count} questions"),
    };
    h_flex()
        .gap_2()
        .flex_wrap()
        .child(
            Icon::new(Lucide::MessageCircleQuestionMark)
                .size(px(16.))
                .text_color(brand()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(title),
        )
        .when(form.has_review(), |header| header.child(tabs(form, cx)))
        .into_any_element()
}

/// A tab for each Question, marked once it has an answer, then the review.
fn tabs(form: &QuestionForm, cx: &mut Context<'_, QuestionCard>) -> impl IntoElement {
    let mut tabs: Vec<AnyElement> = form
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let answered = form.draft(index).is_some_and(Draft::is_answered);
            let step = Step::Question(index);
            let label = question.header.clone();
            tab(index, label, step, form.step() == step, answered, cx)
        })
        .collect();
    let review = form.questions().len();
    tabs.push(tab(
        review,
        "Review".to_owned(),
        Step::Review,
        form.step() == Step::Review,
        false,
        cx,
    ));
    h_flex().gap_1().children(tabs)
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
    let lit = brand_text(cx);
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
                    .text_color(lit)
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
        .tooltip(|window, cx| {
            Tooltip::new("← → or Tab move between the questions").build(window, cx)
        })
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            window.focus(&card.focus, cx);
            card.armed = None;
            card.edit(|form| form.go_to(step), cx);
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
    let hover = theme.secondary;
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
                .child(header_chip(&question.header, cx)),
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
                .child(match form.summary(index) {
                    Some(answer) => div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(answer)
                        .into_any_element(),
                    None => no_answer(cx),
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
            card.armed = None;
            card.edit(|form| form.go_to(Step::Question(index)), cx);
        }))
        .into_any_element()
}

/// The answers didn't reach Claude; they stay for another try.
pub(super) fn failure(cx: &App) -> AnyElement {
    h_flex()
        .gap_2()
        .text_sm()
        .text_color(cx.theme().danger)
        .child(Icon::new(IconName::CircleAlert).small())
        .child("Couldn't send your answers. Try again.")
        .into_any_element()
}

/// The note button, the keys that fit, then Decline, Back and the button
/// that goes on. After a first Esc the keys give way to what a second one
/// does.
pub(super) fn footer(
    form: &QuestionForm,
    look: Look,
    sending: bool,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let note = form
        .current()
        .filter(|(_, _, draft)| !draft.is_note_open())
        .map(|_| note_button(cx));
    let back = !matches!(form.step(), Step::Question(0));
    let next = next_label(form);
    let reserved = CARD_PADDING
        + if note.is_some() { NOTE_BUTTON } else { 0. }
        + button_width("Decline")
        + if back { button_width("Back") } else { 0. }
        + button_width(next);
    let middle = if look.armed {
        div()
            .text_xs()
            .text_color(cx.theme().danger)
            .child("Press Esc again to decline")
            .into_any_element()
    } else {
        let hints = fitting(
            hints(form, look.placement),
            f32::from(look.width) - reserved,
        );
        h_flex()
            .gap_3()
            .children(hints.into_iter().map(|(key, what)| hint(key, what, cx)))
            .into_any_element()
    };
    h_flex()
        .gap_1()
        .pt_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .children(note)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .pl_1()
                .child(middle),
        )
        .child(
            Button::new("question-decline")
                .outline()
                .small()
                .label("Decline")
                .when(look.armed, ButtonVariants::danger)
                .disabled(sending)
                .tooltip("Tell Claude you'd rather not answer")
                .on_click(cx.listener(|card, _: &ClickEvent, _, cx| {
                    card.armed = None;
                    card.model.update(cx, TaskModel::decline_questions);
                })),
        )
        .when(back, |footer| {
            footer.child(
                Button::new("question-back")
                    .ghost()
                    .small()
                    .label("Back")
                    .disabled(sending)
                    .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
                        window.focus(&card.focus, cx);
                        card.armed = None;
                        card.edit(|form| form.step_by(-1), cx);
                    })),
            )
        })
        .child(
            Button::new("question-next")
                .primary()
                .small()
                .label(next)
                .loading(sending)
                .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
                    window.focus(&card.focus, cx);
                    card.armed = None;
                    card.model.update(cx, TaskModel::confirm_answers);
                })),
        )
        .into_any_element()
}

/// "Add a note", with the key that opens it.
fn note_button(cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let hover = cx.theme().secondary;
    h_flex()
        .id("question-add-note")
        .flex_none()
        .gap_1p5()
        .px_2()
        .py_1()
        .rounded_md()
        .text_sm()
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(Icon::new(Lucide::StickyNote).size(px(14.)))
        .child("Add a note")
        .child(keycap("N", cx))
        .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
            card.armed = None;
            card.open_note(window, cx);
        }))
        .into_any_element()
}

fn hint(key: String, what: String, cx: &App) -> AnyElement {
    h_flex()
        .flex_none()
        .gap_1()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(keycap(key, cx))
        .child(what)
        .into_any_element()
}

/// A key and what it does.
type Hint = (String, String);

/// The keys that work where the prompt is, the one that leaves last.
fn hints(form: &QuestionForm, placement: Placement) -> Vec<Hint> {
    let hint = |key: &str, what: &str| (key.to_owned(), what.to_owned());
    let escape = match placement {
        Placement::MainWindow => hint("Esc", "decline"),
        Placement::QuickPanel => hint("Esc", "close"),
    };
    let Some((index, question, _)) = form.current() else {
        return vec![hint("Enter", "send"), hint("←", "back"), escape];
    };
    let numbers = format!("1-{}", (question.options.len() + 1).min(9));
    let pick = if question.multi_select {
        "toggle"
    } else if form.number_moves_on() {
        "pick and continue"
    } else {
        "pick"
    };
    let goes_on = index + 1 < form.questions().len() || form.has_review();
    vec![
        (numbers, pick.to_owned()),
        hint("↑↓", "move"),
        hint("Enter", if goes_on { "next" } else { "send" }),
        escape,
    ]
}

/// The hints that fit in `room`, dropping them from the front so the last,
/// the way out, always stays.
fn fitting(hints: Vec<Hint>, room: f32) -> Vec<Hint> {
    let mut used = 0.;
    let mut kept: Vec<Hint> = hints
        .into_iter()
        .rev()
        .enumerate()
        .take_while(|(n, (key, what))| {
            used += hint_width(key, what);
            *n == 0 || used <= room
        })
        .map(|(_, hint)| hint)
        .collect();
    kept.reverse();
    kept
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a hint is a few characters long"
)]
fn hint_width(key: &str, what: &str) -> f32 {
    key.chars().count() as f32 * KEY_CHAR + what.chars().count() as f32 * HINT_CHAR + HINT_GAP
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a button's label is a few characters long"
)]
fn button_width(label: &str) -> f32 {
    label.chars().count() as f32 * BUTTON_CHAR + BUTTON_PADDING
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

#[cfg(test)]
mod tests {
    use super::{Hint, fitting};

    fn hints() -> Vec<Hint> {
        [
            ("1-4", "pick and continue"),
            ("↑↓", "move"),
            ("Enter", "next"),
            ("Esc", "decline"),
        ]
        .map(|(key, what)| (key.to_owned(), what.to_owned()))
        .to_vec()
    }

    fn keys(room: f32) -> Vec<String> {
        fitting(hints(), room)
            .into_iter()
            .map(|(key, _)| key)
            .collect()
    }

    #[test]
    fn hints_that_dont_fit_go_from_the_front_and_esc_stays() {
        assert_eq!(keys(1_000.).len(), 4);
        assert_eq!(keys(250.), ["↑↓", "Enter", "Esc"]);
        assert_eq!(keys(0.), ["Esc"]);
    }
}
