//! The agent's Questions (Concierge's `ui/question`, same owner, ADR 0102,
//! in Ensemblr's colours): one Question at a time, its options with a
//! leading cell (the number that picks it, a check once picked; a checkbox
//! when several may be picked), "Something else…" as a field, a note once
//! opened, and with several Questions a step for each and a review before
//! sending. The row the keyboard is on takes the 7% ink fill and an ink
//! edge, never a colour (blue means needs you). `keys` has the keyboard.

pub(super) mod form;
mod keys;

use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::timeline::QuestionItem;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::AttentionCard;
use crate::strings::chat::timeline::{self as words, Next};
use crate::ui::chat::timeline::row;
use crate::ui::status_mark::status_mark;
use form::{Answers as _, Draft, QuestionForm, Step};

/// How much of the window's height the card leaves to the timeline, and
/// the least it keeps for itself.
const WINDOW_ROOM: f32 = 200.;
const LEAST_HEIGHT: f32 = 240.;
/// A choice's leading cell, and the checkbox in it.
const CELL: f32 = 18.;
const CHECKBOX: f32 = 16.;
/// The review's column of headers.
const REVIEW_HEADER: f32 = 88.;
/// How thick the line under the open step is.
const STEP_MARK: f32 = 2.;

/// The card for the Questions that wait.
pub(super) fn card(
    card: &AttentionCard,
    window: &mut Window,
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let Some(form) = card.form.clone() else {
        return gpui::Empty.into_any_element();
    };
    let agent = card.agent(cx);
    let typing = keys::typing(card, window, cx);
    let on_card = card.focus.is_focused(window)
        || card
            .other
            .as_ref()
            .is_some_and(|other| other.read(cx).focus_handle(cx).is_focused(window));
    let engaged = on_card || typing;
    let body = match form.step() {
        Step::Question(_) => question(card, &form, on_card, cx),
        Step::Review => review(&form, cx),
    };
    let most = (window.viewport_size().height - px(WINDOW_ROOM)).max(px(LEAST_HEIGHT));
    let title = words::has_a_question(agent);
    ensemblr_ui::parts::attention_card(cx)
        .id("questions")
        .key_context("QuestionCard")
        .track_focus(&card.focus)
        .role(gpui::Role::Dialog)
        .aria_label(SharedString::from(title))
        .on_key_down(cx.listener(AttentionCard::on_key_down))
        .capture_action(cx.listener(AttentionCard::on_field_up))
        .capture_action(cx.listener(AttentionCard::on_field_down))
        .capture_action(cx.listener(AttentionCard::on_field_enter))
        .capture_action(cx.listener(AttentionCard::on_field_escape))
        .w_full()
        .max_h(most)
        .child(div().flex_none().child(header(&form, agent, cx)))
        .child(
            div()
                .id("question-body")
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
        .children(
            card.failed
                .then(|| div().flex_none().text_sm().child(words::NOT_SENT)),
        )
        .child(div().flex_none().child(footer(card, &form, engaged, cx)))
        .into_any_element()
}

/// The header: with one Question, who asks; with more, a step for each and
/// the review, and how far the answers got.
fn header(
    form: &QuestionForm,
    agent: Option<ensemblr_core::HarnessId>,
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let mark = status_mark(
        Mark::NeedsYou {
            why: NeedsYou::Question,
        },
        cx,
    )
    .into_any_element();
    if !form.has_review() {
        return h_flex()
            .gap_2()
            .child(mark)
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words::has_a_question(agent)),
            )
            .into_any_element();
    }
    let progress = match form.step() {
        Step::Question(index) => words::position(index, form.questions().len()),
        Step::Review => {
            let answered = (0..form.questions().len())
                .filter(|&index| form.draft(index).is_some_and(Draft::is_answered))
                .count();
            words::answered_count(answered, form.questions().len())
        }
    };
    let mut steps: Vec<AnyElement> = form
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let answered = form.draft(index).is_some_and(Draft::is_answered);
            step(
                index,
                question.header.clone(),
                Step::Question(index),
                (form.step() == Step::Question(index), answered),
                cx,
            )
        })
        .collect();
    let review = form.questions().len();
    steps.push(step(
        review,
        words::REVIEW.to_owned(),
        Step::Review,
        (form.step() == Step::Review, false),
        cx,
    ));
    h_flex()
        .gap_3()
        .child(mark)
        .child(
            h_flex()
                .id("question-steps")
                .flex_1()
                .min_w_0()
                .gap_4()
                .overflow_x_scroll()
                .children(steps),
        )
        .child(
            row::tabular(div())
                .flex_none()
                .text_size(px(12.))
                .text_color(muted)
                .child(progress),
        )
        .into_any_element()
}

