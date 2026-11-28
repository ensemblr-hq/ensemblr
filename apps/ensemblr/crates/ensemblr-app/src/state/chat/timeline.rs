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
//!
//! The list's rows are the window's, with the sentinels around them:
//! `LoadingOlder` first while older entries exist, then the entries, then
//! the prompts the daemon hasn't recorded yet and the live tail, those two
//! only while the window holds the newest entry. One page is read at a time
//! (`pump`), asked for from the list's scroll handler near either edge and,
//! after an open or an older page, while the window is shorter than
//! `window::FILL`. `fold` takes in what the feed and the pages bring.
//! `prompts` keeps every prompt of the Session, past the window too, for
//! the rail, and opens the window at one the rail jumps to.

mod branch;
mod echoes;
mod fold;
mod prompts;
mod pump;
mod scroll;

use super::activity;

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use ensemblr_client::{
    Client, ClientError, LiveKind, SessionChange, SessionDetail, SessionState, SessionSummary,
    SessionView, TimelinePage, TimelinePrompt,
};
use ensemblr_core::SessionId;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::markdown::{Answers, Resolver};
use ensemblr_ui::timeline::Preset;
use gpui::{
    AppContext as _, Context, Entity, EventEmitter, ListAlignment, ListOffset, ListState,
    SharedString, Subscription, Task, px,
};
use gpui_component::text::TextViewState;

use super::render_cache::{self, RenderCache, SYNC_BYTES};
use crate::model::chat::ToolCalls;
use crate::model::chat::echo::Echo;
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::live::LiveTail;
use crate::model::chat::timeline::window::{NEAR, Window};
use crate::runtime::Io;
use crate::state::blobs::Blobs;
use ensemblr_ui::highlight::HighlightCache;

/// How far past the viewport the list lays rows out, each side.
pub(crate) const OVERDRAW: f32 = 600.;

/// How much of the view `PgUp` and `PgDn` scroll: a little less than all
/// of it, so a line of the last view stays.
const PAGE_SCROLL: f32 = 0.9;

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
    /// The subscription ended.
    Failed(ClientError),
    /// A page asked for couldn't be read.
    PageFailed(ClientError),
}

/// One block the Harness is still writing, as the live row shows it.
#[derive(Debug, Clone)]
pub(crate) struct LiveView {
    /// What it holds.
    pub(crate) kind: LiveKind,
    /// The end of its text so far, its last 200 characters (all a tool
    /// call's input or thinking's last sentence needs); an answer's whole
    /// text is in `view`.
    pub(crate) text: SharedString,
    /// Text and thinking, parsed as they grow, the tail only: `None` for a
    /// tool call's input.
    pub(crate) view: Option<Entity<TextViewState>>,
}

/// Which page is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// Older entries, before the window's first.
    Older,
    /// Newer entries, after the window's last.
    Newer,
    /// The newest page: Jump to latest.
    Latest,
    /// The page from this prompt on: the rail jumped to it.
    At(TimelineSeq),
}

/// What the list holds around the window's rows, as it was last told.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Shown {
    /// `LoadingOlder` is the first row.
    older: bool,
    /// The window's rows.
    entries: usize,
    /// `Pending` rows after them.
    pending: usize,
    /// `Live` is the last row.
    live: bool,
}

impl Shown {
    fn total(self) -> usize {
        usize::from(self.older) + self.entries + self.pending + usize::from(self.live)
    }
}

/// What a fling read, for the bench (phase 8's §4).
#[cfg(feature = "bench")]
#[derive(Debug, Clone, Default)]
pub(crate) struct Paging {
    /// Pages read.
    pub(crate) pages: u64,
    /// How long each took, from asking to having it.
    pub(crate) page_ms: Vec<f64>,
    /// The most rows the window held at once.
    pub(crate) held_max: usize,
}

