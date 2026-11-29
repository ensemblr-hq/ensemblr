//! Claude's Questions as a card above the composer, in the Main window's
//! Task view and in the Quick panel. The card renders the prompt
//! `state::task` keeps (`model::question`) and turns keys and clicks into
//! changes to it; `keys` has the keyboard.
//!
//! The card measures itself: its width decides whether a preview goes
//! beside the options or under them and how many key hints fit.
//!
//! In the Main window the card is never taller than the window allows: its
//! header and footer stay put while the Question, its choices, the preview
//! and the note scroll between them, and `reveal` keeps the choice the
//! keyboard is on in view.

use std::time::Duration;

use concierge_core::Harness;
use ensemblr_ui::language::FollowsLanguage as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, ScrollHandle, Size,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window, canvas, div, px,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::Scrollbar;
use gpui_component::v_flex;

use crate::model::harness::note_placeholder;
use crate::model::question::{QuestionForm, Step};
use crate::state::task::TaskModel;
use crate::ui::keyboard::{FocusNext, FocusPrevious};
use crate::ui::parts::{NEEDS_YOU_EDGE, attention_card, brand};
use crate::words::tr;

mod choices;
mod footer;
mod frame;
mod keys;
mod preview;
mod reveal;
#[cfg(test)]
mod tests;

/// Where the card is, which decides what Esc does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// The Main window's Task view: Esc, twice, declines.
    MainWindow,
    /// The Quick panel: Esc closes the panel, and the Questions wait.
    QuickPanel,
}

/// How wide the card must be for a preview to go beside the options.
const SIDE_BY_SIDE_WIDTH: f32 = 720.;

/// How wide the card's border is in the Main window, which its measure
/// leaves out. In the Quick panel it has none.
const CARD_BORDER: f32 = 1.;

/// How much of the window's height the card leaves to the rest of the
/// Task view in the Main window, and the least it keeps for itself.
const WINDOW_ROOM: f32 = 200.;
const LEAST_HEIGHT: f32 = 240.;

/// How long a first Esc waits for the second that declines.
const DECLINE_ARMED: Duration = Duration::from_secs(2);

/// Says whether the card may take the keyboard when new Questions come: not
/// while the user is writing something elsewhere.
pub(crate) type MayClaim = Box<dyn Fn(&Window, &App) -> bool>;

/// What the parts of the card need to know about it as it draws.
#[derive(Debug, Clone, Copy)]
struct Look {
    /// The preview goes beside the options.
    side_by_side: bool,
    /// Where the keyboard is.
    keys: Keys,
    /// A first Esc asked whether to decline.
    armed: bool,
    /// The card's width, for the key hints that fit.
    width: Pixels,
    placement: Placement,
}

/// Where the keyboard is, as the card shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keys {
    /// Outside the card, in the composer or another window: the card's keys
    /// don't work, so it shows none of them.
    Elsewhere,
    /// In the note's field: the card's keys work, the choices stay unlit.
    Note,
    /// On the card itself or in "Other"'s field: the choice the keyboard is
    /// on shows it.
    Choices,
}

impl Keys {
    /// The choice the keyboard is on shows it.
    fn lit(self) -> bool {
        self == Self::Choices
    }

    /// The card's keys work.
    fn engaged(self) -> bool {
        self != Self::Elsewhere
    }
}

