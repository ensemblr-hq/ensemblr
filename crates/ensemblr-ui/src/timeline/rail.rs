//! The timeline's rail: a thin column of ticks against the history's left
//! edge, vertically centred, one per prompt the user wrote, to jump between
//! them. The tick of the prompt the reader is at is longer and in the
//! accent. The ticks always show, in a soft ink at rest; they lift to the
//! full secondary ink while the pointer is on the rail's strip
//! ([`Rail::wake`]) and while a jump from the keyboard shows its card.
//! Hovering a tick previews its prompt and the start of its reply in a
//! floating card; clicking it scrolls that prompt to the top. Previous and
//! next prompt go the same way from the keyboard, and show the card for a
//! moment. Below [`MIN_PROMPTS`] prompts, or in a window too narrow to keep
//! it clear of the reading column ([`shows`]), it draws nothing. A long
//! conversation shows the ticks that fit around the current one, and fades
//! the ends that are cut.
//!
//! An app adds it to its history in four steps:
//!
//! 1. Make one per history: `cx.new(|_| Rail::new(on_jump))`, where
//!    `on_jump(place, window, cx)` scrolls the app's list so the prompt at
//!    [`Place::Row`] is at the top (`MessageScrollerState::scroll_to_item`,
//!    `ListState::scroll_to`). A history that loads in pages also ticks the
//!    prompts it hasn't loaded, at [`Place::Above`] or [`Place::Below`] by
//!    a key of its own; a jump there is the app's to load, then scroll to.
//! 2. Hand it the prompts whenever the rows change:
//!    `rail.update(cx, |rail, cx| rail.set_prompts(prompts, cx))`, each a
//!    [`RailPrompt::new(row, prompt_text, reply_markdown)`](RailPrompt::new),
//!    or [`RailPrompt::at`] a [`Place`].
//! 3. Let it measure: in the scrolling area, put `rail.read(cx).probe()`'s
//!    [`Probe::viewport`] before the list, wrap each row the list draws in
//!    [`Probe::row`], and put the rail itself after the list, in the same
//!    `relative` parent.
//! 4. Bind [`PreviousPrompt`] and [`NextPrompt`] to keys and route them to
//!    `rail.update(cx, |rail, cx| rail.jump(Step::Previous, window, cx))`.

mod draw;
mod model;
mod probe;

use std::rc::Rc;
use std::time::Duration;

use gpui::{App, Context, IntoElement, Render, Task, Window, actions};

pub use self::draw::watch;
pub use self::model::{
    CLEARANCE, EDGE, MIN_PROMPTS, PITCH, Place, RAIL_WIDTH, RailPrompt, Step, current, falloff,
    shows, slots, span, strength, target,
};
pub use self::probe::Probe;

actions!(
    timeline,
    [
        /// Scrolls the history to the prompt before the one the reader is at.
        PreviousPrompt,
        /// Scrolls the history to the prompt after the one the reader is at.
        NextPrompt
    ]
);

/// How long a jump from the keyboard shows the card of the prompt it
/// landed on.
pub const PREVIEW_FOR: Duration = Duration::from_millis(1600);

/// What a jump does: scrolls the app's list so the prompt at the [`Place`]
/// is at its top, loading it first when the list doesn't hold it.
pub type OnJump = Rc<dyn Fn(Place, &mut Window, &mut App)>;

/// The rail of one history.
pub struct Rail {
    prompts: Vec<RailPrompt>,
    probe: Probe,
    on_jump: OnJump,
    /// The prompt whose tick the pointer is on.
    hovered: Option<usize>,
    /// Whether the pointer is on the rail's strip: its ticks lift.
    awake: bool,
    /// The prompt a jump from the keyboard landed on, while its card shows.
    previewed: Option<usize>,
    clearing: Option<Task<()>>,
    /// What the last render drew from, to tell when the probe moved on.
    drawn: Drawn,
}

impl std::fmt::Debug for Rail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rail")
            .field("prompts", &self.prompts.len())
            .field("hovered", &self.hovered)
            .field("previewed", &self.previewed)
            .finish_non_exhaustive()
    }
}

/// What a render drew from: all of it the rail shows that scrolling can
/// change.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drawn {
    /// The current prompt, by index in [`Rail::prompts`].
    at: Option<usize>,
    size: Option<(f32, f32)>,
}