/// One on-screen tab's timeline.
pub(crate) struct SessionTimeline {
    pub(super) session: SessionId,
    summary: Option<SessionSummary>,
    /// Where the Session was when the app last heard, until the feed's
    /// first view brings its summary.
    known: Option<SessionState>,
    pub(super) detail: Option<SessionDetail>,
    pub(super) activity: activity::ActivityState,
    pub(super) activity_brief: ensemblr_client::ActivityBrief,
    rows: Vec<Row>,
    list: ListState,
    live: Vec<LiveView>,
    /// How tool calls show until toggled.
    tool_calls: ToolCalls,
    /// The rows toggled from that.
    toggled: HashSet<TimelineSeq>,
    /// The settled turns whose work line was toggled from that.
    toggled_turns: HashSet<u32>,
    /// The Turns whose diff summaries are expanded.
    shown_changes: HashSet<u32>,
    /// Counts each change to what the rows show, so a view lays its lines
    /// out again only after one; streamed text alone doesn't count.
    revision: u64,
    /// The prompt a Session branch was last asked from, and where it is.
    branch: Option<(TimelineSeq, ensemblr_ui::timeline::BranchState)>,
    /// Why the daemon refused the last press of the Continue at reset
    /// switch, said in the failure row until the next press.
    pub(super) continue_refused: Option<String>,
    /// The view sits at the newest entry, and follows the stream.
    following: bool,
    /// Rows that arrived below the view while it didn't follow.
    below: u32,
    /// The entries it holds, folded into rows.
    window: Window,
    /// The rows a fixture gave, which stand for the window's.
    fixed: Option<Vec<Row>>,
    /// What the window's rows have around them in the list.
    shown: Shown,
    /// The blocks still being written, whole.
    tail: LiveTail,
    /// Its tab's prompts sent and not yet recorded, as `AppState` keeps
    /// them (`model::chat::echo`).
    echoes: Vec<Echo>,
    /// The prompt ids of its echoes the Session's queue was seen holding:
    /// a queued echo shows only once it left the queue, never before it
    /// got there.
    listed: Vec<PromptId>,
    /// The echoes the entries folded since the last notify recorded, for
    /// `AppState` to let go ([`Recorded`]).
    retired: Vec<u64>,
    /// Each row's parsed text, by entry and part, with its source's hash.
    cache: RenderCache,
    /// The window's rows in view, as the scroll handler last said; `None`
    /// while it sits at the bottom, where it opens.
    visible: Option<Range<usize>>,
    /// Its tab is off screen.
    pub(super) suspended: bool,
    pub(super) client: Option<Client>,
    pub(super) io: Option<Io>,
    follow: Option<Task<()>>,
    asked: Option<Asked>,
    /// A page couldn't be read: the next is asked for when the view moves,
    /// not at once.
    stalled: bool,
    reading: Option<Task<()>>,
    /// Every prompt of the Session, as the daemon last told.
    prompts: Vec<TimelinePrompt>,
    reading_prompts: Option<Task<()>>,
    /// The prompt a page opened the window at, to scroll to the top once
    /// the rows are laid out around it.
    landing: Option<TimelineSeq>,
    #[cfg(feature = "bench")]
    paging: Paging,
    _highlights: Option<Subscription>,
    /// Where its answers' pictures come from: the daemon, through the
    /// client (ADR 0132); `None` shows each as its placeholder.
    media: Option<Arc<dyn Resolver>>,
}

/// The prompts the timeline saw recorded: their echoes' ids, for
/// `AppState` to let go of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Recorded(pub(crate) Vec<u64>);

