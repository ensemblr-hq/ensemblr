//! Claude's Questions as a card above the composer, in the Main window's
//! Task view and in the Quick panel. The card renders the prompt
//! `state::task` keeps (`model::question`) and turns keys and clicks into
//! changes to it.
//!
//! Keyboard first: the numbers pick a choice, Up and Down move between
//! them, Space toggles one, Enter goes on and finally sends, Left, Right and
//! Tab step between Questions and the review, N opens a note, and Esc
//! declines. "Other" and the note are text fields; while one has the
//! keyboard the shortcuts type into it, and Up, Down, Enter and Esc take
//! the keyboard back out of it.

use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Styled as _, Subscription, Window, div,
};
use gpui_component::input::{Enter, Escape, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::v_flex;

use crate::model::question::{QuestionForm, Step};
use crate::state::task::TaskModel;
use crate::ui::parts::brand;

mod choices;
mod frame;
#[cfg(test)]
mod tests;

/// Where the card is, which decides where an option's preview goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// The Main window's Task view: the preview beside the options when the
    /// window is wide enough, under them otherwise.
    MainWindow,
    /// The Quick panel, always wide enough for both side by side.
    QuickPanel,
}

/// How wide the Main window must be for a preview to go beside the options.
const SIDE_BY_SIDE_WIDTH: f32 = 1_000.;

/// Says whether the card may take the keyboard when new Questions come: not
/// while the user is writing something elsewhere.
pub(crate) type MayClaim = Box<dyn Fn(&Window, &App) -> bool>;

/// The card for the oldest Questions a Task waits on.
pub(crate) struct QuestionCard {
    model: Entity<TaskModel>,
    focus: FocusHandle,
    /// The field under "Other".
    other: Entity<InputState>,
    /// The field for a note on the answer.
    notes: Entity<InputState>,
    /// The Questions the card shows, by their request.
    request: Option<String>,
    /// The request and Question the fields hold the text of.
    filled: Option<(String, usize)>,
    /// Where the keyboard was on the open Question when last followed, so
    /// moving it onto "Other" or off it moves it into or out of the field.
    was_on_other: bool,
    /// New Questions came: take the keyboard on the next frame.
    claim: bool,
    may_claim: MayClaim,
    placement: Placement,
    _subscriptions: Vec<Subscription>,
}

