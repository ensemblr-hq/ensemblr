//! A line's text, drawn from the timeline's own parses (`SessionTimeline::
//! text`), so a row's Markdown is parsed once and again only when it
//! changes, and an answer over 4 KiB parses in the background behind flat
//! bars. A prompt is its words as typed, its chips in a row under them.
//! Each keeps its right-click menu:
//! Copy, Select All, and on a prompt Branch from here and Restore files to
//! before this turn. Also what the app draws in a line's place: phase
//! 11's plan card and its decision.

use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::markdown::verbatim;
use ensemblr_ui::timeline::actions::{DrawSlot, DrawText};
use ensemblr_ui::timeline::{Id, TextPart, verbatim_style};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, WeakEntity, div, px, relative,
};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, v_flex};
use std::rc::Rc;

use super::{menu, row};
use crate::model::chat::timeline::lines::Source;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::agent::files::RestorePoint;
use crate::ui::chat::attachment;

/// The parts of a row's text in the timeline's cache.
const MAIN: u32 = 0;
/// A Subagent's report.
const REPORT: u32 = 1;
/// A prompt not yet recorded, keyed by its id.
const PENDING: u32 = 3;

/// The text callback of `timeline`'s column.
pub(super) fn drawing(timeline: WeakEntity<SessionTimeline>) -> DrawText {
    Rc::new(
        move |id: &Id, part: TextPart, text: &SharedString, cx: &mut App| match timeline.upgrade() {
            Some(timeline) => draw(&timeline, id, part, text, cx),
            None => div().child(text.clone()).into_any_element(),
        },
    )
}

fn draw(
    timeline: &Entity<SessionTimeline>,
    id: &Id,
    part: TextPart,
    text: &SharedString,
    cx: &mut App,
) -> AnyElement {
    let source = Source::of(id);
    let workspace = row::workspace(timeline.read(cx), cx);
    if let (Some(Source::Live(index)), TextPart::Streaming) = (source, part) {
        let view = timeline
            .read(cx)
            .live()
            .get(index)
            .and_then(|live| live.view.clone());
        return match view {
            Some(view) => TextView::new(&view)
                .plugin(timeline.read(cx).answers())
                .on_link_click(attachment::on_link(workspace))
                .into_any_element(),
            None => div().child(text.clone()).into_any_element(),
        };
    }
    let (seq, slot) = match (source, part) {
        (Some(Source::Pending(pending)), _) => (TimelineSeq(pending), PENDING),
        (Some(Source::Entry(seq)), TextPart::Report) => (seq, REPORT),
        (Some(Source::Entry(seq)), _) => (seq, MAIN),
        _ => return div().child(text.clone()).into_any_element(),
    };
    // A prompt's chips sit in a row under its words, never in them.
    let source = match part {
        TextPart::Prompt => verbatim(text),
        _ => text.to_string(),
    };
    let state = timeline.update(cx, |timeline, cx| timeline.text(seq, slot, &source, cx));
    if part == TextPart::Answer && timeline.read(cx).is_parsing(seq, slot) {
        return parsing(seq, cx);
    }
    let view = TextView::new(&state)
        .selectable(true)
        .on_link_click(attachment::on_link(workspace));
    let view = match part {
        TextPart::Prompt => view
            .style(verbatim_style(cx))
            // A prompt with a link is a paragraph, not a code block: it takes
            // the bubble's ink (`ensemblr_ui::markdown::verbatim`).
            .text_color(cx.theme().secondary_foreground),
        TextPart::Answer | TextPart::Report | TextPart::Streaming => {
            view.plugin(timeline.read(cx).answers())
        }
        TextPart::Printed | TextPart::Thinking => view,
    };
    let element = div()
        .id(SharedString::from(format!("text-{}-{slot}", seq.0)))
        .w_full()
        .child(view);
    let (branching, restoring) = match (part, slot) {
        (TextPart::Prompt, MAIN) => prompt_menu(timeline, seq, cx),
        _ => (None, None),
    };
    menu::with_menu(element, state, branching, restoring).into_any_element()
}

/// What a prompt's menu offers beyond Copy: Branch from here when the
/// Harness can branch, and its turn's Checkpoint.
fn prompt_menu(
    timeline: &Entity<SessionTimeline>,
    seq: TimelineSeq,
    cx: &App,
) -> (
    Option<(Entity<SessionTimeline>, TimelineSeq)>,
    Option<RestorePoint>,
) {
    let read = timeline.read(cx);
    let branch = read
        .detail()
        .is_some_and(|detail| detail.can_branch)
        .then(|| (timeline.clone(), seq));
    let checkpoint = row::entry_of(read, seq).and_then(|entry| match &entry.entry.kind {
        EntryKind::UserPrompt { checkpoint, .. } => *checkpoint,
        _ => None,
    });
    let restore = checkpoint
        .zip(row::workspace(read, cx))
        .map(|(turn, workspace)| RestorePoint { workspace, turn });
    (branch, restore)
}

/// An answer still parsing in the background: flat bars at its line
/// height until it lands, with no shimmer.
fn parsing(seq: TimelineSeq, cx: &App) -> AnyElement {
    v_flex()
        .id(("answer-parsing", seq.0))
        .w_full()
        .gap_2()
        .py_1()
        .children([1., 0.92, 0.6].map(|width| {
            div()
                .h(px(10.))
                .w(relative(width))
                .rounded_sm()
                .bg(cx.theme().muted)
        }))
        .into_any_element()
}

/// What `timeline`'s column draws in a slot: a plan's card or its
/// decision.
pub(super) fn slot(timeline: WeakEntity<SessionTimeline>) -> DrawSlot {
    Rc::new(move |id: &Id, cx: &mut App| {
        let drawn = timeline.upgrade().and_then(|timeline| {
            let Some(Source::Entry(seq)) = Source::of(id) else {
                return None;
            };
            let entry = row::entry_of(timeline.read(cx), seq)?;
            match &entry.entry.kind {
                EntryKind::Plan { .. } => crate::ui::agent::modes::plan_card(&entry, &timeline, cx),
                EntryKind::PlanDecided { decision } => {
                    crate::ui::agent::modes::plan_decided(*decision, cx)
                }
                _ => None,
            }
        });
        drawn.unwrap_or_else(|| gpui::Empty.into_any_element())
    })
}