impl EventEmitter<Recorded> for SessionTimeline {}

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
    /// its newest entries. `known` is the Session's summary as the app
    /// last heard it: a turn that runs shows its working row at once, not
    /// only once the feed's first view comes.
    pub(crate) fn new(
        session: SessionId,
        known: Option<SessionSummary>,
        client: Client,
        io: &Io,
        tool_calls: ToolCalls,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        HighlightCache::install(cx);
        let highlights = cx.observe_global::<HighlightCache>(|_, cx| cx.notify());
        let media = super::pictures::resolver(session, client.clone(), io.clone(), Blobs::get(cx));
        let mut timeline = Self {
            client: Some(client),
            io: Some(io.clone()),
            _highlights: Some(highlights),
            media: Some(media),
            activity_brief: known
                .as_ref()
                .map_or(ensemblr_client::ActivityBrief::EMPTY, |summary| {
                    summary.activity.clone()
                }),
            known: known.map(|summary| summary.state),
            ..Self::empty(session, Vec::new(), Vec::new(), None, tool_calls)
        };
        timeline.settle();
        timeline.watch_scrolling(cx);
        timeline.subscribe(cx);
        timeline
    }

    /// A timeline of `rows` as they are, following nothing: the snapshots'
    /// and view tests' way to show rows without the fold or a daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn with_rows(
        session: SessionId,
        rows: Vec<Row>,
        live: Vec<LiveView>,
        detail: Option<SessionDetail>,
    ) -> Self {
        let mut timeline = Self::empty(session, rows.clone(), live, detail, ToolCalls::default());
        timeline.shown.entries = rows.len();
        timeline.fixed = Some(rows);
        timeline
    }

    /// A timeline that folds what the test feeds it, reading nothing: the
    /// pages it asks for are the test's to give.
    #[cfg(test)]
    pub(crate) fn offline(session: SessionId, cx: &mut Context<'_, Self>) -> Self {
        Self::offline_known(session, None, cx)
    }

    /// [`Self::offline`] where the app knew the Session was `known`, as
    /// [`Self::new`] starts.
    #[cfg(test)]
    pub(crate) fn offline_known(
        session: SessionId,
        known: Option<SessionState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut timeline = Self {
            known,
            ..Self::empty(session, Vec::new(), Vec::new(), None, ToolCalls::default())
        };
        timeline.settle();
        timeline.watch_scrolling(cx);
        timeline
    }

    fn empty(
        session: SessionId,
        rows: Vec<Row>,
        live: Vec<LiveView>,
        detail: Option<SessionDetail>,
        tool_calls: ToolCalls,
    ) -> Self {
        let list = ListState::new(rows.len(), ListAlignment::Bottom, px(OVERDRAW));
        Self {
            session,
            summary: None,
            known: None,
            detail,
            activity: activity::ActivityState::default(),
            activity_brief: ensemblr_client::ActivityBrief::EMPTY,
            rows,
            list,
            live,
            tool_calls,
            toggled: HashSet::new(),
            toggled_turns: HashSet::new(),
            shown_changes: HashSet::new(),
            revision: 0,
            branch: None,
            continue_refused: None,
            following: true,
            below: 0,
            window: Window::default(),
            fixed: None,
            shown: Shown::default(),
            tail: LiveTail::default(),
            echoes: Vec::new(),
            listed: Vec::new(),
            retired: Vec::new(),
            cache: RenderCache::default(),
            visible: None,
            suspended: false,
            client: None,
            io: None,
            follow: None,
            asked: None,
            stalled: false,
            reading: None,
            prompts: Vec::new(),
            reading_prompts: None,
            landing: None,
            #[cfg(feature = "bench")]
            paging: Paging::default(),
            _highlights: None,
            media: None,
        }
    }

    /// Takes what the subscription or a page brought.
    pub(crate) fn receive(&mut self, feed: TimelineFeed, cx: &mut Context<'_, Self>) {
        self.read_prompts_for(&feed, cx);
        match feed {
            TimelineFeed::View(view) => self.take_view(*view, cx),
            TimelineFeed::Changes(changes) => self.take_changes(changes, cx),
            TimelineFeed::Page(page) => self.take_page(page),
            TimelineFeed::Failed(error) => {
                tracing::warn!(%error, session = %self.session, "the timeline stopped following");
                self.follow = None;
                self.activity_disconnected();
            }
            TimelineFeed::PageFailed(error) => {
                tracing::warn!(%error, session = %self.session, "a timeline page couldn't be read");
                self.asked = None;
                self.stalled = true;
            }
        }
        self.settle();
        self.land(cx);
        self.ask_for_pages(cx);
        if !self.retired.is_empty() {
            cx.emit(Recorded(std::mem::take(&mut self.retired)));
        }
        cx.notify();
    }

    /// Its Session.
    pub(crate) const fn session(&self) -> SessionId {
        self.session
    }

    /// Counts a change to what the rows show that the timeline didn't fold.
    pub(super) const fn bump(&mut self) {
        self.revision += 1;
    }

    /// Why the daemon refused the last Continue at reset press, if it did.
    pub(crate) fn continue_refused(&self) -> Option<&str> {
        self.continue_refused.as_deref()
    }

    /// Its Session's summary, once the subscription opened.
    pub(crate) const fn summary(&self) -> Option<&SessionSummary> {
        self.summary.as_ref()
    }

    /// What its Session waits on and offers, once the subscription opened.
    pub(crate) const fn detail(&self) -> Option<&SessionDetail> {
        self.detail.as_ref()
    }

    /// Takes `detail` as if the daemon sent it.
    #[cfg(test)]
    pub(crate) fn set_detail(&mut self, detail: SessionDetail, cx: &mut Context<'_, Self>) {
        let detail = Box::new(detail);
        self.take_changes(vec![SessionChange::Detail { detail }], cx);
        cx.notify();
    }

    /// Shows `rows` in a window with newer entries after it, as a page
    /// scrolled back from the feed's end does.
    #[cfg(test)]
    pub(crate) fn show_detached_rows(&mut self, rows: Vec<Row>) {
        self.rows = rows;
        self.window = Window::open(Vec::new(), false, true).0;
    }

    /// Whether the rows hold the Session's newest entry: the window is
    /// attached to the feed's end, or a fixture stands for it. The summary
    /// doesn't name the newest turn, so a row can claim to be the latest
    /// only while this holds.
    pub(crate) fn holds_newest(&self) -> bool {
        self.fixed.is_some() || self.window.attached()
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
        self.below.saturating_add(self.window.unseen())
    }

    /// Whether the row of `seq` shows expanded: the default, unless the
    /// user toggled it.
    pub(crate) fn is_expanded(&self, seq: TimelineSeq) -> bool {
        (self.tool_calls == ToolCalls::Expanded) != self.toggled.contains(&seq)
    }

    /// The entries toggled from how they show by default.
    pub(crate) const fn toggled(&self) -> &HashSet<TimelineSeq> {
        &self.toggled
    }

    /// The settled turns whose work line was toggled.
    pub(crate) const fn toggled_turns(&self) -> &HashSet<u32> {
        &self.toggled_turns
    }

    /// Returns the Turns whose full diff summaries are shown.
    pub(crate) const fn shown_changes(&self) -> &HashSet<u32> {
        &self.shown_changes
    }

    /// Whether tool calls show open until toggled.
    pub(crate) fn calls_open(&self) -> bool {
        self.tool_calls == ToolCalls::Expanded
    }

    /// How many times what the rows show has changed.
    pub(crate) const fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether the Session works or waits for the user: its turn runs.
    pub(crate) fn at_work(&self) -> bool {
        self.summary
            .as_ref()
            .map(|summary| summary.state)
            .or(self.known)
            .is_some_and(|state| crate::model::workspaces::in_turn(&state))
    }
}

