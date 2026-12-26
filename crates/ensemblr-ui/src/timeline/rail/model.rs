//! The rail's rules, as plain arithmetic: which prompt is current, where a
//! jump lands, whether the rail shows at all, and which ticks fit.

use std::ops::Range;

use gpui::SharedString;

use crate::timeline::draw::READING_WIDTH;
use crate::timeline::words::preview_text;

/// The height of one tick's row, in px: ticks sit this far apart, and the
/// rows touch, so each tick's hit target fills the room around it.
pub const PITCH: f32 = crate::space::STACK;

/// The rail's width, its ticks' hit target, in px. It stays in the room
/// left of the reading column that tables keep to (ADR 0135).
pub const RAIL_WIDTH: f32 = 24.;

/// Where the rail's left edge sits, in px: just inside the history's own
/// left edge, so it is always in the same place, whatever the width.
pub const EDGE: f32 = crate::space::TIGHT;

/// The least room between the rail and the reading column, in px, so a
/// tick never touches text.
pub(super) const DOCK_GAP: f32 = crate::space::INLINE;

/// The fewest prompts the rail shows for: with one there is nowhere to go.
pub const MIN_PROMPTS: usize = 2;

/// How far the reading column's left edge must sit from the history's, in
/// px, for the rail to show: the rail at [`EDGE`], then 8 px of clear room
/// (`DOCK_GAP`).
pub const CLEARANCE: f32 = EDGE + RAIL_WIDTH + DOCK_GAP;

/// The room the rail leaves above and below its ticks, in px.
pub(super) const RAIL_PAD: f32 = 12.;

/// How many ticks at a cut end of a long rail fade out, to say there is
/// more past them: about 60 px of rail, as long as the fade was when the
/// ticks sat 20 px apart.
pub(super) const FADE: usize = 5;

/// How far under the viewport's top a row may start and still be the one
/// the reader is at, in px: the room a prompt keeps above its bubble.
pub(super) const SLACK: f32 = crate::space::PAGE;

/// The most characters of a reply the preview keeps; three lines show.
const REPLY_MOST: usize = 400;

/// Where a prompt is, as the app's list holds it. A history that loads in
/// pages ticks the prompts it hasn't loaded too, each by a key of the
/// app's own (Ensemblr's is the entry's `seq`), above or below the rows it
/// holds. The order is the history's: every one above comes before every
/// row, and every row before every one below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// Older than every row the list holds.
    Above(u64),
    /// This row of the list.
    Row(usize),
    /// Newer than every row the list holds.
    Below(u64),
}

/// One of the user's prompts, as the rail knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailPrompt {
    /// Where it is: what a jump goes to.
    pub place: Place,
    /// The preview's title: the prompt's first line.
    pub title: SharedString,
    /// The preview's body: the start of the reply, as plain text on one
    /// line. Empty while there is none.
    pub reply: SharedString,
}

impl RailPrompt {
    /// The prompt at `row` that says `prompt`, answered so far with the
    /// Markdown `reply`.
    #[must_use]
    pub fn new(row: usize, prompt: &str, reply: &str) -> Self {
        Self::at(Place::Row(row), prompt, reply)
    }

    /// The prompt at `place` that says `prompt`, answered so far with the
    /// Markdown `reply`.
    #[must_use]
    pub fn at(place: Place, prompt: &str, reply: &str) -> Self {
        let title = prompt
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default();
        let reply = preview_text(reply)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let reply = if reply.chars().count() > REPLY_MOST {
            format!("{}…", reply.chars().take(REPLY_MOST).collect::<String>())
        } else {
            reply
        };
        Self {
            place,
            title: title.to_owned().into(),
            reply: reply.into(),
        }
    }
}

/// Which way a jump goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// To the prompt before.
    Previous,
    /// To the prompt after.
    Next,
}

/// The prompt the reader is at, by its index in `prompts`: the last one
/// that starts at or above `anchor`, the row at the viewport's top, one
/// the list hasn't loaded above its rows among them. Above the first
/// prompt, the first. `None` before anything was measured.
#[must_use]
pub fn current(prompts: &[RailPrompt], anchor: Option<usize>) -> Option<usize> {
    let anchor = Place::Row(anchor?);
    if prompts.is_empty() {
        return None;
    }
    Some(
        prompts
            .iter()
            .rposition(|prompt| prompt.place <= anchor)
            .unwrap_or(0),
    )
}

/// Where a jump `step` from `anchor` lands, by index in `prompts`.
///
/// Inside a turn, below its prompt, Previous goes back to that prompt;
/// at a prompt it goes to the one before. Above the first prompt, Next
/// goes to it.
#[must_use]
pub fn target(prompts: &[RailPrompt], anchor: Option<usize>, step: Step) -> Option<usize> {
    let at = current(prompts, anchor)?;
    let anchor = Place::Row(anchor?);
    let place = prompts.get(at)?.place;
    match step {
        Step::Previous if place < anchor => Some(at),
        Step::Previous => at.checked_sub(1),
        Step::Next if place > anchor => Some(at),
        Step::Next => Some(at + 1).filter(|next| *next < prompts.len()),
    }
}

/// Whether the rail shows: `count` prompts are enough, and a history
/// `width` px wide leaves it room between its left edge and the reading
/// column, which centres at [`READING_WIDTH`] at most.
#[must_use]
pub fn shows(count: usize, width: f32) -> bool {
    count >= MIN_PROMPTS && (width - READING_WIDTH) / 2. >= CLEARANCE
}

/// How many ticks fit a rail `height` px tall, at least one.
#[must_use]
pub fn slots(height: f32) -> usize {
    // Truncation is the point: a slot is a whole tick row.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a non-negative count of whole rows"
    )]
    let slots = ((height - 2. * RAIL_PAD) / PITCH).floor().max(1.) as usize;
    slots
}

/// The prompts the rail draws a tick for when `slots` ticks fit: all of
/// them when they fit, else a run of `slots` around `current`.
#[must_use]
pub fn span(count: usize, current: Option<usize>, slots: usize) -> Range<usize> {
    if count <= slots {
        return 0..count;
    }
    let middle = current.unwrap_or(count - 1);
    let start = middle.saturating_sub(slots / 2).min(count - slots);
    start..start + slots
}

/// How strongly the tick of prompt `index` draws in `span`, out of
/// `count`: whole, unless it is among the last [`FADE`] before a cut end.
#[must_use]
pub fn strength(index: usize, span: &Range<usize>, count: usize) -> f32 {
    let from_start = index - span.start;
    let from_end = span.end - 1 - index;
    let near = |gap: usize, cut: bool| {
        if cut && gap < FADE {
            // A small count, exact in f32.
            #[expect(clippy::cast_precision_loss, reason = "at most FADE")]
            let strength = (gap + 1) as f32 / (FADE + 1) as f32;
            strength
        } else {
            1.
        }
    };
    near(from_start, span.start > 0).min(near(from_end, span.end < count))
}

/// How a tick near the current one is magnified, by its distance from it:
/// its length in px and how far its colour goes from the resting ink toward
/// the strong ink. The ticks right beside it most, two away a touch less,
/// the rest not at all. The current tick itself draws in full, not here.
#[must_use]
pub const fn falloff(distance: usize) -> Option<(f32, f32)> {
    match distance {
        1 => Some((12., 0.3)),
        2 => Some((10.5, 0.15)),
        _ => None,
    }
}
