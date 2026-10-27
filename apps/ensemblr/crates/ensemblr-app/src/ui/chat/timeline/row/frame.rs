//! What every row shares (the design note's "The column"): where a row sits
//! against the one above it (none inside a run of one-line rows, 24 above a
//! prompt, 12 otherwise), the 28 px line, the marks and icons, and what the
//! rows read off their timeline: the Session's Harness, the turn that runs,
//! the time before an entry.

use std::time::Duration;

use ensemblr_client::{LiveKind, SessionState};
use ensemblr_core::HarnessId;
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::timeline::{EntryKind, TimelineSeq, TurnFailure};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, Entity, Global, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use super::tool;
use crate::model::chat::timeline::Row;
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::status_mark::status_mark;

/// A one-line row's height.
pub(super) const LINE: f32 = 28.;
/// A one-line row's side padding.
pub(super) const LINE_PAD: f32 = 6.;
/// The icon slot at a line's start.
pub(super) const ICON: f32 = 14.;
/// How far what a line opens is indented: to its words, past the icon.
pub(super) const INDENT: f32 = LINE_PAD + ICON + 8.;
/// Above the first row, and under the last.
const EDGE: f32 = 16.;
/// Between entries of different kinds.
const GAP: f32 = 12.;
/// Above a prompt: a turn starts.
const TURN_GAP: f32 = 24.;
/// The text steps of the design language's type scale.
pub(super) const READ: f32 = 14.;
pub(super) const SMALL: f32 = 12.;

/// How a row sits among its neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A prompt: a turn starts.
    Prompt,
    /// One line, which stacks with the lines next to it.
    Line,
    /// A Subagent's card, which stacks with the cards next to it.
    Card,
    /// Everything else.
    Block,
    /// Draws nothing.
    Nothing,
}

/// What the rows see of a row: its kind.
fn kind(row: &Row) -> Kind {
    match row {
        Row::LoadingOlder => Kind::Line,
        Row::Pending { .. } => Kind::Prompt,
        Row::Live => Kind::Block,
        Row::Entry(entry) => match &entry.entry.kind {
            EntryKind::UserPrompt { .. } => Kind::Prompt,
            EntryKind::ToolCall { tool, .. } if tool::is_shown_elsewhere(tool) => Kind::Nothing,
            EntryKind::ToolCall { .. }
            | EntryKind::Thinking { .. }
            | EntryKind::ApprovalRequested { .. }
            | EntryKind::QuestionAsked { .. }
            | EntryKind::TaskList { .. } => Kind::Line,
            EntryKind::ToolResult { .. }
            | EntryKind::SubagentEnded { .. }
            | EntryKind::ApprovalWithdrawn { .. }
            | EntryKind::ApprovalAnswered { .. }
            | EntryKind::QuestionAnswered { .. } => Kind::Nothing,
            EntryKind::SubagentStarted { .. } | EntryKind::Plan { .. } => Kind::Card,
            EntryKind::Text { .. }
            | EntryKind::ToolRefused { .. }
            | EntryKind::Notice { .. }
            | EntryKind::PlanDecided { .. }
            | EntryKind::Failure { .. } => Kind::Block,
        },
    }
}

/// Where a row sits in the list: the space above and under it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    top: f32,
    bottom: f32,
}

impl Place {
    /// `row`'s place among `timeline`'s rows.
    pub(super) fn of(row: &Row, timeline: &SessionTimeline) -> Self {
        let rows = timeline.rows();
        let Some(at) = index(rows, row) else {
            return Self {
                top: 0.,
                bottom: 0.,
            };
        };
        let this = match row {
            // The live row stacks under a line when it starts with one.
            Row::Live => match timeline.live().first().map(|block| &block.kind) {
                None => Kind::Nothing,
                Some(LiveKind::Text) => Kind::Block,
                Some(_) => Kind::Line,
            },
            row => kind(row),
        };
        let above = rows
            .get(..at)
            .and_then(|before| before.iter().rev().map(kind).find(|k| *k != Kind::Nothing));
        let top = match (above, this) {
            (_, Kind::Nothing)
            | (Some(Kind::Line), Kind::Line)
            | (Some(Kind::Card), Kind::Card) => 0.,
            (None, _) => EDGE,
            (Some(_), Kind::Prompt) => TURN_GAP,
            (Some(_), _) => GAP,
        };
        let bottom = if at + 1 == rows.len() && this != Kind::Nothing {
            EDGE
        } else {
            0.
        };
        Self { top, bottom }
    }

    /// `body`, in its place.
    pub(super) fn wrap(self, body: AnyElement) -> AnyElement {
        div()
            .w_full()
            .pt(px(self.top))
            .pb(px(self.bottom))
            .child(body)
            .into_any_element()
    }
}