impl Rail {
    /// A rail with no prompts yet, jumping through `on_jump`.
    pub fn new(on_jump: impl Fn(Place, &mut Window, &mut App) + 'static) -> Self {
        Self {
            prompts: Vec::new(),
            probe: Probe::default(),
            on_jump: Rc::new(on_jump),
            hovered: None,
            awake: false,
            previewed: None,
            clearing: None,
            drawn: Drawn {
                at: None,
                size: None,
            },
        }
    }

    /// The probe its history measures with.
    #[must_use]
    pub fn probe(&self) -> Probe {
        self.probe.clone()
    }

    /// The prompts it ticks, in the order of their rows.
    #[must_use]
    pub fn prompts(&self) -> &[RailPrompt] {
        &self.prompts
    }

    /// Ticks `prompts`, in the order of their rows.
    pub fn set_prompts(&mut self, prompts: Vec<RailPrompt>, cx: &mut Context<'_, Self>) {
        if prompts != self.prompts {
            self.hovered = self.hovered.filter(|index| *index < prompts.len());
            self.previewed = self.previewed.filter(|index| *index < prompts.len());
            self.prompts = prompts;
            cx.notify();
        }
    }

    /// The prompt the reader is at, by index in [`Rail::prompts`].
    #[must_use]
    pub fn current(&self) -> Option<usize> {
        current(&self.prompts, self.probe.anchor())
    }

    /// The prompt marked in the rail as it was last drawn, by index in
    /// [`Rail::prompts`]: behind [`Rail::current`] while a redraw is due.
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub const fn marked(&self) -> Option<usize> {
        self.drawn.at
    }

    /// What a render would draw from, as the probe measures now.
    fn measured(&self) -> Drawn {
        Drawn {
            at: self.current(),
            size: self.probe.size(),
        }
    }

    /// Whether it draws, as the last frame measured.
    #[must_use]
    pub fn showing(&self) -> bool {
        self.probe
            .size()
            .is_some_and(|(width, _)| shows(self.prompts.len(), width))
    }

    /// Jumps a `step` from the prompt the reader is at, and shows the card
    /// of the one it lands on for [`PREVIEW_FOR`]. Whether there was one.
    pub fn jump(&mut self, step: Step, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        let Some(to) = target(&self.prompts, self.probe.anchor(), step) else {
            return false;
        };
        self.jump_to(to, window, cx);
        if self.showing() {
            self.previewed = Some(to);
            self.clearing = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PREVIEW_FOR).await;
                let _gone = this.update(cx, |this, cx| {
                    this.previewed = None;
                    cx.notify();
                });
            }));
        }
        true
    }

    /// Scrolls to the prompt at `index` of [`Rail::prompts`].
    pub fn jump_to(&mut self, index: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(prompt) = self.prompts.get(index) {
            (self.on_jump)(prompt.place, window, cx);
            cx.notify();
        }
    }

    /// The pointer came onto the tick of `index`, or left it: its card
    /// shows while it is there.
    pub fn hover(&mut self, index: usize, hovered: bool, cx: &mut Context<'_, Self>) {
        let now = if hovered {
            Some(index)
        } else {
            self.hovered.filter(|was| *was != index)
        };
        if now != self.hovered {
            self.hovered = now;
            self.previewed = None;
            cx.notify();
        }
    }

    /// The pointer came onto the rail's strip, or left it: its ticks lift
    /// while it is there. Scenes call it to draw the rail awake.
    pub fn wake(&mut self, awake: bool, cx: &mut Context<'_, Self>) {
        if awake != self.awake {
            self.awake = awake;
            cx.notify();
        }
    }

    /// Whether its ticks lift from their resting ink: the pointer is on the
    /// strip or a tick, or a jump from the keyboard is showing its card.
    #[must_use]
    pub const fn lit(&self) -> bool {
        self.awake || self.hovered.is_some() || self.previewed.is_some()
    }

    /// The prompt whose card shows.
    const fn carded(&self) -> Option<usize> {
        match self.hovered {
            Some(index) => Some(index),
            None => self.previewed,
        }
    }
}

impl Render for Rail {
    /// Draws the rail from what the probe measures now, and keeps that for
    /// [`watch`] to tell when the drawing is out of date.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.drawn = self.measured();
        draw::rail(self, cx)
    }
}

#[cfg(test)]
mod tests;
