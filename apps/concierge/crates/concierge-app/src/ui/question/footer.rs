//! The card's footer: "Add a note", the two keys that matter most where the
//! user is, a keyboard button whose tooltip lists every key, and Decline,
//! Back and the button that goes on. After a first Esc the keys give way to
//! what a second one does.

use ensemblr_ui::icon_size::Row as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::Sizable as _;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex};

use super::{Look, Placement, QuestionCard};
use crate::model::question::{QuestionForm, Step};
use crate::state::task::TaskModel;
use crate::ui::keyboard::Reach as _;
use crate::ui::parts::keycap;
use crate::words::{tr, tr_with};

/// What the footer's other parts are guessed to take, so the key hints
/// that don't fit beside them can be left out: the card's padding, the
/// note button, the keyboard button, a button's padding and the space
/// between two hints. The text inside them is measured, in whatever
/// language is on screen.
const CARD_PADDING: f32 = 34.;
const NOTE_BUTTON: f32 = 104.;
const KEYS_BUTTON: f32 = 32.;
const BUTTON_PADDING: f32 = 30.;
const HINT_GAP: f32 = 24.;

/// The size of a button's label, in px.
const BUTTON_TEXT: f32 = 13.;

/// The size of a hint, in px.
const HINT_TEXT: f32 = 12.;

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
    window: &Window,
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
        + button_width(tr("question-decline"), window, cx)
        + if back {
            button_width(tr("question-back"), window, cx)
        } else {
            0.
        }
        + button_width(next, window, cx);
    let middle = if look.armed {
        div()
            .text_small()
            .text_color(cx.theme().danger)
            .child(tr("question-esc-again"))
            .into_any_element()
    } else if !look.keys.engaged() {
        // The keys go elsewhere, so the card's hints would mislead: Enter
        // sends the composer's message, not the answer.
        div().into_any_element()
    } else {
        let hints = fitting(
            hints(form),
            f32::from(look.width) - reserved,
            |key, what| hint_width(key, what, window, cx),
        );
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
                        .label(tr("question-decline"))
                        .when(look.armed, ButtonVariants::danger)
                        .disabled(sending)
                        .tip(tr_with("question-decline-tip", &[("agent", agent.into())]))
                        .on_click(cx.listener(|card, _: &ClickEvent, _, cx| {
                            card.armed = None;
                            card.model.update(cx, TaskModel::decline_questions);
                        })),
                )
                .when(back, |footer| {
                    footer.child(
                        Button::new("question-back")
                            .ghost()
                            .label(tr("question-back"))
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
    let (hover, foreground) = (Fill::Quiet.color(cx), theme.foreground);
    h_flex()
        .id("question-add-note")
        .reachable()
        .flex_none()
        .gap_2()
        .px_3()
        .py_1()
        .rounded_md()
        .text_body()
        .text_color(theme.muted_foreground)
        .cursor_pointer()
        .hover(move |style| style.bg(hover).text_color(foreground))
        .child(Icon::new(Lucide::StickyNote).small())
        .child(tr("question-add-note"))
        .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
            card.armed = None;
            card.open_note(window, cx);
        }))
        .into_any_element()
}

/// A small keyboard button whose tooltip lists every key the card takes.
fn keys_button(form: &QuestionForm, placement: Placement, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (hover, foreground) = (Fill::Quiet.color(cx), theme.foreground);
    let keys = every_key(form, placement);
    div()
        .id("question-keys")
        .flex_none()
        .p_2()
        .rounded_md()
        .text_color(theme.muted_foreground)
        .hover(move |style| style.bg(hover).text_color(foreground))
        .child(Icon::new(Lucide::Keyboard).medium())
        .tip(key_list(&keys))
        .into_any_element()
}

/// Every key and what it does, a row each: what it does, its keys muted
/// at the right.
fn key_list(keys: &[Hint]) -> Tip {
    let column = |pick: fn(&Hint) -> &String| {
        keys.iter()
            .map(pick)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    };
    Tip::new(column(|(_, what)| what)).shortcut(column(|(key, _)| key))
}

