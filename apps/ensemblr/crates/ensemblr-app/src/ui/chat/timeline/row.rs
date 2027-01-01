//! One row of the list, drawn as its lines of the shared timeline (ADR
//! 0131): `ensemblr_ui::timeline::Column` with `Preset::ensemblr()` draws
//! each, from `model::chat::timeline::lines`. A row a settled turn folded
//! away draws nothing; the live row draws what the Harness is still
//! writing and the working row. Also what the rows read off their
//! timeline and the app: the turn that runs, the Harness, the worktree.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_client::SessionState;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{HarnessId, WorktreeId};
use ensemblr_ui::timeline::{Column, Entry, Line};
use gpui::{
    AnyElement, App, Div, Entity, Global, IntoElement as _, ParentElement as _, Styled as _,
    WeakEntity, px,
};
use gpui_component::v_flex;

use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::lines::{
    Built, LiveBlock, RunningCall, Source, UnderWay, live_lines,
};
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;

pub(crate) use crate::model::chat::timeline::lines::input_text;

/// Under the last row, matching Concierge’s history.
const END: f32 = ensemblr_ui::space::STACK;

/// The row at `index` of `timeline`, `copied` the answer copied a moment
/// ago.
pub(crate) fn draw(
    column: &Column,
    built: &Built,
    index: usize,
    timeline: &Entity<SessionTimeline>,
    copied: Option<TimelineSeq>,
    cx: &mut App,
) -> AnyElement {
    let (row, last) = {
        let read = timeline.read(cx);
        (
            read.rows().get(index).cloned(),
            index + 1 == read.rows().len(),
        )
    };
    let body = match row {
        Some(Row::Live) => {
            let lines: Vec<Line> = built
                .before(index)
                .cloned()
                .into_iter()
                .chain(live(built, timeline, cx))
                .collect();
            let skip = usize::from(built.before(index).is_some());
            stack(column, &lines, skip..lines.len(), cx)
        }
        Some(_) => {
            let range = built.of_row(index);
            match copied.filter(|seq| shows(built, &range, *seq)) {
                Some(seq) => {
                    let lines = with_copied(built, seq);
                    stack(column, &lines, range, cx)
                }
                None => stack(column, &built.lines, range, cx),
            }
        }
        None => None,
    };
    match body {
        Some(body) if last => body.pb(px(END)).into_any_element(),
        Some(body) => body.into_any_element(),
        None => gpui::Empty.into_any_element(),
    }
}

/// `lines[range]`, each with the room above it the column gives; `None`
/// when there are none.
fn stack(
    column: &Column,
    lines: &[Line],
    range: std::ops::Range<usize>,
    cx: &mut App,
) -> Option<Div> {
    if range.is_empty() {
        return None;
    }
    Some(
        v_flex()
            .w_full()
            .children(range.map(|at| column.row(lines, at, cx))),
    )
}

/// Whether the answer of `seq` is among the lines in `range`.
fn shows(built: &Built, range: &std::ops::Range<usize>, seq: TimelineSeq) -> bool {
    built.lines.get(range.clone()).is_some_and(|lines| {
        lines.iter().any(|line| {
            matches!(line.entry, Entry::Answer(_))
                && Source::of(&line.id) == Some(Source::Entry(seq))
        })
    })
}

/// The lines with the answer of `seq` marked copied.
fn with_copied(built: &Built, seq: TimelineSeq) -> Vec<Line> {
    built
        .lines
        .iter()
        .cloned()
        .map(|mut line| {
            if let (Entry::Answer(answer), Some(Source::Entry(of))) =
                (&mut line.entry, Source::of(&line.id))
                && of == seq
            {
                answer.copied = true;
            }
            line
        })
        .collect()
}

/// The live row's lines: the blocks `timeline` is still writing, read through
/// `cx`, then the working row while the turn runs, naming the running call from
/// `built`. Returns the lines.
pub(super) fn live(built: &Built, timeline: &Entity<SessionTimeline>, cx: &App) -> Vec<Line> {
    let read = timeline.read(cx);
    let blocks: Vec<LiveBlock<'_>> = read
        .live()
        .iter()
        .map(|block| LiveBlock {
            kind: &block.kind,
            tail: &block.text,
        })
        .collect();
    let state = state(read, cx);
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    let since = |at: i64| Duration::from_millis(u64::try_from(now - at).unwrap_or(0));
    let under_way = state.filter(SessionState::in_turn).map(|state| UnderWay {
        state,
        call: running_call(built, read, since),
        elapsed: started(read).map(since),
    });
    let root = root(read, cx);
    live_lines(&blocks, under_way, root.as_deref())
}

/// The newest call of `built` that runs, its time counted by `since` from when
/// `timeline` recorded it.
fn running_call<'a>(
    built: &'a Built,
    timeline: &SessionTimeline,
    since: impl Fn(i64) -> Duration,
) -> Option<RunningCall<'a>> {
    built.lines.iter().rev().find_map(|line| match &line.entry {
        Entry::Tool(call) if call.state == ensemblr_ui::timeline::CallState::Running => {
            let recorded = match Source::of(&line.id) {
                Some(Source::Entry(seq)) => call_of(timeline, seq),
                _ => None,
            };
            Some(RunningCall {
                kind: &call.kind,
                elapsed: recorded.map(|entry| since(entry.at)),
            })
        }
        _ => None,
    })
}

/// When the turn that runs started: its prompt's time.
fn started(timeline: &SessionTimeline) -> Option<i64> {
    let turn = running_turn(timeline, Some(SessionState::Running))?;
    timeline.rows().iter().find_map(|row| match row {
        Row::Entry(entry) if entry.entry.turn == turn => Some(entry.entry.at),
        _ => None,
    })
}

