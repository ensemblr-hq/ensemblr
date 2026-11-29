//! The compute queue's job card: what resting on a row opens beside it.
//!
//! A raised card floating over the window, to the row's right when there is
//! room and under or over it when there is none. The full command in the
//! house command box (Copy inside) comes first; under it quiet label and
//! value rows in groups: who queued the job and when, where it runs, how
//! earlier runs of the command went, what its processes use. A fact the
//! daemon doesn't know or that doesn't apply to the job is left out; one
//! still on its way is a quiet bar in the row's place, so the card keeps its
//! height when it arrives.
//!
//! The card stays open while the pointer is on its row, on it, or crossing
//! the gap between them: it is wrapped in an invisible halo of
//! [`ensemblr_ui::tooltip::BESIDE_GAP`] that counts as the card for the
//! pointer, and `state::agent::job_card::JobCard` waits a short grace before
//! closing it. GPUI's own tooltips can't do this (`docs/gpui.md` §Tooltips),
//! so the card is drawn like the timeline rail's: deferred, over everything,
//! at a position worked out from the row's bounds in the frame it is drawn.

use ensemblr_ui::commands::command_chip_clamped;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::space;
use ensemblr_ui::tooltip::{BESIDE_GAP, keep_clear, place_beside, surface};
use ensemblr_ui::type_ramp::{SMALL, TypeRamp as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Edges, Entity, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Point, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, canvas, div, point, px, relative, size,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::agent::job_card::{Card, Outcome, Timing};
use crate::model::agent::modes::QueuedBy;
use crate::state::agent::job_card::JobCard;
use crate::strings::agent::modes as words;
use crate::ui::chat::timeline::row::tabular;

/// The card's width, in px, where the window has the room.
const WIDTH: f32 = 360.;

/// The lines of the command the card shows before it cuts the rest with an
/// ellipsis; the Copy icon copies all of it.
const COMMAND_LINES: usize = 8;

/// How wide the label column is, in px.
const LABEL_WIDTH: f32 = 96.;

/// The thickness of the progress bar under the typical duration, in px.
const BAR: f32 = space::TIGHT;

/// The size of the dot that tells how the last run ended, in px.
const DOT: f32 = space::INLINE - 2.;

/// How wide the quiet bars are that stand in for facts on their way, in px.
const WAITING_TYPICAL: f32 = 56.;
const WAITING_LAST: f32 = 168.;
const WAITING_USAGE: f32 = 200.;

/// The thickness of those bars, in px.
const WAITING_BAR: f32 = space::INLINE;

/// The share of the ink that the bars of facts on their way and the progress
/// bar's track take.
const FAINT: f32 = 0.1;

/// The draw order of the card among the window's deferred elements: over the
/// rail's card, under the tooltips.
const PRIORITY: usize = 2;

/// How a fact's value is drawn.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    /// Text that wraps.
    Text(String),
    /// Text on one line, cut with an ellipsis: a Session's title.
    Line(String),
    /// A bar of this width in place of a value that is on its way.
    Waiting(f32),
    /// The typical duration, and for a run on its way through it, how far
    /// it has got.
    Typical {
        text: String,
        progress: Option<f32>,
        over: bool,
    },
    /// How a run ended, with a dot saying so.
    Ended { text: String, tone: Tone },
}

/// What a dot says of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Passed,
    Failed,
    Quiet,
}

/// One label and its value.
#[derive(Debug, Clone, PartialEq)]
struct Fact {
    label: &'static str,
    value: Value,
}

impl Fact {
    /// A fact of `label` and `value`.
    fn new(label: &'static str, value: Value) -> Self {
        Self { label, value }
    }
}

