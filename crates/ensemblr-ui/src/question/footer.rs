//! The card's footer: "Add a note", where Enter goes, a keyboard button whose
//! tooltip lists every key, and Decline, Back and the button that goes on.
//! After a first Esc the hint gives way to what a second one does.

use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex};

use super::form::{Form, Step};
use super::{Answer, Keyboard, Look, Place, QuestionCard};
use crate::icon_size::Row as _;
use crate::parts::{Dense as _, keycap};
use crate::probe::Probe as _;
use crate::state::{self, Fill};
use crate::tooltip::{Tip, Tipped as _};
use crate::type_ramp::TypeRamp as _;
use crate::words::{tr, tr_with};

/// The least the hint's box keeps before it drops to a line of its own.
const HINT_ROOM: f32 = 96.;

/// A key and what it does.
type Hint = (String, &'static str);

/// Where Enter goes from the step the card is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    Question,
    Review,
    SendOne,
    SendAll,
}

impl Next {
    /// Where Enter goes in `form`.
    fn of(form: &Form) -> Self {
        match form.step() {
            Step::Review => Self::SendAll,
            Step::Question(index) if index + 1 < form.questions().len() => Self::Question,
            Step::Question(_) if form.has_review() => Self::Review,
            Step::Question(_) => Self::SendOne,
        }
    }

    /// What the button that goes there says.
    fn label(self) -> &'static str {
        match self {
            Self::Question => tr("ui-question-next-next"),
            Self::Review => tr("ui-question-next-review"),
            Self::SendOne => tr("ui-question-next-send-answer"),
            Self::SendAll => tr("ui-question-next-send-answers"),
        }
    }

    /// The word beside the Enter keycap.
    fn hint(self) -> &'static str {
        match self {
            Self::Question => tr("ui-question-hint-next"),
            Self::Review => tr("ui-question-hint-review"),
            Self::SendOne | Self::SendAll => tr("ui-question-hint-send"),
        }
    }

    /// What Enter does, as the list of keys says it.
    fn key(self) -> &'static str {
        match self {
            Self::Question => tr("ui-question-key-next-question"),
            Self::Review => tr("ui-question-key-review"),
            Self::SendOne | Self::SendAll => tr("ui-question-key-send"),
        }
    }
}

/// The footer under the open Question or the review of `form`, whose Questions
/// `agent` asked.
pub(super) fn footer(
    form: &Form,
    agent: &str,
    look: Look,
    cx: &mut Context<'_, QuestionCard>,
) -> AnyElement {
    let next = Next::of(form);
    let note = form
        .current()
        .filter(|(_, _, draft)| !draft.is_note_open())
        .map(|_| note_button(cx));
    let back = !matches!(form.step(), Step::Question(0));
    let middle = if look.armed {
        div()
            .truncate()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .child(tr("ui-question-esc-again"))
            .into_any_element()
    } else if look.keyboard == Keyboard::Elsewhere {
        // The keys go elsewhere, so a hint would mislead: Enter sends the
        // composer's message, not the answer.
        div().into_any_element()
    } else {
        hint(next, cx)
    };
    // Wraps: in a narrow card the buttons drop under the note and the hint
    // rather than run past the edge.
    h_flex()
        .flex_wrap()
        .justify_end()
        .gap_x_2()
        .gap_y_1()
        .children(note.map(|note| div().flex_none().child(note)))
        .child(
            div()
                .flex_1()
                .min_w(px(HINT_ROOM))
                .overflow_hidden()
                .child(middle),
        )
        .child(
            h_flex()
                .flex_none()
                .gap_2()
                .child(keys_button(form, look.place, cx))
                .child(decline_button(agent, look, cx))
                .when(back, |footer| {
                    footer.child(
                        Button::new("question-back")
                            .ghost()
                            .dense()
                            .label(tr("ui-question-back"))
                            .disabled(look.sending)
                            .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
                                card.click(|form| form.step_by(-1), window, cx);
                            })),
                    )
                })
                .child(
                    Button::new("question-next")
                        .probe("question-next")
                        .primary()
                        .dense()
                        .label(next.label())
                        .loading(look.sending)
                        .on_click(cx.listener(|card, event: &ClickEvent, window, cx| {
                            if event.click_count() > 1 {
                                return;
                            }
                            window.focus(&card.focus, cx);
                            card.confirm(window, cx);
                        })),
                ),
        )
        .into_any_element()
}

