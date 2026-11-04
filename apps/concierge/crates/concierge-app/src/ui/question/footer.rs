//! The card's footer: "Add a note", the two keys that matter most where the
//! user is, a keyboard button whose tooltip lists every key, and Decline,
//! Back and the button that goes on. After a first Esc the keys give way to
//! what a second one does.

use ensemblr_ui::parts::SmallText as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};

use super::{Look, Placement, QuestionCard};
use crate::model::question::{QuestionForm, Step};
use crate::state::task::TaskModel;
use crate::ui::parts::keycap;

/// What the footer's other parts are guessed to take, so the key hints
/// that don't fit beside them can be left out: the card's padding, the
/// note button, the keyboard button, a button's padding, a character of a
/// button's label, a character of a key or of a hint, and the space between
/// two hints.
const CARD_PADDING: f32 = 34.;
const NOTE_BUTTON: f32 = 104.;
const KEYS_BUTTON: f32 = 32.;
const BUTTON_PADDING: f32 = 30.;
const BUTTON_CHAR: f32 = 7.5;
const KEY_CHAR: f32 = 7.5;
const HINT_CHAR: f32 = 6.5;
const HINT_GAP: f32 = 24.;

/// The least the hints' box keeps before it drops to a line of its own.
const HINTS_ROOM: f32 = 96.;

/// A key and what it does.
type Hint = (String, String);

/// The footer under the open Question or the review.
pub(super) fn footer(
    form: &QuestionForm,
    agent: &str,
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
        + KEYS_BUTTON
        + if note.is_some() { NOTE_BUTTON } else { 0. }
        + button_width("Decline")
        + if back { button_width("Back") } else { 0. }
        + button_width(next);
    let middle = if look.armed {
        div()
            .text_small()
            .text_color(cx.theme().danger)
            .child("Press Esc again to decline")
            .into_any_element()
    } else if !look.keys.engaged() {
        // The keys go elsewhere, so the card's hints would mislead: Enter
        // sends the composer's message, not the answer.
        div().into_any_element()
    } else {
        let hints = fitting(hints(form), f32::from(look.width) - reserved);
        h_flex()
            .gap_4()
            .children(hints.into_iter().map(|(key, what)| hint(key, what, cx)))
            .into_any_element()
    };
    // Wraps: in a narrow card the buttons drop under the note and the hints
    // rather than run past the edge.
    h_flex()
        .flex_wrap()
        .justify_end()
        .gap_x_2()
        .gap_y_1()
        .children(note.map(|note| div().flex_none().child(note)))
        .child(
            div()
                .flex_grow_1()
                .min_w(px(HINTS_ROOM))
                .overflow_hidden()
                .pl_1()
                .child(middle),
        )
        .child(
            h_flex()
                .flex_none()
                .gap_2()
                .child(keys_button(form, look.placement, cx))
                .child(
                    Button::new("question-decline")
                        .outline()
                        .small()
                        .label("Decline")
                        .when(look.armed, ButtonVariants::danger)
                        .disabled(sending)
                        .tooltip(format!("Tell {agent} you'd rather not answer"))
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
                ),
        )
        .into_any_element()
}

/// "Add a note", as quiet text; N opens it too, as the keyboard's list says.
fn note_button(cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let theme = cx.theme();
    let (hover, foreground) = (theme.secondary, theme.foreground);
    h_flex()
        .id("question-add-note")
        .flex_none()
        .gap_1p5()
        .px_3()
        .py_1()
        .rounded_md()
        .text_sm()
        .text_color(theme.muted_foreground)
        .cursor_pointer()
        .hover(move |style| style.bg(hover).text_color(foreground))
        .child(Icon::new(Lucide::StickyNote).size(px(14.)))
        .child("Add a note")
        .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
            card.armed = None;
            card.open_note(window, cx);
        }))
        .into_any_element()
}

