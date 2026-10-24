//! One tab's timeline as GPUI state (phase 8, Builder A; the plan's §3.3):
//! a [`SessionTimeline`] exists only for a tab on screen. It follows its
//! Session through the client (`subscribe_session`, then pages with
//! `read_timeline` and `read_timeline_after`), folds what arrives into its
//! window (`model::chat::timeline`), keeps a GPUI `ListState` bottom
//! aligned, so it stays pinned to the end while the user is there and
//! keeps the rows in view still when rows above change or older pages
//! arrive, and parses the live tail as it grows. Each update applies in
//! one task and notifies this entity alone; GPUI draws at most once a
//! frame.
//!
//! Collapse state is the tab's view state: a default from config.json's
//! `toolCallCollapse` that Collapse all flips, and the rows toggled from
//! it.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use ensemblr_client::{
    Client, ClientError, LiveKind, SessionChange, SessionDetail, SessionSummary, SessionView,
    TimelinePage,
};
use ensemblr_core::SessionId;
use ensemblr_core::message::Message;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use gpui::{AppContext as _, Context, Entity, ListState, SharedString};
use gpui_component::text::TextViewState;

use crate::model::chat::ToolCalls;
use crate::model::chat::timeline::Row;
use crate::runtime::Io;

/// How far past the viewport the list lays rows out, each side.
pub(crate) const OVERDRAW: f32 = 600.;

/// What the pump hands a timeline, and the fixtures feed it.
#[derive(Debug)]
pub(crate) enum TimelineFeed {
    /// The subscription opened, or caught up after falling behind: the
    /// Session as it is now.
    View(Box<SessionView>),
    /// What changed since, in order.
    Changes(Vec<SessionChange>),
    /// A page asked for.
    Page(TimelinePage),
    /// The subscription ended, or a page couldn't be read.
    Failed(ClientError),
}

/// One block the Harness is still writing, as the live row shows it.
#[derive(Debug, Clone)]
pub(crate) struct LiveView {
    /// What it holds.
    pub(crate) kind: LiveKind,
    /// Its text so far; a tool call's input, its last 200 characters.
    pub(crate) text: SharedString,
    /// Text and thinking, parsed as they grow, the tail only: `None` for a
    /// tool call's input.
    pub(crate) view: Option<Entity<TextViewState>>,
}

/// One on-screen tab's timeline.
pub(crate) struct SessionTimeline {
    session: SessionId,
    summary: Option<SessionSummary>,
    detail: Option<SessionDetail>,
    rows: Vec<Row>,
    list: ListState,
    live: Vec<LiveView>,
    /// How tool calls show until toggled.
    tool_calls: ToolCalls,
    /// The rows toggled from that.
    toggled: HashSet<TimelineSeq>,
    /// The view sits at the newest entry, and follows the stream.
    following: bool,
    /// Entries that arrived while it didn't, for Jump to latest.
    unseen: u32,
    /// Each row's parsed text, by entry and part, with its source's hash.
    texts: HashMap<(TimelineSeq, u32), (u64, Entity<TextViewState>)>,
}

impl std::fmt::Debug for SessionTimeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionTimeline")
            .field("session", &self.session)
            .field("rows", &self.rows.len())
            .field("following", &self.following)
            .finish_non_exhaustive()
    }
}