impl QuestionCard {
    pub(crate) fn new(
        model: Entity<TaskModel>,
        placement: Placement,
        may_claim: MayClaim,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let other = cx.new(|cx| InputState::new(window, cx).placeholder("Type your own answer"));
        let notes = cx
            .new(|cx| InputState::new(window, cx).placeholder("Add a note for Claude (optional)"));
        let subscriptions = vec![
            cx.observe_in(&model, window, |this, _, window, cx| {
                this.follow(window, cx);
            }),
            cx.subscribe(&other, |this, other, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = other.read(cx).value().to_string();
                    this.edit(|form| form.set_other(&text), cx);
                }
            }),
            cx.subscribe(&notes, |this, notes, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = notes.read(cx).value().to_string();
                    this.edit(|form| form.set_notes(&text), cx);
                }
            }),
        ];
        let mut card = Self {
            model,
            focus: cx.focus_handle(),
            other,
            notes,
            request: None,
            filled: None,
            was_on_other: false,
            claim: false,
            may_claim,
            placement,
            _subscriptions: subscriptions,
        };
        card.follow(window, cx);
        card
    }

    /// Whether there are Questions to show.
    pub(crate) fn is_asking(&self, cx: &App) -> bool {
        self.model.read(cx).question_form().is_some()
    }

    /// Whether the card or one of its fields has the keyboard.
    pub(crate) fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// Changes the answers with `change`.
    fn edit(&self, change: impl FnOnce(&mut QuestionForm), cx: &mut Context<'_, Self>) {
        self.model
            .update(cx, |model, cx| model.edit_answers(change, cx));
    }

    /// Keeps the card in step with the prompt: the fields hold the open
    /// Question's text, new Questions take the keyboard, and "Other"'s
    /// field has it exactly while the keyboard is on "Other".
    fn follow(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let model = self.model.read(cx);
        let Some(form) = model.question_form() else {
            self.request = None;
            self.filled = None;
            cx.notify();
            return;
        };
        let request = form.request().to_owned();
        let open = match form.step() {
            Step::Question(index) => Some((request.clone(), index)),
            Step::Review => None,
        };
        let draft = open
            .as_ref()
            .and_then(|(_, index)| form.draft(*index))
            .map(|draft| (draft.other().to_owned(), draft.notes().to_owned()));
        let on_other = form.is_on_other();
        if self.request.as_deref() != Some(request.as_str()) {
            self.request = Some(request);
            self.claim = true;
        }
        if let (Some(open), Some((other, notes))) = (open, draft)
            && self.filled.as_ref() != Some(&open)
        {
            self.filled = Some(open);
            self.other
                .update(cx, |field, cx| field.set_value(other, window, cx));
            self.notes
                .update(cx, |field, cx| field.set_value(notes, window, cx));
        }
        if on_other != self.was_on_other {
            self.was_on_other = on_other;
            let in_other = self.other.read(cx).focus_handle(cx).is_focused(window);
            if on_other && self.focus.is_focused(window) {
                self.other.update(cx, |field, cx| field.focus(window, cx));
            } else if !on_other && in_other {
                window.focus(&self.focus, cx);
            }
        }
        cx.notify();
    }

    /// Whether one of the card's text fields has the keyboard.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.in_other(window, cx) || self.notes.read(cx).focus_handle(cx).is_focused(window)
    }

    /// The card's own keys, while no field has the keyboard.
    fn on_key_down(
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
        let handled = match keystroke.key.as_str() {
            "escape" => {
                self.model.update(cx, TaskModel::decline_questions);
                true
            }
            "enter" => {
                self.model.update(cx, TaskModel::confirm_answers);
                true
            }
            "up" => self.step_focus(-1, cx),
            "down" => self.step_focus(1, cx),
            "left" => self.step_through(-1, cx),
            "right" => self.step_through(1, cx),
            "tab" => self.step_through(if modifiers.shift { -1 } else { 1 }, cx),
            "space" => {
                self.edit(QuestionForm::toggle_focused, cx);
                true
            }
            "n" => self.open_note(window, cx),
            key => match key.parse::<usize>() {
                Ok(number @ 1..=9) => {
                    self.edit(|form| form.press_number(number), cx);
                    true
                }
                _ => false,
            },
        };
        if handled {
            cx.stop_propagation();
        }
    }

    fn step_focus(&self, delta: isize, cx: &mut Context<'_, Self>) -> bool {
        self.edit(|form| form.move_focus(delta), cx);
        true
    }

    fn step_through(&self, delta: isize, cx: &mut Context<'_, Self>) -> bool {
        self.edit(|form| form.step_by(delta), cx);
        true
    }

    /// Opens the note field of the open Question and gives it the keyboard.
    fn open_note(&self, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let open = self
            .model
            .read(cx)
            .question_form()
            .is_some_and(|form| form.current().is_some());
        if open {
            self.edit(QuestionForm::open_note, cx);
            self.notes.update(cx, |field, cx| field.focus(window, cx));
        }
        open
    }

    /// Up in "Other" goes to the option above it; in the note, back to the
    /// choices.
    fn on_field_up(&mut self, _: &MoveUp, window: &mut Window, cx: &mut Context<'_, Self>) {
        let delta = if self.in_other(window, cx) { -1 } else { 0 };
        self.leave_field(delta, window, cx);
    }

    /// Down in the note goes back to the choices; "Other" is the last of
    /// them, so there it does nothing.
    fn on_field_down(&mut self, _: &MoveDown, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.in_other(window, cx) {
            cx.stop_propagation();
        } else {
            self.leave_field(0, window, cx);
        }
    }

    fn in_other(&self, window: &Window, cx: &App) -> bool {
        self.other.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Enter in a field goes on, as it does on the choices.
    fn on_field_enter(&mut self, enter: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        if enter.secondary || !self.typing(window, cx) {
            return;
        }
        cx.stop_propagation();
        self.model.update(cx, TaskModel::confirm_answers);
    }

    /// Esc in a field takes the keyboard back to the choices; a second Esc
    /// declines.
    fn on_field_escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<'_, Self>) {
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

    /// Whether the preview goes beside the options.
    fn side_by_side(&self, window: &Window) -> bool {
        match self.placement {
            Placement::QuickPanel => true,
            Placement::MainWindow => window.viewport_size().width >= gpui::px(SIDE_BY_SIDE_WIDTH),
        }
    }
}

impl Render for QuestionCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if std::mem::take(&mut self.claim) && (self.may_claim)(window, cx) {
            window.focus(&self.focus, cx);
        }
        let Some(form) = self.model.read(cx).question_form().cloned() else {
            return div().into_any_element();
        };
        let sending = self.model.read(cx).is_sending_answers();
        let keyboard = self.focus.contains_focused(window, cx);
        let body = match form.step() {
            Step::Question(_) => {
                choices::question(self, &form, self.side_by_side(window), keyboard, cx)
            }
            Step::Review => frame::review(&form, cx),
        };
        v_flex()
            .id("question-card")
            .key_context("QuestionCard")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .capture_action(cx.listener(Self::on_field_up))
            .capture_action(cx.listener(Self::on_field_down))
            .capture_action(cx.listener(Self::on_field_enter))
            .capture_action(cx.listener(Self::on_field_escape))
            .w_full()
            .gap_3()
            .p_3p5()
            .rounded_xl()
            .border_1()
            .border_color(if keyboard {
                brand().opacity(0.55)
            } else {
                brand().opacity(0.3)
            })
            .bg(brand().opacity(0.05))
            .child(frame::header(&form, cx))
            .child(body)
            .child(frame::footer(&form, sending, cx))
            .into_any_element()
    }
}
