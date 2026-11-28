//! The open Question: its text, its choices with "Other" last, the preview
//! of the choice the keyboard is on, and the note once opened.
//!
//! Each choice leads with one cell. In a single choice the cell holds the
//! number that picks it and fills with a check once picked; in a
//! multi-select one it is a checkbox, and the number sits quietly at the
//! row's end. The accent marks only what the user acts on: the row the
//! keyboard is on, while the card itself has the keyboard, and the picked
//! cells.

use concierge_client::{Question, QuestionOption};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::state::Fill;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled, div, px,
};
use gpui_component::Sizable as _;
use gpui_component::input::Input;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::preview::{self, PREVIEW_HEIGHT, STACKED_PREVIEW_HEIGHT};
use super::reveal;
use super::{Look, QuestionCard};
use crate::model::question::{Draft, QuestionForm, Step};
use crate::ui::parts::{brand, brand_text};
use crate::words::tr;

/// How wide the preview is beside the choices.
const PREVIEW_WIDTH: f32 = 320.;

/// The side of the cell that leads each choice, and of the checkbox in it.
const CELL_SIZE: f32 = 20.;
const CHECKBOX_SIZE: f32 = 16.;

/// The dot a picked radio holds.
const RADIO_DOT: f32 = 8.;

/// What the card's body is guessed to need, so it keeps one height as the
/// user steps through the Questions: a line of question, the hint under a
/// multi-select one, an option with its description, an option without,
/// and "Other".
const QUESTION_LINE: f32 = 28.;
const HINT_LINE: f32 = 20.;
const OPTION_ROW: f32 = 60.;
const PLAIN_ROW: f32 = 40.;
const OTHER_ROW: f32 = 44.;
const GAP: f32 = 12.;

/// The open Question, with the preview beside its choices or under them.
pub(super) fn question(
    card: &QuestionCard,
    form: &QuestionForm,
    look: Look,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let Some((_, question, draft)) = form.current() else {
        return div().into_any_element();
    };
    let list = choices(
        card,
        question,
        draft,
        (form.step(), form.focus()),
        look.keys.lit(),
        cx,
    );
    // A single choice previews what is picked, so the preview never
    // describes an answer other than the one given; until then, and for
    // several choices, it follows the keyboard.
    let shown = match draft.picked() {
        [picked] if !question.multi_select => *picked,
        _ => form.focus(),
    };
    let preview = preview::preview(question, shown, look.side_by_side, cx);
    let body = match preview {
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
    let lone = !form.has_review();
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .when(lone, |line| line.child(header_chip(&question.header, cx)))
                        .child(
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
                            .child(tr("question-pick-many")),
                    )
                }),
        )
        .child(body)
        .when(draft.is_note_open(), |body| body.child(note(card, cx)))
        .into_any_element()
}

/// How tall the body is kept: as tall as the tallest Question's guessed
/// height, so the card doesn't jump as the user steps through them. A lone
/// Question has nothing to step to, and takes its own height.
pub(super) fn body_height(form: &QuestionForm, side_by_side: bool) -> Pixels {
    if !form.has_review() {
        return px(0.);
    }
    let tallest = form
        .questions()
        .iter()
        .map(|question| question_height(question, side_by_side))
        .fold(0., f32::max);
    px(tallest)
}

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
pub(super) fn header_chip(header: &str, cx: &App) -> AnyElement {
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

/// Claude's options, then "Other".
fn choices(
    card: &QuestionCard,
    question: &Question,
    draft: &Draft,
    (step, focus): (Step, usize),
    lit: bool,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let choice = |index: usize, picked: bool| Choice {
        index,
        step,
        multi: question.multi_select,
        picked,
        keyboard: match (focus == index, lit) {
            (false, _) => Keyboard::Away,
            (true, false) => Keyboard::On,
            (true, true) => Keyboard::Lit,
        },
    };
    let rows: Vec<AnyElement> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| option_row(option, choice(index, draft.is_picked(index)), cx))
        .collect();
    let other = question.options.len();
    v_flex()
        .gap_1()
        .children(rows)
        .child(other_row(card, choice(other, draft.is_other_chosen()), cx))
        .into_any_element()
}

/// What a choice's row shows about it.
#[derive(Clone, Copy)]
struct Choice {
    index: usize,
    /// The step the choice is on.
    step: Step,
    multi: bool,
    picked: bool,
    keyboard: Keyboard,
}

/// Whether the keyboard is on a choice.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keyboard {
    Away,
    /// On it, so it is kept in view.
    On,
    /// On it, and the card has the keyboard, so it shows it.
    Lit,
}

impl Choice {
    fn lit(self) -> bool {
        self.keyboard == Keyboard::Lit
    }
}