/// Where `timeline`'s Session is: from its summary, or the summaries the
/// app keeps.
/// `cx` reads the app.
pub(super) fn state(timeline: &SessionTimeline, cx: &App) -> Option<SessionState> {
    summary_of(timeline, cx, |summary| summary.state)
}

/// The Harness of `timeline`'s Session.
/// `cx` reads the app.
pub(super) fn agent(timeline: &SessionTimeline, cx: &App) -> Option<HarnessId> {
    summary_of(timeline, cx, |summary| summary.harness)
}

/// The Workspace of `timeline`'s Session, or of the draft tab that has none
/// yet. `cx` reads the app.
pub(super) fn workspace(
    timeline: &SessionTimeline,
    cx: &App,
) -> Option<ensemblr_core::WorkspaceId> {
    summary_of(timeline, cx, |summary| summary.workspace).or(timeline.draft_in())
}

/// The worktree of `timeline`'s Workspace, once its detail came.
pub(super) fn root(timeline: &SessionTimeline, cx: &App) -> Option<PathBuf> {
    let workspace = workspace(timeline, cx)?;
    let app = app(cx)?;
    let model = app.read(cx).model(workspace)?.clone();
    model.read(cx).detail().map(|detail| detail.path.clone())
}

/// The folder of `timeline`'s Child worktree, if its summary and path are in `cx`.
pub(super) fn child_root(timeline: &SessionTimeline, cx: &App) -> Option<PathBuf> {
    child(timeline, cx).map(|(_, folder)| folder)
}

/// Returns `timeline`'s Child worktree and its folder, if its summary and path
/// are in `cx`.
pub(super) fn child(timeline: &SessionTimeline, cx: &App) -> Option<(WorktreeId, PathBuf)> {
    let app = app(cx)?;
    let store = app.read(cx).store();
    let session = store
        .sessions
        .get(&timeline.session())
        .or_else(|| timeline.summary())?;
    let workspace = store.workspace(session.workspace)?;
    let child = crate::model::worktree_marks::of_session(workspace, session)?;
    Some((child.id, child.path.clone()?))
}

/// Reads `read` off the summary `timeline` keeps of its Session, else off the
/// app's in `cx`: `None` when neither has one.
pub(super) fn summary_of<T>(
    timeline: &SessionTimeline,
    cx: &App,
    read: impl FnOnce(&ensemblr_client::SessionSummary) -> T,
) -> Option<T> {
    if let Some(summary) = timeline.summary() {
        return Some(read(summary));
    }
    app(cx).and_then(|app| {
        app.read(cx)
            .store()
            .sessions
            .get(&timeline.session())
            .map(read)
    })
}

/// The turn that runs now, if one does: the last one of `timeline`, while the
/// Session in `state` works or waits for the user, or, with no `state`, while
/// `timeline` has live blocks. Returns its number.
pub(super) fn running_turn(timeline: &SessionTimeline, state: Option<SessionState>) -> Option<u32> {
    let running = state.map_or_else(|| !timeline.live().is_empty(), |state| state.in_turn());
    running
        .then(|| {
            timeline.rows().iter().rev().find_map(|row| match row {
                Row::Entry(entry) => Some(entry.entry.turn),
                _ => None,
            })
        })
        .flatten()
}

/// The row of the entry `seq`, if the window holds it.
pub(super) fn entry_of(timeline: &SessionTimeline, seq: TimelineSeq) -> Option<Arc<EntryRow>> {
    let rows = timeline.rows();
    let key = |row: &Row| match row {
        Row::LoadingOlder => 0,
        Row::Entry(entry) => entry.entry.seq.0,
        Row::Pending { .. } | Row::Live => u64::MAX,
    };
    let at = rows.partition_point(|row| key(row) < seq.0);
    match rows.get(at) {
        Some(Row::Entry(entry)) if entry.entry.seq == seq => Some(entry.clone()),
        _ => None,
    }
}

/// The entry `seq` of `timeline`, a row's own or a step of a Subagent, if the
/// window holds it.
pub(super) fn call_of(timeline: &SessionTimeline, seq: TimelineSeq) -> Option<&TimelineEntry> {
    timeline.rows().iter().rev().find_map(|row| match row {
        Row::Entry(entry) if entry.entry.seq == seq => Some(&entry.entry),
        Row::Entry(entry) => entry
            .steps
            .iter()
            .find(|step| step.seq == seq)
            .map(|step| &**step),
        _ => None,
    })
}

/// The prompt that started `turn`, if the window holds it.
pub(super) fn prompt_of(timeline: &SessionTimeline, turn: u32) -> Option<Arc<EntryRow>> {
    timeline.rows().iter().find_map(|row| match row {
        Row::Entry(entry)
            if entry.entry.turn == turn
                && matches!(entry.entry.kind, EntryKind::UserPrompt { .. }) =>
        {
            Some(entry.clone())
        }
        _ => None,
    })
}

/// `div` set in tabular figures.
pub(crate) fn tabular(div: Div) -> Div {
    div.font_features(gpui::FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
}

/// Where the rows reach the app's state from: a Branch from here and the
/// Permission mode menu act through `AppState`, which a row isn't handed.
struct Reach(WeakEntity<AppState>);

impl Global for Reach {}

/// Lets the rows act through `app`: the attention card and the chat tabs'
/// view call it when they are made.
pub(crate) fn reach(app: &Entity<AppState>, cx: &mut App) {
    cx.set_global(Reach(app.downgrade()));
}

/// The app's state, once something let the rows reach it.
pub(crate) fn app(cx: &App) -> Option<Entity<AppState>> {
    cx.try_global::<Reach>().and_then(|reach| reach.0.upgrade())
}

pub(super) mod background;
pub(super) mod goal;
pub(super) mod more_lines;

#[cfg(test)]
mod tests;
