//! An agent's Questions as the card both apps draw: one Question at a time,
//! its options and a free-text choice, and with more than one a review of
//! every answer before they are sent.
//!
//! [`QuestionCard`] owns the answers as far as they got, its keyboard
//! (`keys`) and the sending of them. An app says which Questions wait and how
//! an answer reaches the agent.
//!
//! The card measures itself: its width decides whether a preview goes beside
//! the options or under them. In a window it is never taller than the window
//! allows: its header and footer stay put while the Question, its choices,
//! the preview and the note scroll between them, and `reveal` keeps the choice
//! the keyboard is on in view.

use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, Pixels, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, canvas, div, px,
};
use gpui_component::input::Enter;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_component::{ActiveTheme as _, IconName, v_flex};

use crate::focus::{FocusNext, FocusPrevious};
use crate::language::FollowsLanguage as _;
use crate::parts::attention_card;
use crate::theme;
use crate::timeline::NEEDS_YOU_EDGE;
use crate::words::{tr, tr_with};

mod choices;
mod footer;
mod form;
mod frame;
mod keys;
mod preview;
mod reveal;
#[cfg(test)]
mod tests;

use form::{Form, Step};

/// The key context the card's own bindings live in.
const CONTEXT: &str = "QuestionCard";

/// How wide the card must be, inside its border, for a preview to go beside
/// the options.
const SIDE_BY_SIDE_WIDTH: f32 = 718.;

/// How much of the window's height the card leaves to the rest of the view
/// around it, and the least it keeps for itself.
const WINDOW_ROOM: f32 = 200.;
const LEAST_HEIGHT: f32 = 240.;

/// How long a first Esc waits for the second that declines.
const DECLINE_ARMED: Duration = Duration::from_secs(2);

/// How tall the fade over the last visible row is.
const FADE: f32 = 28.;

/// One Question, as the agent asked it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// A short label for it, shown as a chip or a step.
    pub header: String,
    /// The whole question.
    pub question: String,
    /// Whether several options may be picked.
    pub multi_select: bool,
    /// The options the agent offers.
    pub options: Vec<Choice>,
}

/// One option of a [`Question`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// Exactly what the agent wrote: the reply repeats it. The card turns a
    /// trailing "(Recommended)" into a tag.
    pub label: String,
    /// What picking it means.
    pub description: String,
    /// A mockup, snippet or comparison to show beside it, in Markdown or as a
    /// drawing.
    pub preview: Option<String>,
}

/// What the card shows for one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The Harness's name, as text (ADR 0131).
    pub agent: SharedString,
    /// The Questions, in the agent's order.
    pub questions: Vec<Question>,
}

/// The user's answer to one Question; nothing picked and no text leaves it
/// unanswered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    /// The labels of the options picked, exactly as the agent wrote them.
    pub picked: Vec<String>,
    /// The free text, trimmed, when its choice is chosen and something is
    /// typed.
    pub other: Option<String>,
    /// The note, trimmed, when there is one.
    pub notes: Option<String>,
}

/// What the user did with a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// One reply per Question, in order.
    Replies(Vec<Reply>),
    /// The user declined to answer.
    Decline,
}

/// Where the card is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In a window: a card with its own edge that scrolls inside. Esc twice
    /// declines.
    Window,
    /// In a panel that is the card's surface and scrolls it. The card leaves
    /// Esc to the panel, which closes on it while the Questions wait.
    Panel,
}

/// A step of [`QuestionCard::stage`].
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Staged {
    /// A keystroke, written as GPUI parses it.
    Press(&'static str),
    /// Text typed into the field that has the keyboard.
    Type(&'static str),
}

/// Binds navigation and fresh field Enter routing in `cx`; each app calls once at start.
pub fn bind_keys(cx: &mut App) {
    use gpui::{Action as _, Unbind};
    let secondary = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys(["enter", secondary].map(|key| {
        KeyBinding::new(
            key,
            Unbind(Enter::name_for_type().into()),
            Some("QuestionCard > Input"),
        )
    }));
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, Some(CONTEXT)),
        KeyBinding::new("shift-tab", FocusPrevious, Some(CONTEXT)),
    ]);
}

/// Takes a request and its answer to the agent; the task resolves to whether
/// it arrived.
type Send = Rc<dyn Fn(String, Answer, &mut App) -> Task<bool>>;

/// Where the keyboard is, as the card shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keyboard {
    /// Outside the card: the card's keys don't work, so it shows none of them.
    Elsewhere,
    /// In the note's field: the card's keys work, the choices stay unlit.
    Note,
    /// On the card itself or in the free-text field: the choice the keyboard
    /// is on shows it.
    Choices,
}

