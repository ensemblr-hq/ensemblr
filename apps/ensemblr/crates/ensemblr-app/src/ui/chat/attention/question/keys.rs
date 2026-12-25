//! The question card's keyboard (Concierge's `ui/question/keys.rs`): the
//! numbers pick a choice, and in a single choice with more to come also go
//! on; ↑ and ↓ move between the choices, Space toggles one, ↵ goes on and
//! finally sends, ⌘↵ sends as it stands, ←, → and ⇥ step between the
//! Questions and the review, and N opens a note. One Esc arms a decline for
//! a moment and a second declines. "Something else" and the note are text
//! fields; while one has the keyboard the keys type into it, and ↑, ↓, ↵
//! and Esc take the keyboard back out of it.

use std::time::Duration;

use gpui::{App, Context, Focusable as _, KeyDownEvent, Window};
use gpui_component::input::{Enter, Escape, MoveDown, MoveUp};

use super::super::AttentionCard;
use super::form::QuestionForm;

/// How long a first Esc waits for the second that declines.
const DECLINE_ARMED: Duration = Duration::from_secs(2);

/// A key the card takes while no field has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardKey {
    Escape,
    Enter,
    /// ⌘↵ (Ctrl+↵ on Linux): sends the answers as they stand.
    Submit,
    /// ↑ or ↓: the keyboard moves through the choices.
    Move(isize),
    /// ←, → or ⇥: on to another Question or the review.
    Step(isize),
    Space,
    Note,
    Number(usize),
}

impl CardKey {
    /// The card's key for `key`, with Shift held when `shift` and the
    /// platform's modifier when `command`.
    fn of(key: &str, shift: bool, command: bool) -> Option<Self> {
        if command {
            return (key == "enter").then_some(Self::Submit);
        }
        Some(match key {
            "escape" => Self::Escape,
            "enter" => Self::Enter,
            "up" => Self::Move(-1),
            "down" => Self::Move(1),
            "left" => Self::Step(-1),
            "right" => Self::Step(1),
            "tab" => Self::Step(if shift { -1 } else { 1 }),
            "space" => Self::Space,
            "n" => Self::Note,
            digit => match digit.parse::<usize>() {
                Ok(number @ 1..=9) => Self::Number(number),
                _ => return None,
            },
        })
    }
}

/// Whether one of the card's fields has the keyboard.
pub(super) fn typing(card: &AttentionCard, window: &Window, cx: &App) -> bool {
    [&card.other, &card.notes]
        .into_iter()
        .flatten()
        .any(|field| field.read(cx).focus_handle(cx).is_focused(window))
}

/// Whether "Something else"'s field has the keyboard.
fn in_other(card: &AttentionCard, window: &Window, cx: &App) -> bool {
    card.other
        .as_ref()
        .is_some_and(|field| field.read(cx).focus_handle(cx).is_focused(window))
}

impl AttentionCard {
    /// The card's own keys, while no field has the keyboard (⌘↵ also from
    /// a field): `event` is the press, `window` and `cx` tell where the
    /// keyboard is. A held Esc or Enter is swallowed, so key repeat neither
    /// declines nor sends.
    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let command = modifiers.platform || modifiers.control;
        let Some(key) = CardKey::of(&keystroke.key, modifiers.shift, command) else {
            return;
        };
        if key != CardKey::Submit && (typing(self, window, cx) || modifiers.alt) {
            return;
        }
        // ⇥ past the first or last step leaves the card, as Tab does
        // anywhere else: with one Question it always does.
        if let CardKey::Step(delta) = key
            && keystroke.key == "tab"
            && !self
                .form
                .as_ref()
                .is_some_and(|form| super::form::steps(form, delta))
        {
            return;
        }
        let taken = if event.is_held && matches!(key, CardKey::Escape | CardKey::Enter) {
            true
        } else if key == CardKey::Escape {
            self.escape(cx)
        } else {
            self.armed = None;
            self.press(key, window, cx)
        };
        if taken {
            cx.stop_propagation();
        }
    }

    /// Does what `key`, other than Esc, does; whether it was taken.
    fn press(&mut self, key: CardKey, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        match key {
            CardKey::Escape => return false,
            CardKey::Enter => self.confirm(cx),
            CardKey::Submit => self.submit(cx),
            CardKey::Move(delta) => self.edit(|form| form.move_focus(delta), cx),
            CardKey::Step(delta) => self.edit(|form| form.step_by(delta), cx),
            CardKey::Space => self.edit(QuestionForm::toggle_focused, cx),
            CardKey::Note => return self.open_note(window, cx),
            CardKey::Number(number) => self.edit(|form| form.press_number(number), cx),
        }
        true
    }

    /// Esc on the card: the first arms a decline, a second while it is
    /// armed declines.
    fn escape(&mut self, cx: &mut Context<'_, Self>) -> bool {
        if self.form.is_none() {
            return false;
        }
        if self.armed.take().is_some() {
            self.decline(cx);
        } else {
            self.armed = Some(cx.spawn(async move |card, cx| {
                cx.background_executor().timer(DECLINE_ARMED).await;
                let _gone = card.update(cx, |card, cx| {
                    card.armed = None;
                    cx.notify();
                });
            }));
        }
        cx.notify();
        true
    }

    /// ↑ in "Something else" goes to the option above it; in the note, back
    /// to the choices.
    pub(super) fn on_field_up(
        &mut self,
        _: &MoveUp,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let delta = if in_other(self, window, cx) { -1 } else { 0 };
        self.leave_field(delta, window, cx);
    }

    /// ↓ in the note goes back to the choices; "Something else" is the last
    /// of them, so there it does nothing.
    pub(super) fn on_field_down(
        &mut self,
        _: &MoveDown,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if in_other(self, window, cx) {
            cx.stop_propagation();
        } else {
            self.leave_field(0, window, cx);
        }
    }

    /// ↵ in a field goes on, as it does on the choices.
    pub(super) fn on_field_enter(
        &mut self,
        enter: &Enter,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !enter.secondary && self.key_in_field(window, cx) {
            self.confirm(cx);
        }
    }

    /// Esc in a field takes the keyboard back to the choices.
    pub(super) fn on_field_escape(
        &mut self,
        _: &Escape,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.leave_field(0, window, cx);
    }

    fn leave_field(&mut self, delta: isize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.key_in_field(window, cx) {
            window.focus(&self.focus, cx);
            self.edit(|form| form.move_focus(delta), cx);
        }
    }

    /// Whether a field has the keyboard, in which case the card takes the
    /// key and it goes no further.
    fn key_in_field(&self, window: &Window, cx: &mut Context<'_, Self>) -> bool {
        let typing = typing(self, window, cx);
        if typing {
            cx.stop_propagation();
        }
        typing
    }
}

#[cfg(test)]
mod tests {
    use super::CardKey;

    #[test]
    fn the_card_reads_its_keys() {
        assert_eq!(CardKey::of("3", false, false), Some(CardKey::Number(3)));
        assert_eq!(CardKey::of("0", false, false), None);
        assert_eq!(CardKey::of("tab", true, false), Some(CardKey::Step(-1)));
        assert_eq!(CardKey::of("enter", false, true), Some(CardKey::Submit));
        assert_eq!(CardKey::of("n", false, true), None);
    }
}
