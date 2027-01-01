//! The components that draw the view-model: [`Column`] lays out a row and
//! draws its entry, through one module per kind.

mod answer;
mod approval;
mod background;
mod changes;
mod frame;
mod grid;
mod lines;
mod notes;
mod prompt;
mod questions;
mod read_image;
mod sub_agent;
mod text;
mod tiles;
mod tool;
mod tool_detail;
mod work;

pub(super) use self::frame::PRESSED_OPACITY;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, InteractiveElement as _, IntoElement, ParentElement as _, ScrollHandle,
    SharedString, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex};

use super::actions::Actions;
use super::model::{Entry, InCard, Line};
use super::preset::Preset;
use super::spacing::{gap_above, joins_card};
use crate::type_ramp::TypeRamp as _;

pub use self::approval::{NEEDS_YOU_EDGE, approval_card};
pub use self::changes::fold_lift;
pub use self::frame::ROW_GROUP;
pub use self::grid::folded_row;
pub use self::notes::{CONTINUE_AT_RESET_OFF, CONTINUE_AT_RESET_ON};
pub use self::read_image::PREVIEW_HEIGHT;
pub use self::text::verbatim_style;
pub use self::tiles::{LONE_TILE, SNIPPET_LINES, TILE, tile_size};
pub use self::work::breath as work_breath;

/// The reading column's widest, in px. The composer and the cards match it.
pub const READING_WIDTH: f32 = 720.;

/// The history's gutter on either side of the column, in px.
pub const GUTTER: f32 = crate::space::PAGE;

/// How far an opened ledger's steps sit in from their head, its guide line
/// included: one step at every depth.
pub const STEP_INDENT: f32 = crate::space::CARD;

/// The guide line down the left of an opened ledger's steps.
const GUIDE: f32 = 2.;

/// How the app's timeline draws: its preset and its callbacks.
#[derive(Debug, Clone)]
pub struct Column {
    /// Wording and density.
    pub preset: Preset,
    /// What the user's actions do.
    pub actions: Rc<Actions>,
    /// How wide the column drew last, once something measured it: what a
    /// turn's file grid fits its first row to. Clones share it.
    width: Rc<Cell<Option<f32>>>,
    /// Where each opened output box is scrolled to, by its line's key.
    /// Clones share it.
    scrolls: Rc<RefCell<HashMap<SharedString, ScrollHandle>>>,
}

impl Column {
    /// A column with `preset`, acting through `actions`.
    #[must_use]
    pub fn new(preset: Preset, actions: Actions) -> Self {
        Self {
            preset,
            actions: Rc::new(actions),
            width: Rc::default(),
            scrolls: Rc::default(),
        }
    }

    /// The scroll position of the output box the line `key` opened. A box
    /// that just opened shows its end, where a program says how it went.
    fn scroll_at_end(&self, key: &SharedString) -> ScrollHandle {
        let mut scrolls = self.scrolls.borrow_mut();
        let scroll = scrolls.entry(key.clone()).or_insert_with(|| {
            let scroll = ScrollHandle::new();
            scroll.scroll_to_bottom();
            scroll
        });
        scroll.clone()
    }

    /// Forgets where the output box of the line `key` was scrolled to, since
    /// the line is closed.
    fn forget_scroll(&self, key: &SharedString) {
        self.scrolls.borrow_mut().remove(key);
    }

