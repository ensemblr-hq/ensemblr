//! The card's keyboard. The numbers pick a choice, and in a single choice with
//! more to come also go on; ↑ and ↓ move between the choices, Space toggles
//! one, Enter goes on and finally sends, ⌘↵ or Ctrl+Enter sends as it stands,
//! ←, →, Tab and Shift+Tab step between the Questions and the review, and N
//! opens a note. In a window one Esc arms a decline for a moment and a second
//! declines.
//!
//! The plain keys count only while the card itself has the keyboard, so Enter
//! on a focused button presses that button. The free-text choice and the note
//! are fields: the keys type into them, and ↑, ↓, Enter and Esc take the
//! keyboard back out.

use gpui::{Context, KeyDownEvent, Keystroke, Window};
use gpui_component::input::{Enter, Escape, MoveDown, MoveUp};

use super::form::Form;
use super::{Answer, DECLINE_ARMED, Place, QuestionCard};

/// A key the card takes while no field has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardKey {
    Escape,
    Enter,
    /// ⌘↵ or Ctrl+Enter.
    Submit,
    /// ↑ or ↓: the keyboard moves through the choices.
    Move(isize),
    /// ← or →: on to another Question or the review.
    Step(isize),
    Space,
    Note,
    Number(usize),
}

impl CardKey {
    /// The card's key for `key`, with the platform's modifier held when
    /// `command`; `None` for a key the card doesn't take.
    fn of(key: &str, command: bool) -> Option<Self> {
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
            "space" => Self::Space,
            "n" => Self::Note,
            digit => match digit.parse::<usize>() {
                Ok(number @ 1..=9) => Self::Number(number),
                _ => return None,
            },
        })
    }
}

impl QuestionCard {
    /// A key pressed on the card or on something inside it.
    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.key(&event.keystroke, event.is_held, window, cx) {
            cx.stop_propagation();
        }
    }

    /// Does what `keystroke` does, `held` when it is a repeat; returns whether
    /// the card took it. Esc and ⌘↵ count from anywhere inside the card, the
    /// rest only on the card itself. A held Esc or Enter is swallowed, so key
    /// repeat neither declines nor sends.
    fn key(
        &mut self,
        keystroke: &Keystroke,
        held: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if keystroke.key != "escape" && self.armed.take().is_some() {
            cx.notify();
        }
        let modifiers = keystroke.modifiers;
        let command = modifiers.platform || modifiers.control;
        let Some(key) = CardKey::of(&keystroke.key, command) else {
            return false;
        };
        let anywhere = matches!(key, CardKey::Escape | CardKey::Submit);
        if !anywhere && (!self.focus.is_focused(window) || modifiers.alt) {
            return false;
        }
        if key == CardKey::Escape && self.place == Place::Panel {
            return false;
        }
        if held && matches!(key, CardKey::Escape | CardKey::Enter | CardKey::Submit) {
            return true;
        }
        match key {
            CardKey::Escape => self.escape(window, cx),
            CardKey::Enter => self.confirm(window, cx),
            CardKey::Submit => self.submit(window, cx),
            CardKey::Move(delta) => self.change(|form| form.move_focus(delta), window, cx),
            CardKey::Step(delta) => self.change(|form| form.step_by(delta), window, cx),
            CardKey::Space => self.change(|form| form.pick(form.focus()), window, cx),
            CardKey::Note => return self.open_note(window, cx),
            CardKey::Number(number) => {
                self.change(|form| form.press_number(number), window, cx);
            }
        }
        true
    }

    /// Tab and Shift+Tab step `delta` places through the Questions and the
    /// review. Past either end, and from a field or a button, they pass on to
    /// the window, so the keyboard can leave the card.
    pub(super) fn on_tab(&mut self, delta: isize, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.armed = None;
        if !self.focus.is_focused(window) {
            cx.propagate();
            return;
        }
        let before = self.form.as_ref().map(Form::step);
        self.change(|form| form.step_by(delta), window, cx);
        if self.form.as_ref().map(Form::step) == before {
            cx.propagate();
        }
    }

    /// Esc: the first arms a decline, a second while it is armed declines.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.armed.take().is_some() {
            self.deliver(Answer::Decline, window, cx);
        } else if self.sending.is_none() {
            self.armed = Some(cx.spawn(async move |card, cx| {
                cx.background_executor().timer(DECLINE_ARMED).await;
                let _gone = card.update(cx, |card, cx| {
                    card.armed = None;
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    /// ↑ in the free-text field goes to the option above it; in the note, back
    /// to the choices.
    pub(super) fn on_field_up(
        &mut self,
        _: &MoveUp,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let delta = if self.in_other(window, cx) { -1 } else { 0 };
        self.leave_field(delta, window, cx);
    }

    /// ↓ in the note goes back to the choices; the free-text choice is the
    /// last of them, so there it does nothing.
    pub(super) fn on_field_down(
        &mut self,
        _: &MoveDown,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.in_other(window, cx) {
            cx.stop_propagation();
        } else {
            self.leave_field(0, window, cx);
        }
    }

    /// Enter in a field goes on, as it does on the choices; with ⌘ or Ctrl it
    /// sends.
    pub(super) fn on_field_enter(
        &mut self,
        enter: &Enter,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.typing(window, cx) {
            return;
        }
        cx.stop_propagation();
        self.armed = None;
        if enter.secondary {
            self.submit(window, cx);
        } else {
            self.confirm(window, cx);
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

    /// Takes the keyboard from a field back to the card and moves it `delta`
    /// choices; does nothing while no field has it.
    fn leave_field(&mut self, delta: isize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.typing(window, cx) {
            return;
        }
        cx.stop_propagation();
        window.focus(&self.focus, cx);
        self.armed = None;
        self.change(|form| form.move_focus(delta), window, cx);
        cx.notify();
    }

    /// What `keystroke` does wherever the keyboard is in the card, without the
    /// window dispatching it: a field's own keys included.
    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn press_as_typed(
        &mut self,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let enter = Enter {
            secondary: keystroke.modifiers.secondary(cx),
            shift: false,
        };
        match keystroke.key.as_str() {
            "tab" => {
                let delta = if keystroke.modifiers.shift { -1 } else { 1 };
                self.on_tab(delta, window, cx);
            }
            "escape" if self.typing(window, cx) => self.on_field_escape(&Escape, window, cx),
            "enter" if self.typing(window, cx) => self.on_field_enter(&enter, window, cx),
            "up" if self.typing(window, cx) => self.on_field_up(&MoveUp, window, cx),
            "down" if self.typing(window, cx) => self.on_field_down(&MoveDown, window, cx),
            _ => {
                self.key(keystroke, false, window, cx);
            }
        }
    }

    /// Appends `text` to the field that has the keyboard, the note's or else
    /// the free-text one.
    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn type_as_typed(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        use gpui::Focusable as _;

        let note = self.notes.focus_handle(cx).is_focused(window);
        let field = if note { &self.notes } else { &self.other };
        let value = format!("{}{text}", field.read(cx).value());
        field.update(cx, |field, cx| field.set_value(value.clone(), window, cx));
        if note {
            self.change(|form| form.set_notes(&value), window, cx);
        } else {
            self.change(|form| form.set_other(&value), window, cx);
        }
    }
}
