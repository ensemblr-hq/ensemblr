//! The agent's Questions (Concierge's `ui/question`, same owner, ADR 0102,
//! in Ensemblr's colours): one Question at a time, its options with a
//! leading cell (the number that picks it, a check once picked; a checkbox
//! when several may be picked), "Something else…" as a field, a note once
//! opened, and with several Questions a step for each and a review before
//! sending. The row the keyboard is on takes the 7% ink fill and an ink
//! edge, never a colour (blue means needs you). `keys` has the keyboard.
//!
//! Phase 12's `ask_user_question` reaches the card the same way, at its
//! limits: four Questions whose headers run to 64 characters, six options
//! and "Something else". So the steps shrink to share the strip, each cut
//! with an ellipsis, and the body scrolls the row the keyboard moves to
//! into view.

pub(super) mod form;
mod keys;

use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::timeline::QuestionItem;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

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
/// The widest a step's label grows, and the narrowest it is cut to when
/// four long headers share the strip.
const STEP_MAX: f32 = 160.;

/// The longest header a step shows whole while the card is elsewhere:
/// Claude Code's own limit for a header.
const SHORT_HEADER: usize = 12;
const STEP_MIN: f32 = 48.;

/// The body's scroll, and the step and choice it last brought into view:
/// kept beside the card while it draws, so the keyboard's row is followed
/// only when it moves, never against the user's own scrolling.
#[derive(Default)]
struct Follow {
    scroll: ScrollHandle,
    shown: Option<(Step, usize)>,
}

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
    let scroll = follow(&form, window, cx);
    let body = v_flex()
        .id("question-body")
        .min_h_0()
        .gap_1()
        .overflow_y_scroll()
        .track_scroll(&scroll);
    let body = match form.step() {
        Step::Question(_) => body.children(question(card, &form, on_card, cx)),
        Step::Review => body.child(review(&form, cx)),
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
            v_flex()
                .relative()
                .min_h_0()
                .child(body)
                .scrollbar(&scroll, ScrollbarAxis::Vertical)
                .children(more_below(&scroll, cx)),
        )
        .children(card.failed.then(|| {
            div().flex_none().child(ensemblr_ui::settings_parts::alert(
                IconName::CircleX,
                ensemblr_ui::theme::hues(cx).failed,
                words::NOT_SENT,
                cx,
            ))
        }))
        .child(div().flex_none().child(footer(card, &form, engaged, cx)))
        .into_any_element()
}

/// How tall the fade over the last visible row is, in px.
const FADE: f32 = 28.;

/// While options sit below the body's edge, a fade over its last row says
/// there is more to scroll to.
fn more_below(scroll: &ScrollHandle, cx: &App) -> Option<impl IntoElement> {
    let hidden = scroll.max_offset().y + scroll.offset().y;
    (hidden > px(1.)).then(|| {
        let surface = cx.theme().popover;
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(FADE))
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(surface.opacity(0.), 0.),
                gpui::linear_color_stop(surface, 1.),
            ))
    })
}

/// The body's scroll handle, after asking it to bring the open step's top
/// into view when the step changed, or the keyboard's choice when only it
/// moved. A choice is the body's child after the Question's text.
fn follow(
    form: &QuestionForm,
    window: &mut Window,
    cx: &mut Context<'_, AttentionCard>,
) -> ScrollHandle {
    let now = (form.step(), form.focus());
    let follow = window.use_keyed_state("question-follow", cx, |_, _| Follow::default());
    follow.update(cx, |follow, _| {
        if let Some(child) = to_show(follow.shown, now) {
            follow.scroll.scroll_to_item(child);
        }
        follow.shown = Some(now);
        follow.scroll.clone()
    })
}

/// Which of the body's children to bring into view, now that the card is
/// at `now` (its step and the keyboard's choice) after `shown`: the top
/// when the step changed, the choice when only it moved, else none.
fn to_show(shown: Option<(Step, usize)>, now: (Step, usize)) -> Option<usize> {
    let (step, choice) = shown?;
    if step != now.0 {
        Some(0)
    } else if choice != now.1 && matches!(now.0, Step::Question(_)) {
        Some(now.1 + 1)
    } else {
        None
    }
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
                    .text_body()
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
                (question.header.clone(), Some(question.question.clone())),
                Step::Question(index),
                (form.step() == Step::Question(index), answered),
                cx,
            )
        })
        .collect();
    let review = form.questions().len();
    steps.push(step(
        review,
        (words::REVIEW.get().to_owned(), None),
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
                .text_small()
                .text_color(muted)
                .child(progress),
        )
        .into_any_element()
}