    /// How wide the column is, as it last drew; the widest it gets before
    /// anything measured it.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.width.get().unwrap_or(READING_WIDTH)
    }

    /// The row at `index` of `lines`: its entry, in the reading column,
    /// with the room above it the spacing rules give. It is the hover
    /// group [`ROW_GROUP`], so what it shows on hover follows the whole row.
    ///
    /// Between two steps the room sits inside the rail, which runs on unbroken
    /// down the ledger, and in a card's frame, which has no gap. A card under a
    /// stacked card joins its frame and squares its top.
    pub fn row(&self, lines: &[Line], index: usize, cx: &mut App) -> Div {
        let Some(line) = lines.get(index) else {
            return div();
        };
        let before = index.checked_sub(1).and_then(|before| lines.get(before));
        let gap = gap_above(before, line);
        let (outside, inside) = if line.step
            && (line.in_card != InCard::Outside || before.is_some_and(|before| before.step))
        {
            (0., gap)
        } else {
            (gap, 0.)
        };
        let joined = before.is_some_and(|before| joins_card(before, line));
        let content = match &line.entry {
            Entry::SubAgent(card) if joined => sub_agent::card(self, &line.id, card, true, cx),
            _ => self.entry(line, cx),
        };
        h_flex()
            .group(ROW_GROUP)
            .w_full()
            .justify_center()
            .px(px(GUTTER))
            .pt(px(outside))
            .text_reading()
            .child(
                div()
                    .debug_selector(|| "timeline-column".to_owned())
                    .w_full()
                    .max_w(px(READING_WIDTH))
                    .child(if line.step {
                        sub_agent::in_frame(step(content, inside, cx), line, cx)
                    } else {
                        content
                    }),
            )
    }

    /// A canvas that notes how wide its parent drew, which fills the
    /// column, and draws the view again when that changed: a file grid
    /// that measured a new width fits its first row to it next frame.
    fn width_probe(&self) -> impl IntoElement + use<> {
        let width = self.width.clone();
        gpui::canvas(
            move |bounds, window, cx| {
                let now = f32::from(bounds.size.width);
                if width.get().is_none_or(|was| (was - now).abs() > 0.5) {
                    width.set(Some(now));
                    let view = window.current_view();
                    cx.defer(move |cx| cx.notify(view));
                }
            },
            |_, (), _, _| {},
        )
        // Pinned to the corner: unpinned, it would sit after its siblings.
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// The Markdown plugin an answer in this column draws with: the rich
    /// pieces its preset turns on, pictures through its `media`.
    #[must_use]
    pub fn answers(&self) -> crate::markdown::Answers {
        crate::markdown::Answers::answer(self.preset.shown()).media(self.actions.media.clone())
    }

    /// `line`'s entry, drawn alone, without the column's spacing or width.
    pub fn entry(&self, line: &Line, cx: &mut App) -> AnyElement {
        let id = &line.id;
        match &line.entry {
            Entry::Prompt(prompt) => prompt::prompt(self, id, prompt, cx),
            Entry::Answer(answer) => answer::answer(self, id, answer, cx),
            Entry::Printed(printed) => answer::printed(self, id, printed, cx),
            Entry::BackgroundEnd(end) => background::end(self, id, end, cx),
            Entry::Thinking(thinking) => notes::thinking(self, id, thinking, cx),
            Entry::Tool(call) => tool::call(self, id, call, cx),
            Entry::SubAgent(card) => sub_agent::card(self, id, card, false, cx),
            Entry::SubAgentResult(result) => sub_agent::result(self, id, result, cx),
            Entry::Tasks(list) => lines::tasks(self, id, list, cx),
            Entry::Approval(approval) => approval::approval(self, id, approval, cx),
            Entry::Questions(questions) => questions::questions(self, id, questions, cx),
            Entry::Changes(changes) => changes::changes(self, id, changes, cx),
            Entry::Notice(notice) => notes::notice(self, id, notice, cx),
            Entry::Failure(failure) => notes::failure(self, id, failure, cx),
            Entry::Loading => lines::loading(cx),
            Entry::Work(work) => work::work(self, id, work, cx),
            Entry::Working(working) => work::working(self, id, working, cx),
            Entry::Slot => self
                .actions
                .slot
                .as_ref()
                .map_or_else(|| div().into_any_element(), |slot| slot(id, cx)),
        }
    }
}

/// One of an opened ledger's steps, set in under its head on a guide line,
/// `room` below the step before it. A line's hover reaches [`frame::INSET`]
/// past its words on either side, as its head's does, so a nested line's
/// marks and durations end in the column every line's end in, and its
/// hover at its head's right edge.
fn step(content: AnyElement, room: f32, cx: &App) -> AnyElement {
    div()
        .pt(px(room))
        .pl(px(STEP_INDENT - GUIDE))
        .border_l(px(GUIDE))
        .border_color(cx.theme().border)
        .child(content)
        .into_any_element()
}

#[cfg(test)]
mod tests;