impl SessionTimeline {
    /// Opens or folds the work line of the settled turn `turn`.
    pub(crate) fn toggle_turn(&mut self, turn: u32, cx: &mut Context<'_, Self>) {
        if !self.toggled_turns.remove(&turn) {
            self.toggled_turns.insert(turn);
        }
        self.revision += 1;
        cx.notify();
    }

    /// Toggles the diff summary of `turn`, remeasures its row and notifies `cx`.
    pub(crate) fn toggle_changes(&mut self, turn: u32, cx: &mut Context<'_, Self>) {
        if !self.shown_changes.remove(&turn) {
            self.shown_changes.insert(turn);
        }
        let index = self
            .rows()
            .iter()
            .rposition(|row| matches!(row, Row::Entry(entry) if entry.entry.turn == turn));
        self.row_toggled(index, cx);
    }

    /// Expands or collapses the row of `seq` and notifies `cx`.
    pub(crate) fn toggle(&mut self, seq: TimelineSeq, cx: &mut Context<'_, Self>) {
        if !self.toggled.remove(&seq) {
            self.toggled.insert(seq);
        }
        self.row_toggled(self.row_index(seq), cx);
    }

    /// Revises the timeline, remeasures the toggled row at `index` if loaded,
    /// and notifies the observers in `cx`.
    fn row_toggled(&mut self, index: Option<usize>, cx: &mut Context<'_, Self>) {
        self.revision += 1;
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
        self.toggled_turns.clear();
        self.revision += 1;
        self.list.remeasure();
        cx.notify();
    }