/// Where `row` is among `rows`: rows are in the timeline's order, the
/// sentinels at either end, so an entry is found by its place.
fn index(rows: &[Row], row: &Row) -> Option<usize> {
    let key = |row: &Row| match row {
        Row::LoadingOlder => 0,
        Row::Entry(entry) => entry.entry.seq.0,
        Row::Pending { .. } | Row::Live => u64::MAX,
    };
    match row {
        Row::Entry(_) | Row::LoadingOlder => {
            let wanted = key(row);
            let at = rows.partition_point(|other| key(other) < wanted);
            (rows.get(at).map(key) == Some(wanted)).then_some(at)
        }
        Row::Pending { .. } | Row::Live => rows.iter().rposition(|other| other == row),
    }
}

/// The Harness of `timeline`'s Session: from its summary, or the
/// summaries the app keeps.
pub(super) fn agent(timeline: &Entity<SessionTimeline>, cx: &App) -> Option<HarnessId> {
    let timeline = timeline.read(cx);
    timeline
        .summary()
        .map(|summary| summary.harness)
        .or_else(|| {
            app(cx).and_then(|app| {
                app.read(cx)
                    .store()
                    .sessions
                    .get(&timeline.session())
                    .map(|summary| summary.harness)
            })
        })
}

/// The turn that runs now, if one does: the last one, while the Session
/// works or waits for the user, or while it still writes.
pub(super) fn running_turn(timeline: &SessionTimeline) -> Option<u32> {
    let running = timeline.summary().map_or_else(
        || !timeline.live().is_empty(),
        |summary| {
            matches!(
                summary.state,
                SessionState::Starting
                    | SessionState::Running
                    | SessionState::AwaitingApproval
                    | SessionState::AwaitingAnswer
            )
        },
    );
    running
        .then(|| {
            timeline.rows().iter().rev().find_map(|row| match row {
                Row::Entry(entry) => Some(entry.entry.turn),
                _ => None,
            })
        })
        .flatten()
}

/// When the entry just before `seq` was recorded: what a thinking block's
/// time runs from.
pub(super) fn before(timeline: &SessionTimeline, seq: TimelineSeq) -> Option<i64> {
    timeline
        .rows()
        .iter()
        .filter_map(|row| match row {
            Row::Entry(entry) => Some(entry),
            _ => None,
        })
        .flat_map(|entry| std::iter::once(&entry.entry).chain(&entry.followers))
        .filter(|entry| entry.seq < seq)
        .max_by_key(|entry| entry.seq)
        .map(|entry| entry.at)
}

/// Whether the row of `seq` was toggled from how its kind shows by
/// default: thinking, a Subagent and a finished turn's task list start
/// collapsed whatever the tool calls' default.
pub(super) fn toggled(timeline: &SessionTimeline, seq: TimelineSeq) -> bool {
    // Entries count from 1, so seq 0 is never toggled: it says the default.
    timeline.is_expanded(seq) != timeline.is_expanded(TimelineSeq(0))
}

/// A one-line row's frame.
pub(super) fn line(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    h_flex()
        .id(id)
        .group(LINE_GROUP)
        .h(px(LINE))
        .w_full()
        .flex_none()
        .gap_2()
        .px(px(LINE_PAD))
        .rounded_md()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
}

/// `line`, which opens or closes the row of `seq` on a click.
pub(super) fn toggles(
    line: Stateful<Div>,
    timeline: &Entity<SessionTimeline>,
    seq: TimelineSeq,
    cx: &App,
) -> Stateful<Div> {
    let hover = cx.theme().list_hover;
    let timeline = timeline.downgrade();
    line.cursor_pointer()
        .hover(move |style| style.bg(hover))
        .on_click(move |_, _, cx| {
            let _gone = timeline.update(cx, |timeline, cx| timeline.toggle(seq, cx));
        })
}

/// A line's icon.
pub(super) fn icon(icon: impl Into<Icon>, cx: &App) -> Icon {
    icon.into()
        .size(px(ICON))
        .flex_none()
        .text_color(cx.theme().muted_foreground)
}

/// The hover group of a line, so its chevron shows while the pointer is
/// over it.
pub(super) const LINE_GROUP: &str = "timeline-line";

/// The chevron a line that opens ends with: shown while it is open or the
/// pointer is over it, so a run of lines doesn't end in a column of them.
pub(super) fn chevron(open: bool, cx: &App) -> Div {
    let chevron = icon(
        if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        },
        cx,
    );
    div()
        .flex_none()
        .when(!open, |slot| {
            slot.opacity(0.)
                .group_hover(LINE_GROUP, |style| style.opacity(1.))
        })
        .child(chevron)
}

/// Words in ink, 500: a line's verb or outcome.
pub(super) fn strong(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex_none()
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(cx.theme().foreground)
        .child(text.into())
}