/// The Enter keycap and where it goes, cut with an ellipsis where the card is
/// narrow.
fn hint(next: Next, cx: &App) -> AnyElement {
    h_flex()
        .min_w_0()
        .pl_1()
        .gap_2()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(keycap("Enter", cx))
        .child(div().min_w_0().truncate().child(next.hint()))
        .into_any_element()
}

/// "Add a note"; N opens it too, as the keyboard's list says.
fn note_button(cx: &mut Context<'_, QuestionCard>) -> Button {
    Button::new("question-add-note")
        .ghost()
        .dense()
        .icon(Icon::new(Lucide::StickyNote))
        .label(tr("ui-question-add-note"))
        .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
            card.open_note(window, cx);
        }))
}

/// Decline. Armed by a first Esc, it takes the danger tint and the focus
/// ring, so the second Esc's target is on screen, not only in the hint; the
/// ring's room is kept at rest, so arming moves nothing.
fn decline_button(agent: &str, look: Look, cx: &mut Context<'_, QuestionCard>) -> AnyElement {
    let (danger, radius) = (cx.theme().danger, cx.theme().radius);
    let ring = state::focus_ring(cx);
    let tint = state::danger_tint(cx);
    let button = Button::new("question-decline")
        .dense()
        .label(tr("ui-question-decline"))
        .disabled(look.sending)
        .tip(tr_with(
            "ui-question-decline-tip",
            &[("agent", agent.into())],
        ))
        .on_click(cx.listener(|card, _: &ClickEvent, window, cx| {
            card.deliver(Answer::Decline, window, cx);
        }));
    let button = if look.armed {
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
        .border_color(if look.armed {
            ring
        } else {
            gpui::transparent_black()
        })
        .child(button)
        .into_any_element()
}

/// A small keyboard button whose tooltip lists every key the card takes.
fn keys_button(form: &Form, place: Place, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (hover, foreground) = (Fill::Quiet.color(cx), theme.foreground);
    let keys = every_key(form, place);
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

/// Every key and what it does, a row each: what it does, its keys muted at the
/// right.
fn key_list(keys: &[Hint]) -> Tip {
    let whats: Vec<&str> = keys.iter().map(|(_, what)| *what).collect();
    let chords: Vec<&str> = keys.iter().map(|(key, _)| key.as_str()).collect();
    Tip::new(whats.join("\n")).shortcut(chords.join("\n"))
}

/// Every key the card takes where the user is.
fn every_key(form: &Form, place: Place) -> Vec<Hint> {
    let key = |key: &str, what: &'static str| (key.to_owned(), what);
    let mut keys = Vec::new();
    if let Some((_, question, _)) = form.current() {
        let numbers = format!("1-{}", (question.options.len() + 1).min(9));
        if question.multi_select {
            keys.push((numbers, tr("ui-question-key-toggle")));
            keys.push(key("Space", tr("ui-question-key-toggle-highlighted")));
        } else if form.number_moves_on() {
            keys.push((numbers, tr("ui-question-key-pick-and-go")));
        } else {
            keys.push((numbers, tr("ui-question-key-pick")));
        }
        keys.push(key("↑ ↓", tr("ui-question-key-move")));
        keys.push(key("N", tr("ui-question-add-note")));
    }
    keys.push(key("Enter", Next::of(form).key()));
    if form.has_review() {
        let send = if cfg!(target_os = "macos") {
            "⌘↵"
        } else {
            "Ctrl+Enter"
        };
        keys.push(key(send, tr("ui-question-key-send-now")));
        keys.push(key("← → Tab", tr("ui-question-key-move-questions")));
    }
    keys.push(match place {
        Place::Window => key("Esc Esc", tr("ui-question-key-decline")),
        Place::Panel => key("Esc", tr("ui-question-key-close-later")),
    });
    keys
}
