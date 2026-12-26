//! The compute queue's job card: what resting on a row opens beside it.
//!
//! A raised card floating over the window, to the row's right when there is
//! room and under or over it when there is none. The full command in the
//! house command box (Copy inside) comes first; then one status line, which
//! says how far a running job is through its typical time or how long a
//! queued one has waited in line, and under it quiet label and value rows in
//! groups: who queued the job and when, where it runs, how earlier runs of
//! the command went, what its processes use. A fact the daemon doesn't know
//! or that doesn't apply to the job is left out; one still on its way is a
//! quiet bar in the row's place, so the card keeps its height when it
//! arrives.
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
use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Edges, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, SharedString, Size,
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

/// The thickness of the progress bar under the status line, in px.
const BAR: f32 = space::TIGHT;

/// The size of the dot that tells how the last run ended, in px.
const DOT: f32 = space::INLINE - 2.;

/// The lines a Workspace's name takes before the card cuts it.
const VALUE_LINES: usize = 2;

/// How wide the quiet bars are that stand in for facts on their way, in px.
const WAITING_LAST: f32 = 168.;
const WAITING_USAGE: f32 = 200.;

/// The thickness of those bars, in px.
const WAITING_BAR: f32 = space::INLINE;

/// The share of the ink that the bars of facts on their way and the progress
/// bar's track take.
const FAINT: f32 = 0.1;

/// The share of the ink the progress bar's fill takes: enough over the
/// track to read in the dark theme too.
const PROGRESS: f32 = 0.55;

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
    /// Text on at most [`VALUE_LINES`] lines, cut with an ellipsis: a
    /// Workspace's name.
    Clamped(String),
    /// Text in the muted ink: what says nothing about the job, only that
    /// there is nothing to say.
    Quiet(String),
    /// A bar of this width in place of a value that is on its way.
    Waiting(f32),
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
    [
        who_and_when(card),
        where_it_runs(card),
        history(card),
        usage(card),
    ]
    .into_iter()
    .filter(|group| !group.is_empty())
    .collect()
}

/// Who queued the job and when, and for a running one how long it waited.
fn who_and_when(card: &Card) -> Vec<Fact> {
    let who = match &card.queued_by {
        QueuedBy::You => words::CARD_YOU.get().to_owned(),
        QueuedBy::Session(Some(name)) => name.clone(),
        QueuedBy::Session(None) => crate::strings::chat::tabs::NEW_CHAT.get().to_owned(),
        QueuedBy::Automation => words::CARD_AUTOMATION.get().to_owned(),
    };
    let waited = match card.timing {
        Timing::Running { waited_ms, .. } => Some(words::span(waited_ms)),
        Timing::Queued { .. } => None,
    };
    vec![
        Fact::new(words::CARD_QUEUED_BY.get(), Value::Line(who)),
        Fact::new(
            words::CARD_QUEUED.get(),
            Value::Text(words::queued_at(
                &words::clock_time(card.queued_at),
                waited.as_deref(),
            )),
        ),
    ]
}

/// The job's Workspace (or what an automation's job belongs to), where it
/// runs and its log, those it has.
fn where_it_runs(card: &Card) -> Vec<Fact> {
    let label = match card.queued_by {
        QueuedBy::Automation => words::CARD_BELONGS_TO.get(),
        QueuedBy::You | QueuedBy::Session(_) => words::CARD_WORKSPACE.get(),
    };
    let place =
        (!card.place.is_empty()).then(|| Fact::new(label, Value::Clamped(card.place.clone())));
    let runs_in = words::runs_in(card.worktree.as_deref(), card.folder.as_deref())
        .map(|text| Fact::new(words::CARD_RUNS_IN.get(), Value::Text(text)));
    let log = card
        .log
        .clone()
        .map(|log| Fact::new(words::CARD_LOG.get(), Value::Text(log)));
    place.into_iter().chain(runs_in).chain(log).collect()
}

/// How the latest earlier run ended, a bar while that is on its way, or that
/// there was none when the daemon says the command never ran.
fn history(card: &Card) -> Vec<Fact> {
    let value = match (card.last, card.room.history) {
        (Some(run), _) => Value::Ended {
            text: words::last_run(&run, card.now),
            tone: tone_of(run.outcome),
        },
        (None, true) => Value::Waiting(WAITING_LAST),
        (None, false) if card.first_run => Value::Quiet(words::CARD_NO_HISTORY.get().to_owned()),
        (None, false) => return Vec::new(),
    };
    vec![Fact::new(words::CARD_LAST_RUN.get(), value)]
}

/// The dot for how a run ended, `outcome`. Returns its tone.
fn tone_of(outcome: Outcome) -> Tone {
    match outcome {
        Outcome::Exited { code: Some(0) } => Tone::Passed,
        Outcome::Exited { code: Some(_) } => Tone::Failed,
        Outcome::Exited { code: None } | Outcome::Cancelled => Tone::Quiet,
    }
}