/// The facts of `card`, in groups that read together; a group with nothing
/// to say is left out. Their words are in the language on screen.
fn groups(card: &Card) -> Vec<Vec<Fact>> {
    let who = match &card.queued_by {
        QueuedBy::You => words::CARD_YOU.get().to_owned(),
        QueuedBy::Session(Some(name)) => name.clone(),
        QueuedBy::Session(None) => crate::strings::chat::tabs::NEW_CHAT.get().to_owned(),
    };
    let waited = match card.timing {
        Timing::Running { waited_ms, .. } => Some(words::span(waited_ms)),
        Timing::Queued(_) => None,
    };
    let when = match card.timing {
        Timing::Queued(position) => Fact::new(
            words::CARD_IN_LINE.get(),
            Value::Text(words::in_line(position)),
        ),
        Timing::Running { running_ms, .. } => Fact::new(
            words::CARD_RUNNING.get(),
            Value::Text(words::span(running_ms)),
        ),
    };
    let mut history = Vec::new();
    match (card.typical, card.room.history) {
        (Some(typical), _) => history.push(Fact::new(
            words::CARD_TYPICAL.get(),
            Value::Typical {
                text: words::typical(
                    &words::span(typical.typical_ms),
                    typical.over_ms().map(words::span).as_deref(),
                ),
                progress: typical.progress(),
                over: typical.over_ms().is_some(),
            },
        )),
        (None, true) => history.push(Fact::new(
            words::CARD_TYPICAL.get(),
            Value::Waiting(WAITING_TYPICAL),
        )),
        (None, false) => {}
    }
    match (card.last, card.room.history) {
        (Some(run), _) => history.push(Fact::new(
            words::CARD_LAST_RUN.get(),
            Value::Ended {
                text: words::last_run(&run, card.now),
                tone: match run.outcome {
                    Outcome::Exited(Some(0)) => Tone::Passed,
                    Outcome::Exited(Some(_)) => Tone::Failed,
                    Outcome::Exited(None) | Outcome::Cancelled => Tone::Quiet,
                },
            },
        )),
        (None, true) => history.push(Fact::new(
            words::CARD_LAST_RUN.get(),
            Value::Waiting(WAITING_LAST),
        )),
        (None, false) => {}
    }
    let usage = match (card.usage, card.room.usage) {
        (Some(usage), _) => Some(Value::Text(words::usage(&usage))),
        (None, true) => Some(Value::Waiting(WAITING_USAGE)),
        (None, false) => None,
    };
    let place = (!card.place.is_empty())
        .then(|| Fact::new(words::CARD_WORKSPACE.get(), Value::Text(card.place.clone())));
    let runs_in = words::runs_in(card.worktree.as_deref(), card.folder.as_deref())
        .map(|text| Fact::new(words::CARD_RUNS_IN.get(), Value::Text(text)));
    let log = card
        .log
        .clone()
        .map(|log| Fact::new(words::CARD_LOG.get(), Value::Text(log)));
    [
        vec![
            Fact::new(words::CARD_QUEUED_BY.get(), Value::Line(who)),
            Fact::new(
                words::CARD_QUEUED.get(),
                Value::Text(words::queued_at(
                    &words::clock_time(card.queued_at),
                    waited.as_deref(),
                )),
            ),
            when,
        ],
        place.into_iter().chain(runs_in).chain(log).collect(),
        history,
        usage
            .map(|value| Fact::new(words::CARD_USAGE.get(), value))
            .into_iter()
            .collect(),
    ]
    .into_iter()
    .filter(|group| !group.is_empty())
    .collect()
}

/// The ink of a run's dot.
fn tone_ink(tone: Tone, cx: &App) -> Hsla {
    let theme = cx.theme();
    match tone {
        Tone::Passed => theme.success,
        Tone::Failed => theme.danger,
        Tone::Quiet => theme.muted_foreground,
    }
}

/// A fact's value, drawn.
fn value_view(value: Value, cx: &App) -> AnyElement {
    let theme = cx.theme();
    match value {
        Value::Text(text) => div().child(text).into_any_element(),
        Value::Line(text) => div()
            .truncate()
            .child(SharedString::from(text))
            .into_any_element(),
        Value::Waiting(width) => div()
            .h(px(SMALL.line))
            .flex()
            .items_center()
            .child(
                div()
                    .h(px(WAITING_BAR))
                    .w(px(width))
                    .rounded_full()
                    .bg(theme.foreground.opacity(FAINT)),
            )
            .into_any_element(),
        Value::Typical {
            text,
            progress,
            over,
        } => v_flex()
            .gap(px(space::TIGHT))
            .child(div().child(text))
            .when_some(progress, |column, progress| {
                let fill = if over {
                    theme.warning
                } else {
                    theme.muted_foreground
                };
                column.child(
                    div()
                        .h(px(BAR))
                        .w_full()
                        .rounded_full()
                        .bg(theme.foreground.opacity(FAINT))
                        .child(div().h_full().w(relative(progress)).rounded_full().bg(fill)),
                )
            })
            .into_any_element(),
        Value::Ended { text, tone } => h_flex()
            .gap(px(space::INLINE))
            .items_start()
            .child(
                div()
                    .flex_none()
                    .h(px(SMALL.line))
                    .flex()
                    .items_center()
                    .child(div().size(px(DOT)).rounded_full().bg(tone_ink(tone, cx))),
            )
            .child(div().flex_1().min_w_0().child(text))
            .into_any_element(),
    }
}

