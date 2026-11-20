//! The card's keyboard. The numbers pick a choice, and in a single choice
//! with more to come also go on; Up and Down move between the choices,
//! Space toggles one, Enter goes on and finally sends, Left, Right and Tab
//! step between Questions and the review, and N opens a note.
//!
//! Esc in the Main window asks first: one Esc arms a decline for a moment,
//! a second declines. In the Quick panel Esc closes the panel and the
//! Questions keep waiting. "Other" and the note are text fields; while one
//! has the keyboard the shortcuts type into it, and Up, Down, Enter and Esc
//! take the keyboard back out of it.

use gpui::{Context, KeyDownEvent, Window};
use gpui_component::input::{Enter, Escape, MoveDown, MoveUp};

use super::{DECLINE_ARMED, Placement, QuestionCard};
use crate::model::question::QuestionForm;
use crate::state::task::TaskModel;

/// A key the card takes while no field has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardKey {
    Escape,
    Enter,
    /// Up or Down: the keyboard moves through the choices.
    Move(isize),
    /// Left, Right or Tab: on to another Question or the review.
    Step(isize),
    Space,
    Note,
    Number(usize),
}

impl CardKey {
    /// The card's key for `key`, with Shift held when `shift`.
    fn of(key: &str, shift: bool) -> Option<Self> {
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

impl QuestionCard {
    /// The card's own keys, while no field has the keyboard.
    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if self.typing(window, cx) || modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let Some(key) = CardKey::of(&keystroke.key, modifiers.shift) else {
            return;
        };
        let taken = if event.is_held && matches!(key, CardKey::Escape | CardKey::Enter) {
            // A held Esc or Enter repeats: only a second press declines,
            // and only a fresh one sends the review (ADR 0038).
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

    /// Tab and Shift+Tab step through the Questions and the review. Past the
    /// last step, or before the first, and from a field that has the
    /// keyboard, they pass on to the window, so the keyboard can leave the
    /// card.
    pub(super) fn on_tab(&mut self, delta: isize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.typing(window, cx) {
            cx.propagate();
            return;
        }
        let step = |card: &Self, cx: &Context<'_, Self>| {
            card.model.read(cx).question_form().map(QuestionForm::step)
        };
        let before = step(self, cx);
        self.armed = None;
        self.press(CardKey::Step(delta), window, cx);
        if step(self, cx) == before {
            cx.propagate();
        }
    }

    /// Does what `key`, other than Esc, does; returns whether it was taken.
    fn press(&self, key: CardKey, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        match key {
            CardKey::Escape => return false,
            CardKey::Enter => self.model.update(cx, TaskModel::confirm_answers),
            CardKey::Move(delta) => self.edit(|form| form.move_focus(delta), cx),
            CardKey::Step(delta) => self.edit(|form| form.step_by(delta), cx),
            CardKey::Space => self.edit(QuestionForm::toggle_focused, cx),
            CardKey::Note => return self.open_note(window, cx),
            CardKey::Number(number) => self.edit(|form| form.press_number(number), cx),
        }
        true
    }

    /// Arms a decline as the first Esc does, with no timer to disarm it,
    /// for the snapshot scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn arm_decline(&mut self, cx: &mut Context<'_, Self>) {
        self.armed = Some(gpui::Task::ready(()));
        cx.notify();
    }

    /// Esc on the card. In the Main window the first one arms a decline and
    /// a second one while it is armed declines; returns whether it was
    /// taken. The Quick panel closes on Esc before the card sees it.
    fn escape(&mut self, cx: &mut Context<'_, Self>) -> bool {
        if self.placement == Placement::QuickPanel {
            return false;
        }
        if self.armed.take().is_some() {
            self.model.update(cx, TaskModel::decline_questions);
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

    /// Up in "Other" goes to the option above it; in the note, back to the
    /// choices.
    pub(super) fn on_field_up(
        &mut self,
        _: &MoveUp,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let delta = if self.in_other(window, cx) { -1 } else { 0 };
        self.leave_field(delta, window, cx);
    }

    /// Down in the note goes back to the choices; "Other" is the last of
    /// them, so there it does nothing.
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

    /// Enter in a field goes on, as it does on the choices.
    pub(super) fn on_field_enter(
        &mut self,
        enter: &Enter,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if enter.secondary || !self.typing(window, cx) {
            return;
        }
        cx.stop_propagation();
        self.model.update(cx, TaskModel::confirm_answers);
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
        if !self.typing(window, cx) {
            return;
        }
        cx.stop_propagation();
        window.focus(&self.focus, cx);
        self.edit(|form| form.move_focus(delta), cx);
    }
}