    /// Jump to latest: shows the newest entries and follows again. A window
    /// that holds them scrolls there; one that doesn't reads the newest
    /// page and starts over from it.
    pub(crate) fn jump_to_latest(&mut self, cx: &mut Context<'_, Self>) {
        self.below = 0;
        if self.window.attached() {
            self.list.scroll_to_end();
            self.following = true;
            self.visible = None;
        } else {
            self.read(Asked::Latest, cx);
        }
        cx.notify();
    }

    /// `PgUp` or `PgDn`: scrolls `pages` of the view, up when negative.
    pub(crate) fn scroll_pages(&mut self, pages: f32, cx: &mut Context<'_, Self>) {
        let height = self.list.viewport_bounds().size.height;
        self.list.scroll_by(height * pages * PAGE_SCROLL);
        self.scrolled_by_keys(cx);
    }

    /// Home: scrolls to the first row the window holds; older pages follow.
    pub(crate) fn scroll_to_top(&mut self, cx: &mut Context<'_, Self>) {
        self.scroll_to_row(0, cx);
    }

    /// Scrolls the list so `row` is at its top: the rail's jump to a
    /// prompt.
    pub(crate) fn scroll_to_row(&mut self, row: usize, cx: &mut Context<'_, Self>) {
        self.list.scroll_to(ListOffset {
            item_ix: row,
            offset_in_item: px(0.),
        });
        self.scrolled_by_keys(cx);
    }

    /// The keys scrolled the list, which tells the scroll handler nothing:
    /// where the view is now comes from the list's own anchor.
    fn scrolled_by_keys(&mut self, cx: &mut Context<'_, Self>) {
        if self.list.is_scrolled_to_end() == Some(true) && self.window.attached() {
            self.list.scroll_to_end();
            self.following = true;
            self.below = 0;
            self.visible = None;
        } else {
            let rows = self.window.rows().len();
            let top = self.list.logical_scroll_top().item_ix;
            let start = top.saturating_sub(usize::from(self.shown.older)).min(rows);
            self.visible = Some(start..rows.min(start + NEAR));
            self.following = false;
        }
        self.ask_for_pages(cx);
        cx.notify();
    }

    /// The parsed text of part `part` of the row of `seq`, from Markdown
    /// `source`: made once, and again only when `source` changes. Text
    /// over 4 KiB parses in the background: [`Self::is_parsing`] says so
    /// until it lands, and its row is measured again then.
    pub(crate) fn text(
        &mut self,
        seq: TimelineSeq,
        part: u32,
        source: &str,
        cx: &mut Context<'_, Self>,
    ) -> Entity<TextViewState> {
        let key = (seq, part);
        let hash = render_cache::hash(source);
        if let Some(text) = self.cache.get(key, hash) {
            return text;
        }
        let text = cx.new(|cx| TextViewState::markdown(source, cx).selectable(true));
        let parsed = (source.len() > SYNC_BYTES)
            .then(|| cx.observe(&text, move |this, _, cx| this.landed(key, cx)));
        self.cache.put(key, hash, text.clone(), parsed);
        text
    }

    /// Whether part `part` of the row of `seq` is still parsing: its row
    /// shows a skeleton until it lands.
    pub(crate) fn is_parsing(&self, seq: TimelineSeq, part: u32) -> bool {
        self.cache.is_parsing((seq, part))
    }

    /// The prompt that started `turn`, as the user sent it, if the window
    /// holds it: what Retry sends again and Edit prompt puts back. A
    /// message steered into the turn never stands in for it.
    pub(crate) fn prompt(&self, turn: u32) -> Option<Message> {
        self.rows.iter().find_map(|row| {
            let Row::Entry(entry) = row else {
                return None;
            };
            match &entry.entry.kind {
                EntryKind::UserPrompt {
                    text,
                    steered: false,
                    tokens,
                    tray,
                    ..
                } if entry.entry.turn == turn => Some(Message {
                    text: text.clone(),
                    tokens: tokens.clone(),
                    tray: tray.clone(),
                }),
                _ => None,
            }
        })
    }

    /// Its tab went off screen while its Workspace stays in the recent
    /// ones: unsubscribes and drops its parsed text, keeping its window and
    /// heights.
    pub(crate) fn suspend(&mut self, cx: &mut Context<'_, Self>) {
        self.suspended = true;
        self.set_activity_popover(None, cx);
        self.follow = None;
        self.reading = None;
        self.reading_prompts = None;
        self.asked = None;
        self.cache.clear();
        self.live.clear();
        self.tail = LiveTail::default();
        self.settle();
        cx.notify();
    }