/// What the job's processes use, or a bar while that is on its way.
fn usage(card: &Card) -> Vec<Fact> {
    let value = match (card.usage, card.room.usage) {
        (Some(usage), _) => Value::Text(words::usage(&usage)),
        (None, true) => Value::Waiting(WAITING_USAGE),
        (None, false) => return Vec::new(),
    };
    vec![Fact::new(words::CARD_USAGE.get(), value)]
}

/// The bar under the status line.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Bar {
    /// None: nothing to measure the run against.
    Absent,
    /// Room for the bar, empty: the typical duration is on its way.
    Reserved,
    /// How far through the typical duration the run is, from 0 to 1.
    Progress(f32),
}

/// The line under the command: where the job stands in time.
#[derive(Debug, Clone, PartialEq)]
struct Status {
    text: String,
    /// Whether the run has gone past its typical duration, which the text
    /// and the bar say in the warning ink.
    over: bool,
    bar: Bar,
}

/// The status of `card`: a queued job's place in line, how long it has
/// waited and, where its command has one, its typical duration; a running job's time against the typical one, with a bar when
/// there is one to measure against, or room for it while it is on its way.
fn status(card: &Card) -> Status {
    match card.timing {
        Timing::Queued {
            position,
            waiting_ms,
        } => Status {
            text: words::status_queued(
                position,
                &words::span(waiting_ms),
                card.typical
                    .map(|typical| words::span(typical.typical_ms))
                    .as_deref(),
            ),
            over: false,
            bar: Bar::Absent,
        },
        Timing::Running { running_ms, .. } => {
            let elapsed = words::span(running_ms);
            match card.typical {
                Some(typical) => {
                    let over = typical.over_ms();
                    Status {
                        text: words::status_running(
                            &elapsed,
                            &words::span(typical.typical_ms),
                            over.map(words::span).as_deref(),
                        ),
                        over: over.is_some(),
                        bar: typical.progress().map_or(Bar::Absent, Bar::Progress),
                    }
                }
                None => Status {
                    text: words::status_running_alone(&elapsed),
                    over: false,
                    bar: if card.room.history {
                        Bar::Reserved
                    } else {
                        Bar::Absent
                    },
                },
            }
        }
    }
}

/// The status line, drawn: its text, the bar under it.
fn status_view(status: Status, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    let ink = if status.over {
        theme.warning
    } else {
        theme.popover_foreground
    };
    let fill = if status.over {
        theme.warning
    } else {
        theme.foreground.opacity(PROGRESS)
    };
    let track = || {
        div()
            .h(px(BAR))
            .w_full()
            .rounded_full()
            .bg(theme.foreground.opacity(FAINT))
    };
    let placeholder = || {
        div()
            .h(px(BAR))
            .w(px(WAITING_LAST))
            .rounded_full()
            .bg(theme.foreground.opacity(FAINT))
    };
    v_flex()
        .gap(px(space::TIGHT))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink)
                .child(status.text),
        )
        .when(status.bar == Bar::Reserved, |column| {
            column.child(placeholder())
        })
        .when_some(
            match status.bar {
                Bar::Progress(share) => Some(share),
                Bar::Absent | Bar::Reserved => None,
            },
            |column, share| {
                column
                    .child(track().child(div().h_full().w(relative(share)).rounded_full().bg(fill)))
            },
        )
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
        Value::Clamped(text) => div()
            .line_clamp(VALUE_LINES)
            .text_ellipsis()
            .child(SharedString::from(text))
            .into_any_element(),
        Value::Quiet(text) => div()
            .text_color(theme.muted_foreground)
            .child(text)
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
            card.command_line.clone(),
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
        .child(tabular(status_view(status(card), cx)))
        .child(tabular(
            div()
                .flex()
                .flex_col()
                .gap(px(space::STACK))
                .children(groups(card).into_iter().map(|group| {
                    v_flex()
                        .gap(px(space::TIGHT))
                        .children(group.into_iter().map(|one| fact_row(one, cx)))
                })),
        ))
}

/// The card inside its halo, `width` wide inside it: what the pointer on the
/// halo or the card tells `job_card`. A `bridge` of more than nothing
/// stretches the halo's bottom that far down, so the pointer crossing to the
/// card over the panel's header keeps it open.
fn floating(
    card: &Card,
    width: Pixels,
    bridge: Pixels,
    job_card: &Entity<JobCard>,
    cx: &App,
) -> impl IntoElement + use<> {
    let job_card = job_card.clone();
    let wrapper = div()
        .id("compute-job-card")
        .probe("compute-job-card")
        .occlude()
        .p(px(BESIDE_GAP))
        .pb(px(BESIDE_GAP) + bridge)
        .w(width + px(2. * BESIDE_GAP))
        .on_hover(move |on, _, cx| {
            job_card.update(cx, |job_card, cx| job_card.card_hover(*on, cx));
        })
        .child(body(card, width, cx));
    ensemblr_ui::parts::no_text_selection(wrapper)
}

