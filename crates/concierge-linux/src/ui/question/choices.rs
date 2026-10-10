//! The open Question: its text, its choices with "Other" last, the preview
//! of the choice the keyboard is on, and the note once opened.
//!
//! A choice shows one thing at a time: a picked one is tinted with its
//! radio button or checkbox filled, and only the one the keyboard is on
//! has a border, while the card itself has the keyboard.

use concierge_client::{Question, QuestionOption};
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, SharedString, StatefulInteractiveElement as _, Styled, div, px,
};
use gpui_component::input::Input;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tag::Tag;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::{Look, QuestionCard};
use crate::model::question::{Draft, PreviewStyle, QuestionForm};
use crate::ui::parts::{brand, brand_text, heading, muted};

/// How wide the preview is beside the choices.
const PREVIEW_WIDTH: f32 = 300.;

/// How tall the preview gets before it scrolls.
const PREVIEW_HEIGHT: f32 = 260.;

/// How wide the column of choice numbers is.
const NUMBER_WIDTH: f32 = 12.;

/// The side of a choice's radio button or checkbox.
const MARK_SIZE: f32 = 16.;

/// What the card's body is guessed to need, so it keeps one height as the
/// user steps through the Questions: a line of question, the hint under a
/// multi-select one, an option with its description, an option without,
/// and "Other".
const QUESTION_LINE: f32 = 28.;
const HINT_LINE: f32 = 22.;
const OPTION_ROW: f32 = 60.;
const PLAIN_ROW: f32 = 38.;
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
    let list = choices(card, question, draft, form.focus(), look.lit, cx);
    let preview = preview(question, form.focus(), cx);
    let body = match preview {
        Some(preview) if look.side_by_side => h_flex()
            .items_start()
            .gap_3()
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
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(question.question.clone()),
                        ),
                )
                .when(question.multi_select, |text| {
                    text.child(muted("Pick as many as you like", cx))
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
        (true, false) => list + GAP + PREVIEW_HEIGHT,
    };
    let hint = if question.multi_select { HINT_LINE } else { 0. };
    QUESTION_LINE + hint + GAP + choices
}

/// A Question's header as a chip.
pub(super) fn header_chip(header: &str, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .mt(px(2.))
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

/// Claude's options, then "Other".
fn choices(
    card: &QuestionCard,
    question: &Question,
    draft: &Draft,
    focus: usize,
    lit: bool,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let choice = |index: usize, picked: bool| Choice {
        index,
        multi: question.multi_select,
        picked,
        lit: lit && focus == index,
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
    multi: bool,
    picked: bool,
    /// The keyboard is on it, and the card itself has the keyboard.
    lit: bool,
}

/// The frame every choice's row shares: its number, its radio button or
/// checkbox, a tint when picked and a border while the keyboard is on it.
fn choice_frame(choice: Choice, cx: &App) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let hover = theme.secondary;
    h_flex()
        .id(("question-choice", choice.index))
        .items_start()
        .gap_2p5()
        .px_2p5()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(if choice.lit {
            theme.ring.opacity(0.7)
        } else {
            gpui::transparent_black()
        })
        .cursor_pointer()
        .map(|row| {
            if choice.picked {
                row.bg(brand().opacity(0.08))
            } else {
                row.hover(move |style| style.bg(hover))
            }
        })
        .child(number(choice, cx))
        .child(mark(choice, cx))
}

fn option_row(
    option: &QuestionOption,
    choice: Choice,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let index = choice.index;
    let (secondary, muted_text, border) = {
        let theme = cx.theme();
        (theme.secondary, theme.muted_foreground, theme.border)
    };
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
                .gap_0p5()
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(option.plain_label().to_owned()),
                        )
                        .when(option.recommended, |label| {
                            label.child(
                                Tag::custom(secondary, muted_text, border)
                                    .xsmall()
                                    .rounded_full()
                                    .child("Recommended"),
                            )
                        }),
                )
                .when(!option.description.is_empty(), |text| {
                    text.child(muted(option.description.clone(), cx))
                }),
        )
        .into_any_element()
}