/// One step: its label, secondary unless the card is on it, a check once
/// answered and an ink line under the one the card is on. A Question's
/// step shrinks to share the strip and cuts its label; its accessible name
/// is the whole header, and its tooltip the Question. The review's stays
/// whole.
fn step(
    index: usize,
    (label, asks): (String, Option<String>),
    at: Step,
    (open, answered): (bool, bool),
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let theme = cx.theme();
    let (foreground, muted) = (theme.foreground, theme.muted_foreground);
    // Every step reads as a short word title: a header too long for one
    // is "Question 2", open or not; its name and tooltip stay whole.
    let shown = if asks.is_some() && label.chars().count() > SHORT_HEADER {
        words::step_title(index)
    } else {
        label.clone()
    };
    v_flex()
        .id(("question-step", index))
        .role(gpui::Role::Tab)
        .aria_label(SharedString::from(label.clone()))
        .map(|step| match asks {
            Some(asks) => {
                let asks = SharedString::from(asks);
                step.min_w(px(STEP_MIN))
                    .max_w(px(STEP_MAX))
                    .tip(asks.clone())
            }
            None => step.flex_none(),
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
                    line.child(Icon::new(IconName::Check).size(px(12.)).flex_none())
                })
                .child(div().min_w_0().truncate().child(shown)),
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

/// The open Question as the body's children, so the body can scroll to
/// each choice: its text, its choices with "Something else" last, and the
/// note once opened.
fn question(
    card: &AttentionCard,
    form: &QuestionForm,
    lit: bool,
    cx: &mut Context<'_, AttentionCard>,
) -> Vec<AnyElement> {
    let Some((_, question, draft)) = form.current() else {
        return Vec::new();
    };
    let mut children = vec![
        div()
            .flex_none()
            .pb_3()
            .child(question_text(question, cx))
            .into_any_element(),
    ];
    children.extend(question.options.iter().enumerate().map(|(index, option)| {
        let choice = Choice {
            index,
            multi: question.multi_select,
            picked: draft.is_picked(index),
            lit: lit && form.focus() == index,
        };
        option_row(choice, &option.label, &option.description, cx)
    }));
    let other = Choice {
        index: question.options.len(),
        multi: question.multi_select,
        picked: draft.is_other_chosen(),
        lit: lit && form.is_on_other(),
    };
    children.push(other_row(card, other, cx));
    let theme = cx.theme();
    if draft.is_note_open() {
        children.extend(card.notes.as_ref().map(|notes| {
            h_flex()
                .flex_none()
                .mt_3()
                .gap_2()
                .px_3()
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
                    div().flex_1().min_w_0().child(
                        Input::new(notes)
                            .appearance(false)
                            .dense()
                            .px_0()
                            .text_body(),
                    ),
                )
                .into_any_element()
        }));
    }
    children
}