/// A small keyboard button whose tooltip lists every key the card takes.
fn keys_button(form: &QuestionForm, placement: Placement, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (hover, foreground) = (theme.secondary, theme.foreground);
    let keys = every_key(form, placement);
    div()
        .id("question-keys")
        .flex_none()
        .p_1p5()
        .rounded_md()
        .text_color(theme.muted_foreground)
        .hover(move |style| style.bg(hover).text_color(foreground))
        .child(Icon::new(Lucide::Keyboard).size(px(16.)))
        .tooltip(move |window, cx| {
            let keys = keys.clone();
            Tooltip::element(move |_, cx| key_list(&keys, cx)).build(window, cx)
        })
        .into_any_element()
}

/// Every key and what it does, a row each.
fn key_list(keys: &[Hint], cx: &App) -> AnyElement {
    v_flex()
        .gap_1()
        .py_0p5()
        .children(keys.iter().map(|(key, what)| {
            h_flex()
                .gap_3()
                .text_small()
                .child(h_flex().w(px(64.)).child(keycap(key.clone(), cx)))
                .child(what.clone())
        }))
        .into_any_element()
}

fn hint(key: String, what: String, cx: &App) -> AnyElement {
    h_flex()
        .flex_none()
        .gap_1p5()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(keycap(key, cx))
        .child(what)
        .into_any_element()
}

/// The two keys the footer shows where the user is: how to choose, and
/// where Enter goes.
fn hints(form: &QuestionForm) -> Vec<Hint> {
    let hint = |key: &str, what: &str| (key.to_owned(), what.to_owned());
    let Some((_, question, _)) = form.current() else {
        return vec![hint("←", "back"), hint("Enter", "send")];
    };
    let numbers = format!("↑↓ 1-{}", (question.options.len() + 1).min(9));
    let choose = if question.multi_select {
        "toggle"
    } else {
        "choose"
    };
    vec![(numbers, choose.to_owned()), hint("Enter", enter(form))]
}

/// What Enter does on the open Question.
fn enter(form: &QuestionForm) -> &'static str {
    match form.step() {
        Step::Question(index) if index + 1 < form.questions().len() => "next",
        Step::Question(_) if form.has_review() => "review",
        _ => "send",
    }
}

/// Every key the card takes where the user is, for the keyboard's tooltip.
fn every_key(form: &QuestionForm, placement: Placement) -> Vec<Hint> {
    let hint = |key: &str, what: &str| (key.to_owned(), what.to_owned());
    let mut keys = Vec::new();
    if let Some((_, question, _)) = form.current() {
        let numbers = format!("1-{}", (question.options.len() + 1).min(9));
        if question.multi_select {
            keys.push((numbers, "Toggle a choice".to_owned()));
            keys.push(hint("Space", "Toggle the highlighted choice"));
        } else if form.number_moves_on() {
            keys.push((numbers, "Pick a choice and go on".to_owned()));
        } else {
            keys.push((numbers, "Pick a choice".to_owned()));
        }
        keys.push(hint("↑ ↓", "Move between the choices"));
        keys.push(hint("N", "Add a note"));
    }
    keys.push(match enter(form) {
        "next" => hint("Enter", "Next question"),
        "review" => hint("Enter", "Review the answers"),
        _ => hint("Enter", "Send"),
    });
    if form.has_review() {
        keys.push(hint("← → Tab", "Move between the questions"));
    }
    keys.push(match placement {
        Placement::MainWindow => hint("Esc Esc", "Decline to answer"),
        Placement::QuickPanel => hint("Esc", "Close, and answer later"),
    });
    keys
}

/// The hints that fit in `room`, dropping them from the front so the last,
/// where Enter goes, always stays.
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
        [("↑↓ 1-4", "choose"), ("Enter", "next")]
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
    fn hints_that_dont_fit_go_from_the_front_and_enter_stays() {
        assert_eq!(keys(1_000.).len(), 2);
        assert_eq!(keys(0.), ["Enter"]);
    }
}