/// One step: its label, secondary unless the card is on it, a check once
/// answered and an ink line under the one the card is on.
fn step(
    index: usize,
    label: String,
    at: Step,
    (open, answered): (bool, bool),
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let theme = cx.theme();
    let (foreground, muted) = (theme.foreground, theme.muted_foreground);
    v_flex()
        .id(("question-step", index))
        .flex_none()
        .gap_1()
        .pt(px(STEP_MARK + 2.))
        .cursor_pointer()
        .text_sm()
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
                    line.child(Icon::new(IconName::Check).size(px(12.)))
                })
                .child(label),
        )
        .child(
            div()
                .h(px(STEP_MARK))
                .w_full()
                .rounded_full()
                .when(open, |mark| mark.bg(foreground)),
        )
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            window.focus(&card.focus, cx);
            card.armed = None;
            card.edit(|form| form.go_to(at), cx);
        }))
        .into_any_element()
}

/// The open Question: its text, its choices with "Something else" last,
/// and the note once opened.
fn question(
    card: &AttentionCard,
    form: &QuestionForm,
    lit: bool,
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let Some((_, question, draft)) = form.current() else {
        return gpui::Empty.into_any_element();
    };
    let rows: Vec<AnyElement> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let choice = Choice {
                index,
                multi: question.multi_select,
                picked: draft.is_picked(index),
                lit: lit && form.focus() == index,
            };
            option_row(choice, &option.label, &option.description, cx)
        })
        .collect();
    let other = Choice {
        index: question.options.len(),
        multi: question.multi_select,
        picked: draft.is_other_chosen(),
        lit: lit && form.is_on_other(),
    };
    let other = other_row(card, other, cx);
    let theme = cx.theme();
    v_flex()
        .gap_3()
        .child(question_text(question, cx))
        .child(v_flex().gap_0p5().children(rows).child(other))
        .when(draft.is_note_open(), |body| {
            body.children(card.notes.as_ref().map(|notes| {
                h_flex()
                    .gap_2p5()
                    .px_2p5()
                    .py_1()
                    .rounded_lg()
                    .bg(theme.muted)
                    .child(
                        div().w(px(CELL)).flex().justify_center().child(
                            Icon::new(gpui::assets::IconName::StickyNote)
                                .size(px(14.))
                                .text_color(theme.muted_foreground),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(notes).appearance(false).small().px_0().text_sm()),
                    )
            }))
        })
        .into_any_element()
}

/// A Question's text, and under a multi-select one that several may be
/// picked.
fn question_text(question: &QuestionItem, cx: &App) -> impl IntoElement {
    v_flex()
        .gap_0p5()
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(question.question.clone()),
        )
        .when(question.multi_select, |text| {
            text.child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(words::PICK_SEVERAL),
            )
        })
}

/// What a choice's row shows about it.
#[derive(Debug, Clone, Copy)]
struct Choice {
    index: usize,
    multi: bool,
    picked: bool,
    /// The keyboard is on it, and the card has the keyboard.
    lit: bool,
}

