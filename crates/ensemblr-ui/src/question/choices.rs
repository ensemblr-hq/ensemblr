//! The open Question: its text, its choices with the free-text one last, the
//! preview of the choice the keyboard is on, and the note once opened.
//!
//! Each choice of a single-choice Question leads with the keycap of the number
//! that picks it, which fills with a check once picked. A multi-select one
//! leads with a checkbox and keeps the keycap at the row's end. The row the
//! keyboard is on takes the selected fill while the card has the keyboard;
//! what is picked shows in the cell alone.

use ensemblr_base::{RECOMMENDED, plain_label};
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::input::Input;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::form::{Draft, Form, Step};
use super::preview::{self, PREVIEW_HEIGHT, STACKED_PREVIEW_HEIGHT};
use super::reveal;
use super::{Choice, Keyboard, Look, Question, QuestionCard};
use crate::parts::{Dense as _, KEYCAP_HEIGHT, keycap};
use crate::state::Fill;
use crate::type_ramp::TypeRamp as _;
use crate::words::tr;

/// How wide the preview is beside the choices.
const PREVIEW_WIDTH: f32 = 320.;

/// The checkbox of a multi-select choice.
const CHECKBOX_SIZE: f32 = 16.;

/// The last choice a number key picks, and so the last to show a keycap.
const LAST_NUMBER: usize = 9;

/// What the card's body is guessed to need, so it keeps one height as the user
/// steps through the Questions: a line of question, the hint under a
/// multi-select one, an option with its description, one without, and the
/// free-text choice.
const QUESTION_LINE: f32 = 28.;
const HINT_LINE: f32 = 20.;
const OPTION_ROW: f32 = 60.;
const PLAIN_ROW: f32 = 40.;
const OTHER_ROW: f32 = 44.;
const GAP: f32 = 12.;

/// What a choice's row shows about it.
#[derive(Debug, Clone, Copy)]
struct Row {
    index: usize,
    step: Step,
    multi_select: bool,
    picked: bool,
    keyboard: Mark,
    sending: bool,
}

/// Whether the keyboard is on a choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Away,
    /// On it, so it is kept in view.
    On,
    /// On it, and the card has the keyboard, so it shows it.
    Lit,
}

/// The open Question of `form`, with the preview beside its choices or under
/// them as `look` says.
pub(super) fn question(
    card: &QuestionCard,
    form: &Form,
    look: Look,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let Some((_, question, draft)) = form.current() else {
        return div().into_any_element();
    };
    let list = choices(card, form, question, draft, look, cx);
    // A single choice previews what is picked, so the preview never describes
    // an answer other than the one given; until then, and for several choices,
    // it follows the keyboard.
    let shown = match draft.picked() {
        [picked] if !question.multi_select => *picked,
        _ => form.focus(),
    };
    let body = match preview::preview(question, shown, look.side_by_side, cx) {
        Some(preview) if look.side_by_side => h_flex()
            .items_start()
            .gap_4()
            .child(div().flex_1().min_w_0().child(list))
            .child(div().w(px(PREVIEW_WIDTH)).flex_none().child(preview))
            .into_any_element(),
        Some(preview) => v_flex()
            .gap_3()
            .child(list)
            .child(preview)
            .into_any_element(),
        None => list,
    };
    let chip = (!form.has_review() && !question.header.is_empty())
        .then(|| header_chip(&question.header, cx));
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(
                    h_flex().items_start().gap_2().children(chip).child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_heading()
                            .child(question.question.clone()),
                    ),
                )
                .when(question.multi_select, |text| {
                    text.child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr("ui-question-pick-many")),
                    )
                }),
        )
        .child(body)
        .when(draft.is_note_open(), |body| {
            body.child(note(card, look.sending, cx))
        })
        .into_any_element()
}

/// How tall the body is kept: as tall as the tallest Question's guessed
/// height, so the card doesn't jump as the user steps through them. A lone
/// Question has nothing to step to, and takes its own height.
pub(super) fn body_height(form: &Form, side_by_side: bool) -> Pixels {
    if !form.has_review() {
        return px(0.);
    }
    px(form
        .questions()
        .iter()
        .map(|question| question_height(question, side_by_side))
        .fold(0., f32::max))
}

/// The guessed height of `question`, its preview beside the choices when
/// `side_by_side`.
fn question_height(question: &Question, side_by_side: bool) -> f32 {
    let rows: f32 = question
        .options
        .iter()
        .map(|option| {
            if option.description.is_empty() {
                PLAIN_ROW
            } else {
                OPTION_ROW
            }
        })
        .sum();
    let list = rows + OTHER_ROW;
    let previewed = question
        .options
        .iter()
        .any(|option| option.preview.is_some());
    let choices = match (previewed, side_by_side) {
        (false, _) => list,
        (true, true) => list.max(PREVIEW_HEIGHT),
        (true, false) => list + GAP + STACKED_PREVIEW_HEIGHT,
    };
    let hint = if question.multi_select { HINT_LINE } else { 0. };
    QUESTION_LINE + hint + GAP + choices
}

/// A Question's header as a quiet chip, before its text.
fn header_chip(header: &str, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .mt(px(2.))
        .px_2()
        .py(px(1.))
        .rounded_md()
        .bg(cx.theme().secondary)
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(header.to_owned())
        .into_any_element()
}