/// What the parts of the card need to know about it as it draws.
#[derive(Debug, Clone, Copy)]
struct Look {
    place: Place,
    /// The preview goes beside the options.
    side_by_side: bool,
    keyboard: Keyboard,
    /// A first Esc asked whether to decline.
    armed: bool,
    /// An answer is on its way.
    sending: bool,
}

/// The card for the Questions that wait.
pub struct QuestionCard {
    place: Place,
    send: Send,
    focus: FocusHandle,
    /// The field under the free-text choice.
    other: Entity<InputState>,
    /// The field for a note on the answer.
    notes: Entity<InputState>,
    /// The Harness's name, for the words that say who asks.
    agent: SharedString,
    /// The Questions on screen and the answers to them.
    form: Option<Form>,
    /// The answer on its way. It stays once one arrived, until another
    /// request is followed.
    sending: Option<Task<()>>,
    /// Whether the last answer didn't arrive.
    failed: bool,
    /// Set by a first Esc; a second Esc while it runs declines.
    armed: Option<Task<()>>,
    /// The card's width inside its border when last drawn.
    width: Pixels,
    /// Scrolls the Question, its choices, the preview and the note.
    scroll: ScrollHandle,
    /// The step and choice last brought into view.
    revealed: Option<(Step, usize)>,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for QuestionCard {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("QuestionCard")
            .field("place", &self.place)
            .field("form", &self.form)
            .finish_non_exhaustive()
    }
}

