//! The open Question: its text, its choices with "Other" last, the preview
//! of the choice the keyboard is on, and the note.

use concierge_client::{Question, QuestionOption};
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tag::Tag;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::QuestionCard;
use crate::model::question::{Draft, PreviewStyle, QuestionForm};
use crate::ui::parts::{brand, heading, muted};

/// How wide the preview is beside the choices.
const PREVIEW_WIDTH: f32 = 300.;

/// How tall the preview gets before it scrolls.
const PREVIEW_HEIGHT: f32 = 260.;

/// The side of the box each choice's number sits in.
const KEY_SIZE: f32 = 20.;

/// The side of a choice's radio button or checkbox.
const MARK_SIZE: f32 = 16.;

/// The open Question, with the preview beside its choices or under them.
pub(super) fn question(
    card: &QuestionCard,
    form: &QuestionForm,
    side_by_side: bool,
    keyboard: bool,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let Some((_, question, draft)) = form.current() else {
        return div().into_any_element();
    };
    let list = choices(card, question, draft, form.focus(), keyboard, cx);
    let preview = preview(question, form.focus(), cx);
    let body = match preview {
        Some(preview) if side_by_side => h_flex()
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
    v_flex()
        .gap_3()
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child(question.question.clone()),
        )
        .child(body)
        .child(note(card, draft, cx))
        .into_any_element()
}

/// Claude's options, then "Other".
fn choices(
    card: &QuestionCard,
    question: &Question,
    draft: &Draft,
    focus: usize,
    keyboard: bool,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let rows: Vec<AnyElement> = question
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            let state = Choice {
                index,
                multi: question.multi_select,
                picked: draft.is_picked(index),
                focused: focus == index,
                keyboard,
            };
            option_row(option, state, cx)
        })
        .collect();
    let other = question.options.len();
    let state = Choice {
        index: other,
        multi: question.multi_select,
        picked: draft.is_other_chosen(),
        focused: focus == other,
        keyboard,
    };
    v_flex()
        .gap_1()
        .children(rows)
        .child(other_row(card, state, cx))
        .into_any_element()
}

/// What a choice's row shows about it.
#[derive(Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent thing the row shows"
)]
struct Choice {
    index: usize,
    multi: bool,
    picked: bool,
    focused: bool,
    /// Whether the card has the keyboard, so the focused row shows it.
    keyboard: bool,
}

/// The frame every choice's row shares: its number, its radio button or
/// checkbox, and how it shows being picked and having the keyboard.
fn choice_frame(choice: Choice, cx: &App) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let hover = theme.secondary;
    let border = match (choice.picked, choice.focused && choice.keyboard) {
        (true, true) => brand().opacity(0.7),
        (true, false) => brand().opacity(0.4),
        (false, true) => theme.ring.opacity(0.6),
        (false, false) => gpui::transparent_black(),
    };
    h_flex()
        .id(("question-choice", choice.index))
        .items_start()
        .gap_2p5()
        .px_2p5()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .when(choice.picked, |row| row.bg(brand().opacity(0.08)))
        .when(!choice.picked && choice.focused, |row| {
            row.bg(theme.secondary)
        })
        .hover(move |style| style.bg(hover))
        .child(key(choice, cx))
        .child(mark(choice, cx))
}

fn option_row(
    option: &QuestionOption,
    choice: Choice,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let index = choice.index;
    choice_frame(choice, cx)
        .on_click(cx.listener(move |card, _: &ClickEvent, window, cx| {
            window.focus(&card.focus, cx);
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
                                Tag::custom(brand().opacity(0.14), brand(), brand().opacity(0.4))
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

/// The choice's number, the key that picks it.
fn key(choice: Choice, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let lit = choice.focused && choice.keyboard;
    div()
        .size(px(KEY_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(if lit {
            brand().opacity(0.6)
        } else {
            theme.border
        })
        .bg(theme.background)
        .font_family(theme.mono_font_family.clone())
        .text_xs()
        .text_color(if lit { brand() } else { theme.muted_foreground })
        .child((choice.index + 1).to_string())
}

/// A radio button for a single choice, a checkbox for a multi-select one.
fn mark(choice: Choice, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let edge = if choice.picked { brand() } else { theme.input };
    let frame = div()
        .mt(px((KEY_SIZE - MARK_SIZE) / 2.))
        .size(px(MARK_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(edge)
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
/// without one, so the list doesn't jump.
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
    let content = match option.and_then(|option| option.preview.clone()) {
        Some(text) => preview_text(focus, text, cx),
        None => muted("Nothing to preview for this choice.", cx).into_any_element(),
    };
    Some(
        v_flex()
            .id("question-preview")
            .max_h(px(PREVIEW_HEIGHT))
            .gap_2()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .overflow_y_scrollbar()
            .child(heading(title, cx))
            .child(content)
            .into_any_element(),
    )
}

/// A preview's text: Markdown, or a drawing set as it is in monospace.
fn preview_text(focus: usize, text: String, cx: &App) -> AnyElement {
    match PreviewStyle::of(&text) {
        PreviewStyle::Markdown => div()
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

/// The note on the answer: a field once opened, a button before.
fn note(card: &QuestionCard, draft: &Draft, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    if draft.is_note_open() {
        return h_flex()
            .gap_2()
            .child(
                Icon::new(Lucide::StickyNote)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(Input::new(&card.notes).small().flex_1())
            .into_any_element();
    }
    h_flex()
        .child(
            Button::new("question-add-note")
                .ghost()
                .xsmall()
                .icon(Lucide::StickyNote)
                .label("Add a note")
                .on_click(
                    cx.listener(|card, _: &ClickEvent, window: &mut Window, cx| {
                        card.open_note(window, cx);
                    }),
                ),
        )
        .into_any_element()
}