/// A Question's text, and under a multi-select one that several may be
/// picked.
fn question_text(question: &QuestionItem, cx: &App) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(div().text_heading().child(question.question.clone()))
        .when(question.multi_select, |text| {
            text.child(
                div()
                    .text_small()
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

/// The frame every choice's row shares: its leading cell, the selected
/// fill alone while the keyboard is on it, a neutral hover.
fn choice_frame(choice: Choice, cx: &App) -> gpui::Stateful<gpui::Div> {
    let hover = Fill::Hover.color(cx);
    h_flex()
        .id(("question-choice", choice.index))
        .flex_none()
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .cursor_pointer()
        .map(|row| {
            if choice.lit {
                row.border_color(gpui::transparent_black())
                    .bg(Fill::Selected.color(cx))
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
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(label.to_owned()),
                )
                .when(!description.is_empty(), |text| {
                    text.child(
                        div()
                            .text_small()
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
            div().flex_1().min_w_0().child(
                Input::new(field)
                    .appearance(false)
                    .dense()
                    .px_0()
                    .text_body(),
            )
        }))
        .into_any_element()
}

/// The cell that leads a choice: the number that picks it, filled with a
/// check once picked, or a checkbox in a multi-select Question.
fn cell(choice: Choice, cx: &App) -> AnyElement {
    let theme = cx.theme();
    // An empty checkbox is its choice's only mark, so its edge takes the
    // secondary grey: the input border is under 3:1 on the card.
    let edge = if choice.picked || choice.lit {
        theme.foreground
    } else {
        theme.muted_foreground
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
    // Every number is the same keycap, the one the hints draw; the row's
    // fill alone says which one the keyboard is on.
    frame
        .rounded(theme.radius * 0.5)
        .border_1()
        .map(|frame| {
            if choice.picked {
                frame
                    .border_color(theme.foreground)
                    .bg(theme.primary)
                    .child(check())
            } else {
                frame
                    .border_color(theme.border)
                    .bg(theme.secondary)
                    .text_small()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.secondary_foreground)
                    .child((choice.index + 1).to_string())
            }
        })
        .into_any_element()
}

/// Every Question with its answer, before sending them. A click opens the
/// Question to change its answer.
fn review(form: &QuestionForm, cx: &mut Context<'_, AttentionCard>) -> AnyElement {
    let theme = cx.theme();
    let (hover, muted) = (Fill::Quiet.color(cx), theme.muted_foreground);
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
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .child(answer),
                None => div()
                    .text_body()
                    .italic()
                    .text_color(muted)
                    .child(words::NO_ANSWER),
            };
            h_flex()
                .id(("question-review", index))
                .items_start()
                .gap_4()
                .px_3()
                .py_2()
                .rounded_lg()
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .child(
                    div()
                        .w(px(REVIEW_HEADER))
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
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_body()
                                .text_color(muted)
                                .child(question.question.clone()),
                        )
                        .child(answer)
                        .children(notes.map(|notes| {
                            div().text_small().italic().text_color(muted).child(notes)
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
    v_flex().gap_1().children(rows).into_any_element()
}

/// The footer: Add a note, the two keys that matter where the user is (or,
/// after a first Esc, what a second does), then Decline, Back and the
/// button that goes on. The hints truncate with an ellipsis, so a long
/// translation never clips mid-glyph, wraps, or runs under a button.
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
                .dense()
                .icon(Icon::new(gpui::assets::IconName::StickyNote))
                .label(words::ADD_NOTE)
                .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
                    card.armed = None;
                    card.open_note(window, cx);
                }))
        });
    let middle = if card.armed.is_some() {
        div()
            .min_w_0()
            .truncate()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .child(words::ESC_AGAIN)
            .into_any_element()
    } else if engaged {
        let hints = hints(form);
        h_flex()
            .min_w_0()
            .gap_4()
            .children(hints.into_iter().map(|(key, what)| {
                h_flex()
                    .min_w_0()
                    .gap_2()
                    .text_small()
                    .text_color(muted)
                    .child(div().flex_none().child(ensemblr_ui::parts::keycap(key, cx)))
                    .child(div().min_w_0().truncate().child(what))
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
                .child(decline_button(card.armed.is_some(), sending, cx))
                .when(back, |footer| {
                    footer.child(
                        Button::new("question-back")
                            .ghost()
                            .dense()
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
                        .dense()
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

/// Decline. Armed by a first Esc, it takes the danger tint and the
/// focus ring, so the second Esc's target is on screen, not only in the
/// hint; the ring's room is kept at rest, so arming moves nothing.
fn decline_button(armed: bool, sending: bool, cx: &mut Context<'_, AttentionCard>) -> AnyElement {
    let (danger, radius) = (cx.theme().danger, cx.theme().radius);
    let ring = ensemblr_ui::state::focus_ring(cx);
    let tint = ensemblr_ui::state::danger_tint(cx);
    let button = Button::new("question-decline")
        .dense()
        .label(words::DECLINE)
        .disabled(sending)
        .on_click(cx.listener(|card, _: &ClickEvent, _, cx| card.decline(cx)));
    let button = if armed {
        button.custom(
            ButtonCustomVariant::new(cx)
                .color(tint.hover)
                .foreground(danger)
                .hover(tint.pressed)
                .active(tint.pressed),
        )
    } else {
        button.outline()
    };
    div()
        .flex_none()
        .p(px(1.))
        .rounded(radius + px(2.))
        .border_1()
        .border_color(if armed {
            ring
        } else {
            gpui::transparent_black()
        })
        .child(button)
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

#[cfg(test)]
mod tests {
    use super::{Step, to_show};

    #[test]
    fn the_body_follows_the_keyboard_and_starts_each_step_at_its_top() {
        let first = Step::Question(0);
        assert_eq!(to_show(None, (first, 0)), None, "the first frame stays put");
        assert_eq!(to_show(Some((first, 0)), (first, 0)), None);
        assert_eq!(
            to_show(Some((first, 0)), (first, 6)),
            Some(7),
            "the seventh choice is the body's eighth child, after the text"
        );
        assert_eq!(to_show(Some((first, 6)), (Step::Question(1), 0)), Some(0));
        assert_eq!(
            to_show(Some((Step::Question(3), 1)), (Step::Review, 0)),
            Some(0)
        );
        assert_eq!(to_show(Some((Step::Review, 0)), (Step::Review, 2)), None);
    }
}