impl SessionTimeline {
    /// Follows `session` through `client` on `io`: subscribes, and shows
    /// its newest entries.
    #[expect(
        clippy::unimplemented,
        reason = "phase 8 step 0: Builder A follows the Session"
    )]
    pub(crate) fn new(
        session: SessionId,
        client: Client,
        io: &Io,
        tool_calls: ToolCalls,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let _ = (session, client, io, tool_calls, cx);
        unimplemented!("phase 8, Builder A")
    }

    /// A timeline of `rows` as they are, following nothing: the snapshots'
    /// and view tests' way to show rows without the fold (Builder B's
    /// scenes run before Builder A's fold lands).
    #[cfg(test)]
    pub(crate) fn with_rows(
        session: SessionId,
        rows: Vec<Row>,
        live: Vec<LiveView>,
        detail: Option<SessionDetail>,
    ) -> Self {
        let list = ListState::new(rows.len(), gpui::ListAlignment::Bottom, gpui::px(OVERDRAW));
        Self {
            session,
            summary: None,
            detail,
            rows,
            list,
            live,
            tool_calls: ToolCalls::default(),
            toggled: HashSet::new(),
            following: true,
            unseen: 0,
            texts: HashMap::new(),
        }
    }

    /// Takes what the subscription or a page brought.
    #[expect(
        clippy::unimplemented,
        reason = "phase 8 step 0: Builder A folds the feed"
    )]
    pub(crate) fn receive(&mut self, feed: TimelineFeed, cx: &mut Context<'_, Self>) {
        let _ = (feed, cx);
        unimplemented!("phase 8, Builder A")
    }

    /// Its Session.
    pub(crate) const fn session(&self) -> SessionId {
        self.session
    }

    /// Its Session's summary, once the subscription opened.
    pub(crate) const fn summary(&self) -> Option<&SessionSummary> {
        self.summary.as_ref()
    }

    /// What its Session waits on and offers, once the subscription opened.
    pub(crate) const fn detail(&self) -> Option<&SessionDetail> {
        self.detail.as_ref()
    }

    /// Its rows, in the list's order.
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The list's state: its scroll, its rows' heights.
    pub(crate) const fn list(&self) -> &ListState {
        &self.list
    }

    /// The blocks still being written, oldest first.
    pub(crate) fn live(&self) -> &[LiveView] {
        &self.live
    }

    /// Whether the view follows the stream: it sits at the newest entry.
    pub(crate) const fn following(&self) -> bool {
        self.following
    }

    /// How many entries arrived since it stopped following.
    pub(crate) const fn unseen(&self) -> u32 {
        self.unseen
    }

    /// Whether the row of `seq` shows expanded: the default, unless the
    /// user toggled it.
    pub(crate) fn is_expanded(&self, seq: TimelineSeq) -> bool {
        (self.tool_calls == ToolCalls::Expanded) != self.toggled.contains(&seq)
    }

    /// Expands or collapses the row of `seq`.
    pub(crate) fn toggle(&mut self, seq: TimelineSeq, cx: &mut Context<'_, Self>) {
        if !self.toggled.remove(&seq) {
            self.toggled.insert(seq);
        }
        let index = self
            .rows
            .iter()
            .position(|row| matches!(row, Row::Entry(entry) if entry.entry.seq == seq));
        if let Some(index) = index {
            self.list.remeasure_items(index..index + 1);
        }
        cx.notify();
    }

    /// Collapse all (⌃O): flips how every tool call shows and forgets the
    /// rows toggled; rows are measured again as they come into view.
    pub(crate) fn collapse_all(&mut self, cx: &mut Context<'_, Self>) {
        self.tool_calls = match self.tool_calls {
            ToolCalls::Collapsed => ToolCalls::Expanded,
            ToolCalls::Expanded => ToolCalls::Collapsed,
        };
        self.toggled.clear();
        self.list.remeasure();
        cx.notify();
    }

    /// Jump to latest: shows the newest entries and follows again.
    #[expect(
        clippy::unimplemented,
        reason = "phase 8 step 0: Builder A pages the window"
    )]
    pub(crate) fn jump_to_latest(&mut self, cx: &mut Context<'_, Self>) {
        let _ = cx;
        unimplemented!("phase 8, Builder A")
    }

    /// The parsed text of part `part` of the row of `seq`, from Markdown
    /// `source`: made once, and again only when `source` changes.
    pub(crate) fn text(
        &mut self,
        seq: TimelineSeq,
        part: u32,
        source: &str,
        cx: &mut Context<'_, Self>,
    ) -> Entity<TextViewState> {
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        let hash = hasher.finish();
        if let Some((made_from, text)) = self.texts.get(&(seq, part))
            && *made_from == hash
        {
            return text.clone();
        }
        let text = cx.new(|cx| TextViewState::markdown(source, cx).selectable(true));
        self.texts.insert((seq, part), (hash, text.clone()));
        text
    }

    /// The prompt that started `turn`, as the user sent it, if the window
    /// holds it: what Retry sends again and Edit prompt puts back.
    pub(crate) fn prompt(&self, turn: u32) -> Option<Message> {
        self.rows.iter().find_map(|row| {
            let Row::Entry(entry) = row else {
                return None;
            };
            match &entry.entry.kind {
                EntryKind::UserPrompt {
                    text, tokens, tray, ..
                } if entry.entry.turn == turn => Some(Message {
                    text: text.clone(),
                    tokens: tokens.clone(),
                    tray: tray.clone(),
                }),
                _ => None,
            }
        })
    }

    /// Shows `message` at the end at once, until the daemon records it;
    /// its id, for [`Self::unpend`].
    #[expect(
        clippy::unimplemented,
        reason = "phase 8 step 0: Builder A shows pending prompts"
    )]
    pub(crate) fn pend(&mut self, message: Message, cx: &mut Context<'_, Self>) -> u64 {
        let _ = (message, cx);
        unimplemented!("phase 8, Builder A")
    }

    /// Takes back the pending message `id`: the daemon refused it.
    #[expect(
        clippy::unimplemented,
        reason = "phase 8 step 0: Builder A shows pending prompts"
    )]
    pub(crate) fn unpend(&mut self, id: u64, cx: &mut Context<'_, Self>) {
        let _ = (id, cx);
        unimplemented!("phase 8, Builder A")
    }

    /// Its tab went off screen while its Workspace stays in the recent
    /// ones: unsubscribes and drops its parsed text, keeping its window and
    /// heights.
    #[expect(
        clippy::unimplemented,
        reason = "phase 8 step 0: Builder A suspends timelines"
    )]
    pub(crate) fn suspend(&mut self, cx: &mut Context<'_, Self>) {
        let _ = cx;
        unimplemented!("phase 8, Builder A")
    }

    /// Its tab is on screen again: subscribes again, and appends what came
    /// meanwhile, or starts over from the newest page when that doesn't
    /// continue the window.
    #[expect(
        clippy::unimplemented,
        reason = "phase 8 step 0: Builder A suspends timelines"
    )]
    pub(crate) fn resume(&mut self, client: Client, io: &Io, cx: &mut Context<'_, Self>) {
        let _ = (client, io, cx);
        unimplemented!("phase 8, Builder A")
    }
}

/// A shared row, for the fixtures that build [`Row::Entry`]s.
#[cfg(test)]
pub(crate) fn entry_row(row: crate::model::chat::timeline::rows::EntryRow) -> Row {
    Row::Entry(std::sync::Arc::new(row))
}