/// The card for the oldest Questions a Task waits on.
pub(crate) struct QuestionCard {
    model: Entity<TaskModel>,
    focus: FocusHandle,
    /// The field under "Other".
    other: Entity<InputState>,
    /// The field for a note on the answer.
    notes: Entity<InputState>,
    /// The Harness the note field's placeholder names.
    harness: Harness,
    /// The Questions the card shows, by their request.
    request: Option<String>,
    /// The request and Question the fields hold the text of.
    filled: Option<(String, usize)>,
    /// Where the keyboard was on the open Question when last followed, so
    /// moving it onto "Other" or off it moves it into or out of the field.
    was_on_other: bool,
    /// Whether the last answer had failed when last followed, so a new
    /// failure brings the keyboard back to the card.
    was_failed: bool,
    /// New Questions came: take the keyboard on the next frame.
    claim: bool,
    may_claim: MayClaim,
    placement: Placement,
    /// Set by a first Esc; a second Esc while it runs declines.
    armed: Option<Task<()>>,
    /// The card's size when last drawn.
    size: Size<Pixels>,
    /// Scrolls the Question, its choices, the preview and the note.
    scroll: ScrollHandle,
    /// The step and choice last brought into view.
    revealed: Option<(Step, usize)>,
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
        let other = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || tr("question-other-placeholder"))
        });
        let harness = model.read(cx).harness();
        let note = note_placeholder(harness);
        let notes = cx.new(|cx| InputState::new(window, cx).placeholder(note));
        let subscriptions = vec![
            cx.observe_in(&model, window, |this, _, window, cx| {
                this.follow(window, cx);
            }),
            ensemblr_ui::language::observe_in(window, cx, |this, window, cx| {
                let note = note_placeholder(this.harness);
                this.notes
                    .update(cx, |notes, cx| notes.set_placeholder(note, window, cx));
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
            harness,
            request: None,
            filled: None,
            was_on_other: false,
            was_failed: false,
            claim: false,
            may_claim,
            placement,
            armed: None,
            size: Size::default(),
            scroll: ScrollHandle::new(),
            revealed: None,
            _subscriptions: subscriptions,
        };
        card.follow(window, cx);
        card
    }

    /// Whether there are Questions to show.
    pub(crate) fn is_asking(&self, cx: &App) -> bool {
        self.model.read(cx).question_form().is_some()
    }

    /// "Other"'s field, or with `notes` the note's, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn field(&self, notes: bool) -> Entity<InputState> {
        if notes {
            self.notes.clone()
        } else {
            self.other.clone()
        }
    }

    /// Changes the answers with `change`.
    fn edit(&self, change: impl FnOnce(&mut QuestionForm), cx: &mut Context<'_, Self>) {
        self.model
            .update(cx, |model, cx| model.edit_answers(change, cx));
    }

    /// Keeps the card in step with the prompt: the fields hold the open
    /// Question's text, new Questions and a failed answer take the
    /// keyboard, and "Other"'s field has it exactly while the keyboard is
    /// on "Other".
    fn follow(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let harness = self.model.read(cx).harness();
        if self.harness != harness {
            self.harness = harness;
            self.notes.update(cx, |notes, cx| {
                notes.set_placeholder(note_placeholder(harness), window, cx);
            });
        }
        let model = self.model.read(cx);
        let failed = model.answer_failed();
        let Some(form) = model.question_form() else {
            self.request = None;
            self.filled = None;
            self.armed = None;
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
            self.armed = None;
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
        if failed && !self.was_failed {
            window.focus(&self.focus, cx);
        }
        self.was_failed = failed;
        cx.notify();
    }

    /// Whether one of the card's text fields has the keyboard.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        self.in_other(window, cx) || self.notes.read(cx).focus_handle(cx).is_focused(window)
    }

    fn in_other(&self, window: &Window, cx: &App) -> bool {
        self.other.read(cx).focus_handle(cx).is_focused(window)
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

    /// Notes the card's size, and draws it again when it changed. `inside`
    /// is the box inside the card's border, which the measuring element
    /// fills.
    /// The card's size around `inside`, its border included.
    fn outer(&self, inside: Bounds<Pixels>) -> Size<Pixels> {
        let border = match self.placement {
            Placement::MainWindow => px(2. * CARD_BORDER),
            Placement::QuickPanel => px(0.),
        };
        Size::new(inside.size.width + border, inside.size.height + border)
    }

    fn measured(&mut self, inside: Bounds<Pixels>, cx: &mut Context<'_, Self>) {
        let size = self.outer(inside);
        if self.size != size {
            self.size = size;
            cx.notify();
        }
    }

    fn look(&self, window: &Window, cx: &App) -> Look {
        Look {
            side_by_side: self.size.width >= px(SIDE_BY_SIDE_WIDTH),
            keys: if self.focus.is_focused(window) || self.in_other(window, cx) {
                Keys::Choices
            } else if self.typing(window, cx) {
                Keys::Note
            } else {
                Keys::Elsewhere
            },
            armed: self.armed.is_some(),
            width: self.size.width,
            placement: self.placement,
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
        let agent = self.model.read(cx).harness().agent();
        let sending = self.model.read(cx).is_sending_answers();
        let failed = self.model.read(cx).answer_failed();
        let look = self.look(window, cx);
        let body = match form.step() {
            Step::Question(_) => choices::question(self, &form, look, cx),
            Step::Review => frame::review(&form, cx),
        };
        let view = cx.entity().downgrade();
        let measure = canvas(
            move |bounds, _, cx| {
                // Read before writing: gpui-fast draws every view that read
                // the card again after it is updated, changed or not.
                if let Some(view) = view.upgrade()
                    && view.read(cx).size != view.read(cx).outer(bounds)
                {
                    view.update(cx, |card, cx| card.measured(bounds, cx));
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let (frame, most) = match self.placement {
            Placement::MainWindow => {
                let most = window.viewport_size().height - px(WINDOW_ROOM);
                // Its edge in the accent: the Task needs the user here.
                (
                    attention_card(cx).border_color(brand(cx).opacity(NEEDS_YOU_EDGE)),
                    Some(most.max(px(LEAST_HEIGHT))),
                )
            }
            // The panel is the card's surface already: a frame of its own
            // would nest one box in another. The panel scrolls the card
            // with Claude's answer.
            Placement::QuickPanel => (v_flex().gap_3().pt_1(), None),
        };
        // Only a Question keeps the tallest one's height, so stepping
        // between them doesn't jump; the review takes its own.
        let least = match form.step() {
            Step::Question(_) => choices::body_height(&form, look.side_by_side),
            Step::Review => px(0.),
        };
        let middle = div()
            .relative()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .id("question-scroll")
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(div().min_h(least).child(body)),
            )
            .child(Scrollbar::vertical(&self.scroll));
        frame
            .id("question-card")
            .key_context("QuestionCard")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(|card, _: &FocusNext, window, cx| card.on_tab(1, window, cx)))
            .on_action(cx.listener(|card, _: &FocusPrevious, window, cx| {
                card.on_tab(-1, window, cx);
            }))
            .capture_action(cx.listener(Self::on_field_up))
            .capture_action(cx.listener(Self::on_field_down))
            .capture_action(cx.listener(Self::on_field_enter))
            .capture_action(cx.listener(Self::on_field_escape))
            .relative()
            .w_full()
            .min_h_0()
            .when_some(most, gpui::Styled::max_h)
            .child(measure)
            .child(div().flex_none().child(frame::header(&form, agent, cx)))
            .child(middle)
            .children(failed.then(|| div().flex_none().child(frame::failure(cx))))
            .child(
                div()
                    .flex_none()
                    .child(footer::footer(&form, agent, look, sending, window, cx)),
            )
            .into_any_element()
    }
}