/// The frame every choice's row shares: its leading cell, the 7% ink fill
/// and an ink edge while the keyboard is on it, a neutral hover.
fn choice_frame(choice: Choice, cx: &App) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let hover = theme.list_hover;
    h_flex()
        .id(("question-choice", choice.index))
        .items_start()
        .gap_2p5()
        .px_2p5()
        .py(px(7.))
        .rounded_lg()
        .border_1()
        .cursor_pointer()
        .map(|row| {
            if choice.lit {
                row.border_color(theme.foreground.opacity(0.35))
                    .bg(theme.list_active)
            } else {
                row.border_color(gpui::transparent_black())
                    .hover(move |style| style.bg(hover))
            }
        })
        .child(cell(choice, cx))
}

fn option_row(
    choice: Choice,
    label: &str,
    description: &str,
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let index = choice.index;
    let muted = cx.theme().muted_foreground;
    choice_frame(choice, cx)
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            window.focus(&card.focus, cx);
            card.armed = None;
            card.edit(|form| form.pick(index), cx);
        }))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(label.to_owned()),
                )
                .when(!description.is_empty(), |text| {
                    text.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(muted)
                            .child(description.to_owned()),
                    )
                }),
        )
        .into_any_element()
}

/// "Something else": a row whose label is a field to type an answer of
/// one's own, lined up with the other labels.
fn other_row(
    card: &AttentionCard,
    choice: Choice,
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let other = choice.index;
    choice_frame(choice, cx)
        .items_center()
        .py_1()
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            card.armed = None;
            card.edit(|form| form.focus_on(other), cx);
            if let Some(field) = &card.other {
                field.update(cx, |field, cx| field.focus(window, cx));
            }
        }))
        .children(card.other.as_ref().map(|field| {
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(field).appearance(false).small().px_0().text_sm())
        }))
        .into_any_element()
}

/// The cell that leads a choice: the number that picks it, filled with a
/// check once picked, or a checkbox in a multi-select Question.
fn cell(choice: Choice, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let edge = if choice.picked || choice.lit {
        theme.foreground
    } else {
        theme.input
    };
    let check = || {
        Icon::new(IconName::Check)
            .size(px(12.))
            .text_color(theme.primary_foreground)
    };
    let frame = div()
        .size(px(CELL))
        .mt(px(1.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center();
    if choice.multi {
        return frame
            .child(
                div()
                    .size(px(CHECKBOX))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(edge)
                    .bg(theme.background)
                    .when(choice.picked, |frame| {
                        frame.bg(theme.primary).child(check())
                    }),
            )
            .into_any_element();
    }
    frame
        .rounded(px(4.))
        .border_1()
        .border_color(edge)
        .map(|frame| {
            if choice.picked {
                frame.bg(theme.primary).child(check())
            } else {
                frame
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(11.))
                    .text_color(if choice.lit {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .child((choice.index + 1).to_string())
            }
        })
        .into_any_element()
}

/// Every Question with its answer, before sending them. A click opens the
/// Question to change its answer.
fn review(form: &QuestionForm, cx: &mut Context<'_, AttentionCard>) -> AnyElement {
    let theme = cx.theme();
    let (hover, muted) = (theme.list_hover, theme.muted_foreground);
    let rows: Vec<AnyElement> = form
        .questions()
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let notes = form
                .draft(index)
                .map(|draft| draft.notes().trim().to_owned())
                .filter(|notes| !notes.is_empty());
            let answer = match form.summary(index) {
                Some(answer) => div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(answer),
                None => div()
                    .text_sm()
                    .italic()
                    .text_color(muted)
                    .child(words::NO_ANSWER),
            };
            h_flex()
                .id(("question-review", index))
                .items_start()
                .gap_4()
                .px_2p5()
                .py_2()
                .rounded_lg()
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .child(
                    div()
                        .w(px(REVIEW_HEADER))
                        .flex_none()
                        .pt(px(1.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(muted)
                        .truncate()
                        .child(question.header.clone()),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .text_color(muted)
                                .child(question.question.clone()),
                        )
                        .child(answer)
                        .children(notes.map(|notes| {
                            div()
                                .text_size(px(12.))
                                .italic()
                                .text_color(muted)
                                .child(notes)
                        })),
                )
                .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
                    window.focus(&card.focus, cx);
                    card.armed = None;
                    card.edit(|form| form.go_to(Step::Question(index)), cx);
                }))
                .into_any_element()
        })
        .collect();
    v_flex().gap_0p5().children(rows).into_any_element()
}

