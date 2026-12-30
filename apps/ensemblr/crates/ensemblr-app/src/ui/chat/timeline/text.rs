//! A line's text, drawn from the timeline's own parses (`SessionTimeline::
//! text`), so a row's Markdown is parsed once and again only when it
//! changes, and an answer over 4 KiB parses in the background behind flat
//! bars. A prompt's tokens are chips in its words, which open their files
//! (`ensemblr_ui::timeline::chips`). Each keeps its right-click menu:
//! Copy, Select All, and on a prompt Branch from here and Restore files to
//! before this turn; a file's chip in it opens the file's (`chip_menu`). Also
//! what the app draws in a line's place: phase
//! 11's plan card and its decision.

use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::markdown::path_chips::OpenPath;
use ensemblr_ui::markdown::verbatim;
use ensemblr_ui::timeline::actions::{DrawSlot, DrawText, TabShown};
use ensemblr_ui::timeline::chips::{self, Chip, Chips, OpenChip};
use ensemblr_ui::timeline::{Id, TextPart, verbatim_style};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, WeakEntity, Window, div, px, relative,
};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, v_flex};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use super::{TimelineView, chip_menu, column, menu, open_tab, row};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::lines::{Source, prompt_file, token_ranges};
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::agent::files::RestorePoint;
use crate::ui::chat::attachment;

/// The parts of a row's text in the timeline's cache.
const MAIN: u32 = 0;
/// A Subagent's report.
const REPORT: u32 = 1;
/// A prompt not yet recorded, keyed by its id.
const PENDING: u32 = 3;

/// The text callback of the column of `timeline`, shown in `view`.
pub(super) fn drawing(
    timeline: WeakEntity<SessionTimeline>,
    view: WeakEntity<TimelineView>,
) -> DrawText {
    Rc::new(
        move |id: &Id, part: TextPart, text: &SharedString, cx: &mut App| match timeline.upgrade() {
            Some(timeline) => draw((&timeline, &view), id, part, text, cx),
            None => div().child(text.clone()).into_any_element(),
        },
    )
}