/// The agent's options, then the free-text choice.
fn choices(
    card: &QuestionCard,
    form: &Form,
    question: &Question,
    draft: &Draft,
    look: Look,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let row = |index: usize, picked: bool| Row {
        index,
        step: form.step(),
        multi_select: question.multi_select,
        picked,
        keyboard: match (form.focus() == index, look.keyboard) {
            (false, _) => Mark::Away,
            (true, Keyboard::Choices) => Mark::Lit,
            (true, _) => Mark::On,
        },
        sending: look.sending,
    };
    let rows: Vec<AnyElement> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| option_row(option, row(index, draft.is_picked(index)), cx))
        .collect();
    let other = row(question.options.len(), draft.is_other_chosen());
    v_flex()
        .gap_1()
        .children(rows)
        .child(other_row(card, other, cx))
        .into_any_element()
}

/// The frame every choice's row shares: its leading cell, the selected fill
/// while the card shows the keyboard on it and a neutral hover otherwise. The
/// row the keyboard is on reports where it is drawn.
fn row_frame(row: Row, cx: &Context<'_, QuestionCard>) -> gpui::Stateful<gpui::Div> {
    let hover = Fill::Hover.color(cx);
    let card = cx.entity().downgrade();
    h_flex()
        .id(("question-choice", row.index))
        .relative()
        .when(row.keyboard != Mark::Away, |frame| {
            frame.child(reveal::marker(card, row.step, row.index))
        })
        .items_start()
        .gap_3()
        .px_3()
        .py_2()
        .rounded_lg()
        .cursor_pointer()
        .map(|frame| {
            if row.keyboard == Mark::Lit {
                frame.bg(Fill::Selected.color(cx))
            } else {
                frame.hover(move |style| style.bg(hover))
            }
        })
        .child(cell(row, cx))
}

/// The row of `option`: its label, a tag when the agent recommends it, and its
/// description.
fn option_row(option: &Choice, row: Row, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let index = row.index;
    let theme = cx.theme();
    let (secondary, muted) = (theme.secondary, theme.muted_foreground);
    row_frame(row, cx)
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            card.click(|form| form.pick(index), window, cx);
        }))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_x_2()
                        .child(
                            div()
                                .flex_grow_1()
                                .min_w_0()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .child(plain_label(&option.label).to_owned()),
                        )
                        .when(option.label.ends_with(RECOMMENDED), |label| {
                            label.child(
                                div()
                                    .flex_none()
                                    .px_2()
                                    .rounded_md()
                                    .bg(secondary)
                                    .text_small()
                                    .text_color(muted)
                                    .child(tr("ui-question-recommended")),
                            )
                        }),
                )
                .when(!option.description.is_empty(), |text| {
                    text.child(
                        div()
                            .text_small()
                            .text_color(muted)
                            .child(option.description.clone()),
                    )
                }),
        )
        .children(end_keycap(row, cx))
        .into_any_element()
}

/// The free-text choice: a row whose label is a field to type an answer of
/// one's own, lined up with the other labels.
fn other_row(card: &QuestionCard, row: Row, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let index = row.index;
    row_frame(row, cx)
        .items_center()
        .py_1()
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            card.click(|form| form.focus_on(index), window, cx);
            card.other.update(cx, |field, cx| field.focus(window, cx));
        }))
        .child(
            div().flex_1().min_w_0().child(
                Input::new(&card.other)
                    .appearance(false)
                    .dense()
                    .px_0()
                    .text_body()
                    .disabled(row.sending),
            ),
        )
        .children(end_keycap(row, cx))
        .into_any_element()
}

/// The cell that leads a choice: in a multi-select Question a checkbox, else
/// the keycap of its number, filled with a check once picked. Past the ninth
/// choice there is no number to show.
fn cell(row: Row, cx: &App) -> AnyElement {
    let theme = cx.theme();
    // An empty checkbox is its choice's only mark, so its edge takes the
    // secondary grey: the input border is under 3:1 on the card.
    let edge = if row.picked || row.keyboard == Mark::Lit {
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
        .size(px(KEYCAP_HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .justify_center();
    if row.multi_select {
        return frame
            .child(
                div()
                    .size(px(CHECKBOX_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(edge)
                    .bg(theme.background)
                    .when(row.picked, |mark| mark.bg(theme.primary).child(check())),
            )
            .into_any_element();
    }
    if row.picked {
        return frame
            .rounded(theme.radius * 0.5)
            .border_1()
            .border_color(theme.foreground)
            .bg(theme.primary)
            .child(check())
            .into_any_element();
    }
    match number(row) {
        Some(number) => keycap(number, cx).into_any_element(),
        None => frame.into_any_element(),
    }
}

/// The number that picks `row`, while a number key reaches it.
fn number(row: Row) -> Option<String> {
    (row.index < LAST_NUMBER).then(|| (row.index + 1).to_string())
}

/// The keycap at the end of a multi-select choice, whose cell is taken by its
/// checkbox.
fn end_keycap(row: Row, cx: &App) -> Option<gpui::Div> {
    number(row)
        .filter(|_| row.multi_select)
        .map(|number| keycap(number, cx))
}

/// The note on the answer, once the user opened it: a quiet field lined up
/// with the choices' labels.
fn note(card: &QuestionCard, sending: bool, cx: &App) -> AnyElement {
    h_flex()
        .gap_3()
        .px_3()
        .py_1()
        .rounded_lg()
        .bg(cx.theme().muted)
        .child(
            div()
                .size(px(KEYCAP_HEIGHT))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(Lucide::StickyNote)
                        .small()
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .child(
            div().flex_1().min_w_0().child(
                Input::new(&card.notes)
                    .appearance(false)
                    .dense()
                    .px_0()
                    .text_body()
                    .disabled(sending),
            ),
        )
        .into_any_element()
}