/// The footer: Add a note, the two keys that matter where the user is (or,
/// after a first Esc, what a second does), then Decline, Back and the
/// button that goes on.
fn footer(
    card: &AttentionCard,
    form: &QuestionForm,
    engaged: bool,
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let sending = card.answering.is_some();
    let next = next(form);
    let note = form
        .current()
        .filter(|(_, _, draft)| !draft.is_note_open())
        .map(|_| {
            Button::new("question-add-note")
                .ghost()
                .small()
                .icon(Icon::new(gpui::assets::IconName::StickyNote))
                .label(words::ADD_NOTE)
                .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
                    card.armed = None;
                    card.open_note(window, cx);
                }))
        });
    let middle = if card.armed.is_some() {
        div()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .child(words::ESC_AGAIN)
            .into_any_element()
    } else if engaged {
        let hints = hints(form);
        h_flex()
            .gap_4()
            .children(hints.into_iter().map(|(key, what)| {
                h_flex()
                    .flex_none()
                    .gap_1p5()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(ensemblr_ui::parts::keycap(key, cx))
                    .child(what)
            }))
            .into_any_element()
    } else {
        div().into_any_element()
    };
    let back = !matches!(form.step(), Step::Question(0));
    h_flex()
        .flex_wrap()
        .gap_x_2()
        .gap_y_1()
        .children(note)
        .child(
            div()
                .flex_1()
                .min_w(px(96.))
                .overflow_hidden()
                .child(middle),
        )
        .child(
            h_flex()
                .flex_none()
                .gap_2()
                .child(
                    Button::new("question-decline")
                        .outline()
                        .small()
                        .label(words::DECLINE)
                        .disabled(sending)
                        .on_click(cx.listener(|card, _: &ClickEvent, _, cx| card.decline(cx))),
                )
                .when(back, |footer| {
                    footer.child(
                        Button::new("question-back")
                            .ghost()
                            .small()
                            .label(words::BACK)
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
                        .label(words::next(next))
                        .loading(sending)
                        .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
                            window.focus(&card.focus, cx);
                            card.armed = None;
                            card.confirm(cx);
                        })),
                ),
        )
        .into_any_element()
}

/// Where the button that goes on, and Enter, go from here.
fn next(form: &QuestionForm) -> Next {
    match form.step() {
        Step::Review => Next::SendAll,
        Step::Question(index) if index + 1 < form.questions().len() => Next::Question,
        Step::Question(_) if form.has_review() => Next::Review,
        Step::Question(_) => Next::SendOne,
    }
}

/// The two key hints: how to choose here, and where Enter goes.
fn hints(form: &QuestionForm) -> Vec<(String, &'static str)> {
    let enter = ("↵".to_owned(), words::enter_hint(next(form)));
    match form.current() {
        Some((_, question, _)) => vec![
            words::choose_hint(question.options.len() + 1, question.multi_select),
            enter,
        ],
        None => vec![enter],
    }
}

impl AttentionCard {
    /// Opens the open Question's note and gives its field the keyboard.
    fn open_note(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let open = self
            .form
            .as_ref()
            .is_some_and(|form| form.current().is_some());
        if open {
            self.edit(QuestionForm::open_note, cx);
            if let Some(notes) = &self.notes {
                notes.update(cx, |field, cx| field.focus(window, cx));
            }
        }
        open
    }
}