/// The frame every choice's row shares: its leading cell, tinted in the
/// accent once picked, a strong accent edge while the keyboard is on it,
/// and a neutral hover. The row the keyboard is on reports where it is drawn, to
/// be kept in view.
fn choice_frame(choice: Choice, cx: &Context<'_, QuestionCard>) -> gpui::Stateful<gpui::Div> {
    let hover = Fill::Hover.color(cx);
    let card = cx.entity().downgrade();
    h_flex()
        .id(("question-choice", choice.index))
        .relative()
        .when(choice.keyboard != Keyboard::Away, |row| {
            row.child(reveal::marker(card, choice.step, choice.index))
        })
        .items_start()
        .gap_3()
        .px_3()
        .py_2()
        .rounded_lg()
        // Two pixels on every row, so the keyboard's heavier edge moves
        // nothing.
        .border_2()
        .cursor_pointer()
        // A tinted fill alone marks what is picked; an accent edge alone
        // marks where the keyboard is, so the two never read as one.
        .map(|row| {
            let edge = if choice.lit() {
                brand(cx)
            } else {
                gpui::transparent_black()
            };
            let row = row.border_color(edge);
            if choice.picked {
                row.bg(Fill::Selected.color(cx))
            } else {
                row.hover(move |style| style.bg(hover))
            }
        })
        .child(cell(choice, cx))
}

fn option_row(
    option: &QuestionOption,
    choice: Choice,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let index = choice.index;
    let theme = cx.theme();
    let (secondary, muted_text) = (theme.secondary, theme.muted_foreground);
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
                .gap_1()
                .pt(px(1.))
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
                                .child(option.plain_label().to_owned()),
                        )
                        .when(option.recommended, |label| {
                            label.child(
                                div()
                                    .flex_none()
                                    .px_2()
                                    .rounded_md()
                                    .bg(secondary)
                                    .text_small()
                                    .text_color(muted_text)
                                    .child(tr("question-recommended")),
                            )
                        }),
                )
                .when(!option.description.is_empty(), |text| {
                    text.child(
                        div()
                            .text_small()
                            .text_color(muted_text)
                            .child(option.description.clone()),
                    )
                }),
        )
        .child(quiet_number(choice, cx))
        .into_any_element()
}

/// "Other": a row whose label is a field to type an answer of one's own,
/// lined up with the other labels.
fn other_row(
    card: &QuestionCard,
    choice: Choice,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let other = choice.index;
    choice_frame(choice, cx)
        .items_center()
        .py_1()
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            card.armed = None;
            card.edit(|form| form.focus_on(other), cx);
            card.other.update(cx, |field, cx| field.focus(window, cx));
        }))
        .child(
            div().flex_1().min_w_0().child(
                Input::new(&card.other)
                    .appearance(false)
                    .dense()
                    .px_0()
                    .text_body()
                    // The prompt shows what went while it is on its way.
                    .disabled(card.model.read(cx).is_sending_answers()),
            ),
        )
        .when(choice.multi, |row| row.child(quiet_number(choice, cx)))
        .into_any_element()
}

/// The cell that leads a choice: a radio in a single-choice Question, a
/// checkbox in a multi-select one; the number that picks it sits beside.
fn cell(choice: Choice, cx: &App) -> AnyElement {
    let theme = cx.theme();
    // Amber marks what is picked; the row's focus ring alone says where the
    // keyboard is, so the two never look alike.
    let edge = if choice.picked {
        brand(cx)
    } else {
        theme.input
    };
    let check = || {
        Icon::new(IconName::Check)
            .xsmall()
            .text_color(theme.primary_foreground)
    };
    let frame = div()
        .size(px(CELL_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center();
    if choice.multi {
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
                    .when(choice.picked, |frame| frame.bg(brand(cx)).child(check())),
            )
            .into_any_element();
    }
    // One answer of several: a radio, round where a checkbox is square, so
    // the marker says how many may be picked; its number sits beside it.
    frame
        .child(
            div()
                .size(px(CHECKBOX_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(edge)
                .bg(theme.background)
                .when(choice.picked, |radio| {
                    radio.child(div().size(px(RADIO_DOT)).rounded_full().bg(brand(cx)))
                }),
        )
        .into_any_element()
}

/// The number that picks or toggles a choice, quiet at the row's end.
fn quiet_number(choice: Choice, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .pt(px(2.))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(if choice.lit() {
            brand_text(cx)
        } else {
            cx.theme().muted_foreground
        })
        .child((choice.index + 1).to_string())
}

/// The note on the answer, once the user opened it: a quiet field lined up
/// with the choices' labels.
fn note(card: &QuestionCard, cx: &App) -> AnyElement {
    h_flex()
        .gap_3()
        .px_3()
        .py_1()
        .rounded_lg()
        .bg(cx.theme().muted)
        .child(
            div()
                .size(px(CELL_SIZE))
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
                    .disabled(card.model.read(cx).is_sending_answers()),
            ),
        )
        .into_any_element()
}