    /// Its tab is on screen again: subscribes again, and appends what came
    /// meanwhile, or starts over from the newest page when that doesn't
    /// continue the window.
    pub(crate) fn resume(&mut self, client: Client, io: &Io, cx: &mut Context<'_, Self>) {
        self.suspended = false;
        if self.media.is_some() {
            self.media = Some(super::pictures::resolver(
                self.session,
                client.clone(),
                io.clone(),
                Blobs::get(cx),
            ));
        }
        self.client = Some(client);
        self.io = Some(io.clone());
        self.subscribe(cx);
        cx.notify();
    }

    /// Whether its tab is off screen, following nothing.
    #[cfg(test)]
    pub(crate) const fn is_suspended(&self) -> bool {
        self.suspended
    }

    /// How many parsed texts it holds, and how many live views.
    #[cfg(test)]
    pub(crate) fn held(&self) -> (usize, usize) {
        let live = self.live.iter().filter(|live| live.view.is_some()).count();
        (self.cache.len(), live)
    }

    /// What it reads, for the bench's fling.
    #[cfg(feature = "bench")]
    pub(crate) const fn paging(&self) -> &Paging {
        &self.paging
    }

    /// Whether every row in view shows its content: no parse still
    /// running, and no older page loading in view (the bench's first
    /// paint).
    #[cfg(any(test, feature = "bench"))]
    pub(crate) fn shows_content(&self) -> bool {
        let loading = self.shown.older && self.list.item_is_above_viewport(0) != Some(true);
        self.cache.parsing() == 0 && !loading && self.opened()
    }

    /// Whether the feed's first view arrived.
    const fn opened(&self) -> bool {
        self.summary.is_some()
    }

    /// The list row of the card of the call `call`, when the list holds it:
    /// the row of its tool call or its Subagent start, where a Claude Code
    /// Subagent's own messages sit under it.
    pub(crate) fn row_of_call(&self, call: &str) -> Option<usize> {
        self.rows.iter().position(|row| {
            matches!(row, Row::Entry(entry)
                if entry.entry.parent_call.is_none()
                    && matches!(&entry.entry.kind,
                        EntryKind::ToolCall { call: at, .. }
                        | EntryKind::SubagentStarted { call: at, .. } if at == call))
        })
    }

    /// Scrolls the list to the card of the call `call`, when it holds it.
    pub(crate) fn show_call(&mut self, call: &str, cx: &mut Context<'_, Self>) {
        if let Some(row) = self.row_of_call(call) {
            self.scroll_to_row(row, cx);
        }
    }

    /// The index in the list of the row of `seq`.
    fn row_index(&self, seq: TimelineSeq) -> Option<usize> {
        self.window
            .index_of(seq)
            .map(|index| index + usize::from(self.shown.older))
            .or_else(|| {
                self.rows
                    .iter()
                    .position(|row| matches!(row, Row::Entry(entry) if entry.entry.seq == seq))
            })
    }

    /// The parse of `key` landed: its row is measured again.
    fn landed(&mut self, key: render_cache::Part, cx: &mut Context<'_, Self>) {
        if !self.cache.landed(key) {
            return;
        }
        if let Some(index) = self.row_index(key.0) {
            self.list.remeasure_items(index..index + 1);
        }
        cx.notify();
    }
}

/// Its pictures (ADR 0132): where they come from.
impl SessionTimeline {
    /// The Markdown plugin its answers draw with: the rich pieces
    /// Ensemblr's preset turns on, pictures through the daemon.
    pub(crate) fn answers(&self) -> Answers {
        Answers::answer(Preset::ensemblr().shown()).media(self.media.clone())
    }

    /// Where its pictures come from, when anywhere: an image read's too.
    pub(crate) fn media(&self) -> Option<Arc<dyn Resolver>> {
        self.media.clone()
    }

    /// The same timeline, its pictures through `media`: the snapshots'
    /// stand-in for the daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn with_media(self, media: Arc<dyn Resolver>) -> Self {
        Self {
            media: Some(media),
            ..self
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