/// Where a card goes, and whether it needs a bridge to its row.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    /// The card's top left.
    at: Point<Pixels>,
    /// Whether it sits over the queue panel's header, with the halo
    /// stretched down to the first row.
    bridged: bool,
}

/// Where a card of `card` size goes for the row at `row`: beside it when
/// there is room, else just above the queue panel (`panel_top` is its top
/// edge) so that it covers neither the header nor the rows, else under the
/// row, else over it, else as high up as the window lets it, always `clear`
/// of the window's edges. Never over the row's own actions, which sit at its
/// right end, unless the window leaves no other spot.
fn place(
    row: Bounds<Pixels>,
    panel_top: Option<Pixels>,
    card: Size<Pixels>,
    viewport: Size<Pixels>,
    clear: Edges<Pixels>,
) -> Spot {
    if let Some(beside) = place_beside(row, card, viewport, clear) {
        return Spot {
            at: beside,
            bridged: false,
        };
    }
    let gap = px(BESIDE_GAP);
    let right = viewport.width - clear.right;
    let bottom = viewport.height - clear.bottom;
    let x = row.left().min(right - card.width).max(clear.left);
    if let Some(top) = panel_top {
        let over_panel = top - gap - card.height;
        if over_panel >= clear.top {
            return Spot {
                at: point(x, over_panel),
                bridged: true,
            };
        }
    }
    let below = row.bottom() + gap;
    let above = row.top() - gap - card.height;
    let y = if below + card.height <= bottom {
        below
    } else if above >= clear.top {
        above
    } else {
        (bottom - card.height).max(clear.top)
    };
    Spot {
        at: point(x, y),
        bridged: false,
    }
}

/// The card's width in a window `viewport` wide that keeps `clear` free.
fn width_in(viewport: Size<Pixels>, clear: Edges<Pixels>) -> Pixels {
    let room = viewport.width - clear.left - clear.right - px(2. * BESIDE_GAP);
    px(WIDTH).min(room).max(px(1.))
}

/// An invisible element over the whole row (which is `relative`) that draws
/// `card` over everything, placed by the row's bounds in this frame and by
/// the panel's top edge, which `panel_top` holds, with `head` between that
/// edge and the first row. It lays the card out to learn its height, then
/// hands it to the window to draw last, and tells `job_card` that the card
/// was drawn and whether it is bridged, which writes no notification.
///
/// A row whose bounds miss the content mask, the visible part of the list
/// that holds it, draws no card and is not marked drawn: GPUI still lays out
/// the first row when only its gap shows, and a card beside nothing would
/// stay. The draw watchdog then closes it.
pub(super) fn anchor(
    card: Card,
    job_card: Entity<JobCard>,
    panel_top: Rc<Cell<Option<Pixels>>>,
    head: Pixels,
) -> impl IntoElement + use<> {
    let drawn = job_card.clone();
    canvas(
        move |row, window, cx| {
            if !row.intersects(&window.content_mask().bounds) {
                return false;
            }
            let viewport = window.viewport_size();
            let clear = keep_clear(window);
            let width = width_in(viewport, clear);
            let halo = px(BESIDE_GAP);
            let mut element =
                floating(&card, width, Pixels::ZERO, &job_card, cx).into_any_element();
            let outer = element.layout_as_root(
                size(
                    AvailableSpace::Definite(width + px(2. * BESIDE_GAP)),
                    AvailableSpace::MinContent,
                ),
                window,
                cx,
            );
            let inner = size(width, outer.height - halo * 2.);
            let top = panel_top.get();
            let spot = place(row, top, inner, viewport, clear);
            let at = spot.at - point(halo, halo);
            if job_card.read(cx).bridged() != spot.bridged {
                job_card.update(cx, |card, _| card.set_bridged(spot.bridged));
            }
            if spot.bridged {
                let mut bridged = floating(&card, width, head, &job_card, cx).into_any_element();
                bridged.layout_as_root(
                    size(
                        AvailableSpace::Definite(width + px(2. * BESIDE_GAP)),
                        AvailableSpace::MinContent,
                    ),
                    window,
                    cx,
                );
                window.defer_draw(bridged, at, PRIORITY, None);
            } else {
                window.defer_draw(element, at, PRIORITY, None);
            }
            true
        },
        move |_, visible, _, cx| {
            if visible {
                drawn.update(cx, |card, _| card.mark_drawn());
            }
        },
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests;