/// One text of the timeline as an element.
///
/// `timeline` is the Session's and `view` shows it, `id` is the row, `part`
/// which text of it and `text` its source; `cx` reads them. Returns the text's
/// view. A prompt with a link is a paragraph, not a code block, so it takes
/// the bubble's ink (`ensemblr_ui::markdown::verbatim`).
fn draw(
    (timeline, view): (&Entity<SessionTimeline>, &WeakEntity<TimelineView>),
    id: &Id,
    part: TextPart,
    text: &SharedString,
    cx: &mut App,
) -> AnyElement {
    let source = Source::of(id);
    let workspace = row::workspace(timeline.read(cx), cx);
    let session = Some(timeline.read(cx).session());
    if let (Some(Source::Live(index)), TextPart::Streaming) = (source, part) {
        let view = timeline
            .read(cx)
            .live()
            .get(index)
            .and_then(|live| live.view.clone());
        return match view {
            Some(view) => TextView::new(&view)
                .plugin(timeline.read(cx).answers())
                .on_link_click(attachment::on_link(workspace, session))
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
    let chipped = (part == TextPart::Prompt)
        .then(|| chipped((timeline, view), source, id, text, cx))
        .flatten();
    let source = match (&chipped, part) {
        (Some((markdown, _)), _) => markdown.clone(),
        (None, TextPart::Prompt) => verbatim(text),
        (None, _) => text.to_string(),
    };
    let state = SessionTimeline::text(timeline, seq, slot, &source, cx);
    if part == TextPart::Answer && timeline.read(cx).is_parsing(seq, slot) {
        return parsing(seq, cx);
    }
    let shown = TextView::new(&state)
        .selectable(true)
        .on_link_click(attachment::on_link(workspace, session));
    let shown = match part {
        TextPart::Prompt => shown
            .style(verbatim_style(cx))
            .text_color(cx.theme().secondary_foreground)
            .when_some(chipped.map(|(_, plugin)| plugin), TextView::plugin),
        TextPart::Answer | TextPart::Report => shown.plugin(timeline.read(cx).answers_at(
            seq,
            SharedString::from(format!("{}-{slot}", id.key)),
            path_opener(timeline),
            chip_menu::wrapper(timeline, view),
        )),
        TextPart::Streaming => shown.plugin(timeline.read(cx).answers()),
        TextPart::Printed | TextPart::Thinking => shown,
    };
    let element = div()
        .id(SharedString::from(format!("text-{}-{slot}", seq.0)))
        .w_full()
        .child(shown);
    let (branching, restoring) = match (part, slot) {
        (TextPart::Prompt, MAIN) => prompt_menu(timeline, seq, cx),
        _ => (None, None),
    };
    menu::with_menu(element, state, branching, restoring).into_any_element()
}

/// What pressing a path chip in an answer of `timeline` does: the file's
/// diff when it changed in the Session's Workspace, else the file, at the
/// first line the answer wrote after the path.
fn path_opener(timeline: &Entity<SessionTimeline>) -> OpenPath {
    let weak = timeline.downgrade();
    Arc::new(
        move |path: &Path, line: Option<u32>, window: &mut Window, cx: &mut App| {
            if let Some(timeline) = weak.upgrade() {
                open_tab::open_tool_file(&timeline, path, TabShown::Change { line }, window, cx);
            }
        },
    )
}

/// The prompt of `timeline`, shown in `view`, that `source` stands for on the
/// row `id`: its words `shown` as Markdown with its tokens as chips, which
/// open their files and their files' menus, and the plugin that draws them.
/// `cx` reads the timeline. Returns `None` when none shows in `shown`
/// (`ensemblr_ui::timeline::chips`).
fn chipped(
    (timeline, view): (&Entity<SessionTimeline>, &WeakEntity<TimelineView>),
    source: Option<Source>,
    id: &Id,
    shown: &str,
    cx: &App,
) -> Option<(String, Chips)> {
    let read = timeline.read(cx);
    let (full, tokens) = match source? {
        Source::Entry(seq) => match &row::entry_of(read, seq)?.entry.kind {
            EntryKind::UserPrompt { text, tokens, .. } => (text.clone(), tokens.clone()),
            _ => return None,
        },
        Source::Pending(pending) => read.rows().iter().find_map(|row| match row {
            Row::Pending { id, message, .. } if *id == pending => {
                Some((message.text.clone(), message.tokens.clone()))
            }
            _ => None,
        })?,
        _ => return None,
    };
    let marked = chips::markdown(&full, shown, &token_ranges(&tokens));
    if marked.inline.is_empty() {
        return None;
    }
    let files = tokens
        .iter()
        .map(|token| Chip::from(&prompt_file(&token.attachment)))
        .collect();
    let weak = timeline.downgrade();
    let open: OpenChip = Arc::new(move |path: &Path, window: &mut Window, cx: &mut App| {
        if let Some(timeline) = weak.upgrade() {
            column::open_attachment(&timeline, path, window, cx);
        }
    });
    Some((
        marked.markdown,
        Chips::new(id.key.clone(), files, Some(open))
            .wrapped(chip_menu::wrapper(timeline, view))
            .reading(row::app(cx).and_then(|app| app.read(cx).pending_link().map(PathBuf::from))),
    ))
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
                EntryKind::Plan { .. } => {
                    let workspace = row::workspace(timeline.read(cx), cx);
                    crate::ui::agent::modes::plan_card(&entry, &timeline, workspace, cx)
                }
                EntryKind::Background {
                    id,
                    kind,
                    phase,
                    description,
                    run,
                } => Some(row::background::draw(
                    id,
                    kind,
                    phase,
                    description,
                    run.as_deref(),
                    &timeline,
                    cx,
                )),
                EntryKind::Notice { notice, .. } => row::goal::draw(seq.0, notice, cx),
                EntryKind::CommandOutput { markdown, .. } => {
                    Some(row::more_lines::draw(seq, markdown, &timeline, cx))
                }
                EntryKind::Failure { .. } => {
                    super::resets::sign_in_controls(timeline.read(cx), &id.key, cx)
                }
                EntryKind::PlanDecided { decision } => {
                    Some(crate::ui::agent::modes::plan_decided(*decision, cx))
                }
                _ => None,
            }
        });
        drawn.unwrap_or_else(|| gpui::Empty.into_any_element())
    })
}