fn hint(key: String, what: String, cx: &App) -> AnyElement {
    h_flex()
        .flex_none()
        .gap_2()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(keycap(key, cx))
        .child(what)
        .into_any_element()
}

/// The one key the footer shows where the user is: where Enter goes,
/// beside the button it presses. The arrows, numbers and the rest are in
/// the keyboard button's legend.
fn hints(form: &QuestionForm) -> Vec<Hint> {
    let hint = |key: &str, what: &str| (key.to_owned(), what.to_owned());
    if form.current().is_none() {
        return vec![hint("Enter", tr("question-hint-send"))];
    }
    let what = match enter(form) {
        "next" => tr("question-hint-next"),
        "review" => tr("question-hint-review"),
        _ => tr("question-hint-send"),
    };
    vec![hint("Enter", what)]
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
            keys.push((numbers, tr("question-key-toggle").to_owned()));
            keys.push(hint("Space", tr("question-key-toggle-highlighted")));
        } else if form.number_moves_on() {
            keys.push((numbers, tr("question-key-pick-and-go").to_owned()));
        } else {
            keys.push((numbers, tr("question-key-pick").to_owned()));
        }
        keys.push(hint("↑ ↓", tr("question-key-move")));
        keys.push(hint("N", tr("question-add-note")));
    }
    keys.push(match enter(form) {
        "next" => hint("Enter", tr("question-key-next-question")),
        "review" => hint("Enter", tr("question-key-review")),
        _ => hint("Enter", tr("question-key-send")),
    });
    if form.has_review() {
        keys.push(hint("← → Tab", tr("question-key-move-questions")));
    }
    keys.push(match placement {
        Placement::MainWindow => hint("Esc Esc", tr("question-key-decline")),
        Placement::QuickPanel => hint("Esc", tr("question-key-close-later")),
    });
    keys
}

/// The hints that fit in `room`, dropping them from the front so the last,
/// where Enter goes, always stays. `width` is what a key and its words take.
fn fitting(hints: Vec<Hint>, room: f32, width: impl Fn(&str, &str) -> f32) -> Vec<Hint> {
    let mut used = 0.;
    let mut kept: Vec<Hint> = hints
        .into_iter()
        .rev()
        .enumerate()
        .take_while(|(n, (key, what))| {
            used += width(key, what);
            *n == 0 || used <= room
        })
        .map(|(_, hint)| hint)
        .collect();
    kept.reverse();
    kept
}

/// How wide `text` draws at `size` px, in the font Concierge writes in, or
/// in its mono one for a key.
fn text_width(text: &str, size: f32, mono: bool, window: &Window, cx: &App) -> f32 {
    let theme = cx.theme();
    let mut style = window.text_style();
    style.font_family = if mono {
        theme.mono_font_family.clone()
    } else {
        theme.font_family.clone()
    };
    let run = style.to_run(text.len());
    let line = window.text_system().shape_line(
        SharedString::from(text.to_owned()),
        px(size),
        &[run],
        None,
    );
    f32::from(line.width)
}

/// What a hint takes: its key, its words and the space around them.
fn hint_width(key: &str, what: &str, window: &Window, cx: &App) -> f32 {
    text_width(key, HINT_TEXT, true, window, cx)
        + text_width(what, HINT_TEXT, false, window, cx)
        + HINT_GAP
}

/// What a button with `label` takes: its words and its padding.
fn button_width(label: &str, window: &Window, cx: &App) -> f32 {
    text_width(label, BUTTON_TEXT, false, window, cx) + BUTTON_PADDING
}

/// What the button that goes on says: where Enter goes from here.
fn next_label(form: &QuestionForm) -> &'static str {
    match form.step() {
        Step::Review => tr("question-next-send-answers"),
        Step::Question(index) if index + 1 < form.questions().len() => tr("question-next-next"),
        Step::Question(_) if form.has_review() => tr("question-next-review"),
        Step::Question(_) => tr("question-next-send-answer"),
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
        fitting(hints(), room, |key, what| {
            f32::from(u16::try_from(key.len() + what.len()).unwrap_or(u16::MAX)) * 7.
        })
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