impl QuestionCard {
    /// A card with nothing to show in `place`, whose answers go out through
    /// `send`. `send` runs inside the card's own update, so it must not touch
    /// the card. The card runs one send at a time.
    pub fn new(
        place: Place,
        send: impl Fn(String, Answer, &mut App) -> Task<bool> + 'static,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let other = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || tr("ui-question-other-placeholder"))
        });
        let notes = cx.new(|cx| InputState::new(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(
                &other,
                window,
                |card, field, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = field.read(cx).value().to_string();
                        card.change(|form| form.set_other(&text), window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &notes,
                window,
                |card, field, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = field.read(cx).value().to_string();
                        card.change(|form| form.set_notes(&text), window, cx);
                    }
                },
            ),
            crate::language::observe_in(window, cx, |card, window, cx| {
                card.name_the_note(window, cx);
            }),
        ];
        Self {
            place,
            send: Rc::new(send),
            focus: cx.focus_handle().tab_stop(true),
            other,
            notes,
            agent: SharedString::default(),
            form: None,
            sending: None,
            failed: false,
            armed: None,
            width: px(0.),
            scroll: ScrollHandle::new(),
            revealed: None,
            _subscriptions: subscriptions,
        }
    }

    /// Shows the Questions waiting under the request `waiting` reads, or
    /// nothing for `None`. The request on screen keeps its answers and costs
    /// one string comparison: `asked` is read only for a new one. Returns
    /// whether new Questions came, so the app can decide whether they may take
    /// the keyboard.
    pub fn follow(
        &mut self,
        waiting: impl for<'a> Fn(&'a App) -> Option<&'a str>,
        asked: impl FnOnce(&App) -> Asked,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if self.form.as_ref().map(Form::request) == waiting(cx) {
            return false;
        }
        self.form = waiting(cx).map(str::to_owned).map(|request| {
            let asked = asked(cx);
            self.agent = asked.agent;
            Form::new(request, asked.questions)
        });
        self.sending = None;
        self.failed = false;
        self.armed = None;
        self.revealed = None;
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.name_the_note(window, cx);
        self.fill(window, cx);
        cx.notify();
        self.form.is_some()
    }

    /// Presses keys and types text as a user would, for a snapshot scene. A
    /// decline it arms stays armed.
    ///
    /// # Panics
    ///
    /// A [`Staged::Press`] that GPUI can't parse as a keystroke.
    #[cfg(any(test, feature = "test-support"))]
    pub fn stage(&mut self, steps: &[Staged], window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        for step in steps {
            match *step {
                Staged::Press(key) => {
                    let Ok(keystroke) = gpui::Keystroke::parse(key) else {
                        panic!("{key} is no keystroke");
                    };
                    self.press_as_typed(&keystroke, window, cx);
                    if self.armed.is_some() {
                        self.armed = Some(Task::ready(()));
                    }
                }
                Staged::Type(text) => self.type_as_typed(text, window, cx),
            }
        }
    }

    /// Puts the note field's placeholder in the name of the Harness asking.
    fn name_the_note(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let placeholder = tr_with(
            "ui-question-note-for",
            &[("agent", self.agent.as_str().into())],
        );
        self.notes.update(cx, |notes, cx| {
            notes.set_placeholder(placeholder, window, cx);
        });
    }

    /// Puts the open Question's text in the two fields.
    fn fill(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (other, notes) = self
            .form
            .as_ref()
            .and_then(Form::current)
            .map_or_else(Default::default, |(_, _, draft)| {
                (draft.other().to_owned(), draft.notes().to_owned())
            });
        self.other
            .update(cx, |field, cx| field.set_value(other, window, cx));
        self.notes
            .update(cx, |field, cx| field.set_value(notes, window, cx));
    }

    /// Changes the answers with `edit`, unless one is on its way: the card
    /// shows what went. A change of step refills the fields, and one of step
    /// or choice moves the keyboard after it.
    fn change(
        &mut self,
        edit: impl FnOnce(&mut Form),
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.sending.is_some() {
            return;
        }
        let Some(form) = &mut self.form else {
            return;
        };
        let before = (form.step(), form.focus());
        edit(form);
        let after = (form.step(), form.focus());
        self.armed = None;
        if before.0 != after.0 {
            self.fill(window, cx);
        }
        if before != after {
            self.settle_keyboard(window, cx);
        }
        cx.notify();
    }

    /// Puts the keyboard where the current choice wants it, if it was in the
    /// card: the free-text field while that choice is current, else the card
    /// itself.
    fn settle_keyboard(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.focus.contains_focused(window, cx) {
            return;
        }
        if self.form.as_ref().is_some_and(Form::is_on_other) {
            self.other.update(cx, |field, cx| field.focus(window, cx));
        } else {
            window.focus(&self.focus, cx);
        }
    }

    /// Takes the keyboard to the card and changes the answers with `edit`: a
    /// click on the card.
    fn click(
        &mut self,
        edit: impl FnOnce(&mut Form),
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        window.focus(&self.focus, cx);
        self.change(edit, window, cx);
    }

    /// Enter: goes on to the next Question or the review, or sends the answers
    /// when there is nowhere further to go.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let mut confirmed = None;
        self.change(|form| confirmed = Some(form.confirm()), window, cx);
        if confirmed == Some(form::Confirmed::Send) {
            self.submit(window, cx);
        }
    }

    /// Sends the answers as they stand. Questions left unanswered go as such.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(replies) = self.form.as_ref().map(Form::replies) {
            self.deliver(Answer::Replies(replies), window, cx);
        }
    }

    /// Takes `answer` to the agent, unless an answer is already on its way. A
    /// failed one keeps the answers for another try and gives the keyboard
    /// back to the card.
    fn deliver(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.sending.is_some() {
            return;
        }
        let Some(request) = self.form.as_ref().map(|form| form.request().to_owned()) else {
            return;
        };
        let arriving = (self.send)(request, answer, cx);
        self.failed = false;
        self.armed = None;
        self.sending = Some(cx.spawn_in(window, async move |card, cx| {
            let arrived = arriving.await;
            let _gone = card.update_in(cx, |card, window, cx| {
                if !arrived {
                    card.sending = None;
                    card.failed = true;
                    if card.focus.contains_focused(window, cx) {
                        window.focus(&card.focus, cx);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Opens the open Question's note and gives its field the keyboard;
    /// returns whether there was a Question to note.
    fn open_note(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let open = self.form.as_ref().and_then(Form::current).is_some();
        if open {
            self.change(Form::open_note, window, cx);
            self.notes.update(cx, |field, cx| field.focus(window, cx));
        }
        open
    }

    /// Whether the free-text field has the keyboard.
    fn in_other(&self, window: &Window, cx: &App) -> bool {
        self.other.focus_handle(cx).is_focused(window)
    }

    /// Whether one of the card's text fields has the keyboard.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.in_other(window, cx) || self.notes.focus_handle(cx).is_focused(window)
    }

    /// Notes the card's width, and draws it again when it changed.
    fn measured(&mut self, inside: Bounds<Pixels>, cx: &mut Context<'_, Self>) {
        if self.width != inside.size.width {
            self.width = inside.size.width;
            cx.notify();
        }
    }

    /// What the card looks like now.
    fn look(&self, window: &Window, cx: &App) -> Look {
        Look {
            place: self.place,
            side_by_side: self.width >= px(SIDE_BY_SIDE_WIDTH),
            keyboard: if self.focus.is_focused(window) || self.in_other(window, cx) {
                Keyboard::Choices
            } else if self.typing(window, cx) {
                Keyboard::Note
            } else {
                Keyboard::Elsewhere
            },
            armed: self.armed.is_some(),
            sending: self.sending.is_some(),
        }
    }

    /// The canvas that fills the card and reports its width.
    fn measure(cx: &mut Context<'_, Self>) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        canvas(
            move |bounds, _, cx| {
                // Read before writing: gpui-fast draws every view that read
                // the card again after it is updated, changed or not.
                if let Some(view) = view.upgrade()
                    && view.read(cx).width != bounds.size.width
                {
                    view.update(cx, |card, cx| card.measured(bounds, cx));
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// While rows sit below the body's edge, a fade over its last one says
    /// there is more to scroll to.
    fn more_below(&self, cx: &App) -> Option<impl IntoElement> {
        let hidden = self.scroll.max_offset().y + self.scroll.offset().y;
        (hidden > px(1.)).then(|| {
            let surface = cx.theme().popover;
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(FADE))
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(surface.opacity(0.), 0.),
                    gpui::linear_color_stop(surface, 1.),
                ))
        })
    }
}

impl Focusable for QuestionCard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for QuestionCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(form) = self.form.as_ref() else {
            return gpui::Empty.into_any_element();
        };
        let look = self.look(window, cx);
        let body = match form.step() {
            Step::Question(_) => choices::question(self, form, look, cx),
            Step::Review => frame::review(form, cx),
        };
        // Only a Question keeps the tallest one's height, so stepping between
        // them doesn't jump; the review takes its own.
        let least = match form.step() {
            Step::Question(_) => choices::body_height(form, look.side_by_side),
            Step::Review => px(0.),
        };
        let header = frame::header(form, &self.agent, cx);
        let footer = footer::footer(form, &self.agent, look, cx);
        let title = SharedString::from(tr_with(
            "ui-question-has-a-question",
            &[("agent", self.agent.as_str().into())],
        ));
        let (card, most) = match self.place {
            Place::Window => {
                let most = window.viewport_size().height - px(WINDOW_ROOM);
                (
                    // Its edge in the accent: the agent needs the user here.
                    attention_card(cx).border_color(theme::accent(cx).opacity(NEEDS_YOU_EDGE)),
                    Some(most.max(px(LEAST_HEIGHT))),
                )
            }
            // The panel is the card's surface already: a frame of its own would
            // nest one box in another.
            Place::Panel => (v_flex().gap_3().pt_1(), None),
        };
        let measure = Self::measure(cx);
        card.id("question-card")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .role(gpui::Role::Dialog)
            .aria_label(title)
            .capture_key_down(cx.listener(|card, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" && card.typing(window, cx) {
                    if !event.is_held {
                        let enter = Enter {
                            secondary: event.keystroke.modifiers.secondary(cx),
                            shift: event.keystroke.modifiers.shift,
                        };
                        card.on_field_enter(&enter, window, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(|card, _: &FocusNext, window, cx| card.on_tab(1, window, cx)))
            .on_action(cx.listener(|card, _: &FocusPrevious, window, cx| {
                card.on_tab(-1, window, cx);
            }))
            .capture_action(cx.listener(Self::on_field_up))
            .capture_action(cx.listener(Self::on_field_down))
            .capture_action(cx.listener(Self::on_field_enter))
            .capture_action(cx.listener(Self::on_field_escape))
            .capture_any_mouse_down(cx.listener(|card, _, _, cx| {
                if card.armed.take().is_some() {
                    cx.notify();
                }
            }))
            .relative()
            .w_full()
            .min_h_0()
            .when_some(most, gpui::Styled::max_h)
            .child(measure)
            .child(div().flex_none().child(header))
            .child(
                v_flex()
                    .relative()
                    .min_h_0()
                    .child(
                        div()
                            .id("question-body")
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(div().min_h(least).child(body)),
                    )
                    .scrollbar(&self.scroll, ScrollbarAxis::Vertical)
                    .children(self.more_below(cx)),
            )
            .children(self.failed.then(|| {
                div().flex_none().child(crate::settings_parts::alert(
                    IconName::CircleX,
                    theme::hues(cx).failed,
                    tr("ui-question-send-failed"),
                    cx,
                ))
            }))
            .child(div().flex_none().child(footer))
            .into_any_element()
    }
}