/// "Other": a field to type an answer of one's own.
fn other_row(
    card: &QuestionCard,
    choice: Choice,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let other = choice.index;
    choice_frame(choice, cx)
        .items_center()
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            card.armed = None;
            card.edit(|form| form.focus_on(other), cx);
            card.other.update(cx, |field, cx| field.focus(window, cx));
        }))
        .child(
            Input::new(&card.other)
                .small()
                .flex_1()
                .bg(cx.theme().background),
        )
        .into_any_element()
}

/// The choice's number, the key that picks it, lit while the keyboard is
/// on the choice.
fn number(choice: Choice, cx: &App) -> impl IntoElement {
    div()
        .w(px(NUMBER_WIDTH))
        .flex_none()
        .font_family(cx.theme().mono_font_family.clone())
        .text_sm()
        .text_color(if choice.lit {
            brand_text(cx)
        } else {
            cx.theme().muted_foreground
        })
        .child((choice.index + 1).to_string())
}

/// A radio button for a single choice, a checkbox for a multi-select one.
fn mark(choice: Choice, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let frame = div()
        .mt(px(2.))
        .size(px(MARK_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(if choice.picked { brand() } else { theme.input })
        .bg(theme.background);
    if choice.multi {
        frame
            .rounded(px(4.))
            .when(choice.picked, |frame| {
                frame.bg(brand()).child(
                    Icon::new(IconName::Check)
                        .size(px(12.))
                        .text_color(theme.primary_foreground),
                )
            })
            .into_any_element()
    } else {
        frame
            .rounded_full()
            .when(choice.picked, |frame| {
                frame.child(div().size(px(8.)).rounded_full().bg(brand()))
            })
            .into_any_element()
    }
}

/// The preview of the choice the keyboard is on, when any of the Question's
/// options has one. It stays in place while the keyboard is on a choice
/// without one, so the list doesn't jump. One code block needs no frame
/// of its own: Markdown sets it on a panel.
fn preview(question: &Question, focus: usize, cx: &App) -> Option<AnyElement> {
    if !question
        .options
        .iter()
        .any(|option| option.preview.is_some())
    {
        return None;
    }
    let option = question.options.get(focus);
    let title = option.map_or_else(
        || "Preview".to_owned(),
        |option| format!("Preview · {}", option.plain_label()),
    );
    let text = option.and_then(|option| option.preview.clone());
    let framed = text
        .as_deref()
        .is_none_or(|text| PreviewStyle::of(text) != PreviewStyle::Code);
    let content = match text {
        Some(text) => preview_text(focus, text, cx),
        None => muted("Nothing to preview for this choice.", cx).into_any_element(),
    };
    let pane = v_flex()
        .id("question-preview")
        .max_h(px(PREVIEW_HEIGHT))
        .gap_2()
        .overflow_y_scrollbar()
        .child(heading(title, cx))
        .child(content);
    Some(if framed {
        pane.p_3()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .into_any_element()
    } else {
        pane.into_any_element()
    })
}

/// A preview's text: Markdown, or a drawing set as it is in monospace.
fn preview_text(focus: usize, text: String, cx: &App) -> AnyElement {
    match PreviewStyle::of(&text) {
        PreviewStyle::Markdown | PreviewStyle::Code => div()
            .text_sm()
            .child(TextView::markdown(("question-preview-text", focus), text))
            .into_any_element(),
        PreviewStyle::Monospace => div()
            .id(("question-preview-drawing", focus))
            .font_family(cx.theme().mono_font_family.clone())
            .text_xs()
            // Box-drawing lines join up only when the lines touch.
            .line_height(gpui::relative(1.15))
            .whitespace_nowrap()
            .overflow_x_scrollbar()
            .child(SharedString::from(text))
            .into_any_element(),
    }
}

/// The note on the answer, once the user opened it.
fn note(card: &QuestionCard, cx: &App) -> AnyElement {
    h_flex()
        .gap_2()
        .child(
            Icon::new(Lucide::StickyNote)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .child(Input::new(&card.notes).small().flex_1())
        .into_any_element()
}