/// A path, a command or an argument: 12 px mono, cut at the line's end.
pub(super) fn mono(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .min_w_0()
        .truncate()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(SMALL))
        .child(text.into())
}

/// Small secondary text in tabular figures: a duration, a count.
pub(super) fn figure(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .flex_none()
        .text_size(px(SMALL))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
        .map(tabular)
}

/// `div` set in tabular figures.
pub(crate) fn tabular(div: Div) -> Div {
    div.font_features(gpui::FontFeatures(std::sync::Arc::new(vec![(
        "tnum".into(),
        1,
    )])))
}

/// The working mark.
pub(super) fn working(cx: &App) -> AnyElement {
    status_mark(Mark::Working, cx).into_any_element()
}

/// The ring of something not started.
pub(super) fn pending_mark(cx: &App) -> AnyElement {
    status_mark(Mark::Idle, cx).into_any_element()
}

/// The diamond of what waits for the user.
pub(super) fn needs_mark(why: NeedsYou, cx: &App) -> AnyElement {
    status_mark(Mark::NeedsYou { why }, cx).into_any_element()
}

/// The triangle of what failed.
pub(super) fn failed_mark(cx: &App) -> AnyElement {
    status_mark(
        Mark::Failed {
            failure: TurnFailure::Other,
        },
        cx,
    )
    .into_any_element()
}

/// The check of what is done, in ink: green is for a Session's finished
/// turn, not for each thing it did.
pub(super) fn done_mark(cx: &App) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            Icon::new(IconName::Check)
                .size(px(12.))
                .text_color(cx.theme().foreground),
        )
        .into_any_element()
}

/// Icons Lucide draws that gpui-kit's bundle leaves out (ISC licence,
/// `crates/ensemblr-ui/assets/icons/LICENSE-LUCIDE`): thinking, a task
/// list, a branch.
const BRAIN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5a3 3 0 1 0-5.997.125 4 4 0 0 0-2.526 5.77 4 4 0 0 0 .556 6.588A4 4 0 1 0 12 18Z"/><path d="M12 5a3 3 0 1 1 5.997.125 4 4 0 0 1 2.526 5.77 4 4 0 0 1-.556 6.588A4 4 0 1 1 12 18Z"/><path d="M15 13a4.5 4.5 0 0 1-3-4 4.5 4.5 0 0 1-3 4"/></svg>"##;
const LIST_CHECKS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/></svg>"##;
const GIT_BRANCH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/></svg>"##;

/// An icon drawn from one of the SVGs above.
#[derive(Debug, Clone, Copy)]
pub(super) enum Drawn {
    Brain,
    ListChecks,
    GitBranch,
}

impl From<Drawn> for Icon {
    fn from(drawn: Drawn) -> Self {
        Self::default().data(match drawn {
            Drawn::Brain => BRAIN,
            Drawn::ListChecks => LIST_CHECKS,
            Drawn::GitBranch => GIT_BRANCH,
        })
    }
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
pub(super) fn app(cx: &App) -> Option<Entity<AppState>> {
    cx.try_global::<Reach>().and_then(|reach| reach.0.upgrade())
}

/// How often a rate limit's countdown ticks while it is on screen.
pub(super) const TICK: Duration = Duration::from_secs(1);

#[cfg(test)]
mod tests {
    use super::{EDGE, GAP, Place, TURN_GAP};
    use crate::model::chat::timeline::Row;
    use crate::state::chat::timeline::SessionTimeline;
    use crate::ui::snapshots::chat::fixtures::{prompt, result, session, text, tool_call};

    #[test]
    fn lines_stack_and_a_prompt_starts_a_turn_further_down() {
        let rows = vec![
            Row::LoadingOlder,
            prompt(2, 1, "Fix the band"),
            tool_call(3, 1, "Read", serde_json::json!({"file_path": "a.rs"}), &[]),
            tool_call(
                5,
                1,
                "Bash",
                serde_json::json!({"command": "ls"}),
                &[result(6, "ok")],
            ),
            text(7, 1, "Done."),
            prompt(8, 2, "Again"),
            text(9, 2, "Done again."),
        ];
        let timeline = SessionTimeline::with_rows(session(), rows, Vec::new(), None);
        let places: Vec<Place> = timeline
            .rows()
            .iter()
            .map(|row| Place::of(row, &timeline))
            .collect();
        let tops: Vec<f32> = places.iter().map(|place| place.top).collect();
        assert_eq!(tops, [EDGE, TURN_GAP, GAP, 0., GAP, TURN_GAP, GAP]);
        assert_eq!(places.last().map(|place| place.bottom), Some(EDGE));
        assert_eq!(places.first().map(|place| place.bottom), Some(0.));
    }
}