/// One label and its value, on one row.
fn fact_row(fact: Fact, cx: &App) -> impl IntoElement + use<> {
    h_flex()
        .items_start()
        .gap(px(space::INLINE))
        .child(
            div()
                .flex_none()
                .w(px(LABEL_WIDTH))
                .text_color(cx.theme().muted_foreground)
                .child(fact.label),
        )
        .child(div().flex_1().min_w_0().child(value_view(fact.value, cx)))
}

/// The card's surface for `card`, `width` wide: the command, then its facts.
fn body(card: &Card, width: Pixels, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let command = (!card.command.is_empty()).then(|| {
        command_chip_clamped(
            "compute-job-card-command",
            card.command.clone(),
            COMMAND_LINES,
            cx,
        )
    });
    surface(cx)
        .px(px(space::STACK))
        .py(px(space::STACK))
        .w(width)
        .flex()
        .flex_col()
        .gap(px(space::STACK))
        .font_family(theme.font_family.clone())
        .text_small()
        .text_color(theme.popover_foreground)
        .children(command)
        .child(tabular(
            div()
                .flex()
                .flex_col()
                .gap(px(space::INLINE))
                .children(groups(card).into_iter().map(|group| {
                    v_flex()
                        .gap(px(space::TIGHT))
                        .children(group.into_iter().map(|one| fact_row(one, cx)))
                })),
        ))
}

/// The card inside its halo, `width` wide inside it: what the pointer on the
/// halo or the card tells `job_card`.
fn floating(
    card: &Card,
    width: Pixels,
    job_card: &Entity<JobCard>,
    cx: &App,
) -> impl IntoElement + use<> {
    let job_card = job_card.clone();
    let wrapper = div()
        .id("compute-job-card")
        .probe("compute-job-card")
        .occlude()
        .p(px(BESIDE_GAP))
        .w(width + px(2. * BESIDE_GAP))
        .on_hover(move |on, _, cx| {
            job_card.update(cx, |job_card, cx| job_card.card_hover(*on, cx));
        })
        .child(body(card, width, cx));
    ensemblr_ui::parts::no_text_selection(wrapper)
}

/// Where a card of `card` size goes for the row at `row`: beside it when
/// there is room, else under it, else over it, else as high up as the window
/// lets it, always `clear` of the window's edges. Never over the row's own
/// actions, which sit at its right end, unless the window leaves no other
/// spot.
fn place(
    row: Bounds<Pixels>,
    card: Size<Pixels>,
    viewport: Size<Pixels>,
    clear: Edges<Pixels>,
) -> Point<Pixels> {
    if let Some(beside) = place_beside(row, card, viewport, clear) {
        return beside;
    }
    let gap = px(BESIDE_GAP);
    let right = viewport.width - clear.right;
    let bottom = viewport.height - clear.bottom;
    let x = row.left().min(right - card.width).max(clear.left);
    let below = row.bottom() + gap;
    let above = row.top() - gap - card.height;
    let y = if below + card.height <= bottom {
        below
    } else if above >= clear.top {
        above
    } else {
        (bottom - card.height).max(clear.top)
    };
    point(x, y)
}

/// The card's width in a window `viewport` wide that keeps `clear` free.
fn width_in(viewport: Size<Pixels>, clear: Edges<Pixels>) -> Pixels {
    let room = viewport.width - clear.left - clear.right - px(2. * BESIDE_GAP);
    px(WIDTH).min(room).max(px(1.))
}

/// An invisible element over the whole row (which is `relative`) that draws
/// `card` over everything, placed by the row's bounds in this frame. The
/// canvas writes nothing: it lays the card out to learn its height, then
/// hands it to the window to draw last.
pub(super) fn anchor(card: Card, job_card: Entity<JobCard>) -> impl IntoElement + use<> {
    canvas(
        move |row, window, cx| {
            let viewport = window.viewport_size();
            let clear = keep_clear(window);
            let width = width_in(viewport, clear);
            let mut element = floating(&card, width, &job_card, cx).into_any_element();
            let outer = element.layout_as_root(
                size(
                    AvailableSpace::Definite(width + px(2. * BESIDE_GAP)),
                    AvailableSpace::MinContent,
                ),
                window,
                cx,
            );
            let halo = px(BESIDE_GAP);
            let inner = size(width, outer.height - halo * 2.);
            let at = place(row, inner, viewport, clear) - point(halo, halo);
            window.defer_draw(element, at, PRIORITY, None);
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests;
