//! What arrives, folded in: the feed's view and changes and the pages read
//! (phase 8, Builder A). Entries go to the window and its row operations to
//! the list as they come, each in the numbering the last one left; the
//! sentinels around the window's rows follow ([`SessionTimeline::settle`]),
//! and the rows the view reads are copied once at the end.

use ensemblr_client::{LiveBlock, LiveKind, SessionChange, SessionView, TimelinePage};
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use gpui::{AppContext as _, Context};
use gpui_component::text::TextViewState;

use super::{Asked, LiveView, SessionTimeline, Shown};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::live::{LiveTail, TAIL_CHARS, tail};
use crate::model::chat::timeline::window::{CAP, Edge, RowOp, Window};
use crate::state::chat::render_cache;

impl SessionTimeline {
    /// Takes in the feed's `view`: the Session as it is now. One that
    /// continues the window adds what is new; one that doesn't starts it over.
    /// A page that couldn't be read before it may be asked for again. `cx`
    /// makes the live blocks' text views.
    pub(super) fn take_view(&mut self, view: SessionView, cx: &mut Context<'_, Self>) {
        let SessionView {
            summary,
            detail,
            entries,
            live,
            earlier,
        } = view;
        let opened = self.opened();
        self.stalled = false;
        self.activity_brief = summary.activity.clone();
        self.summary = Some(summary);
        self.take_activity(&detail.activity, cx);
        self.detail = Some(detail);
        self.revision += 1;
        self.settle_prompts(&entries);
        self.note_queued();
        if opened && self.window.continues(&entries, earlier) {
            let before = self.window.rows().len();
            let ops = self.window.live(entries);
            self.apply(ops);
            self.count_below(before);
        } else {
            let (window, _) = Window::open(entries, earlier, false);
            self.start_over(window);
        }
        self.tail = LiveTail::of(&live);
        self.live = self
            .tail
            .blocks()
            .iter()
            .map(|block| live_view(block, cx))
            .collect();
        self.evict(None);
    }

    /// What changed, in order.
    pub(super) fn take_changes(&mut self, changes: Vec<SessionChange>, cx: &mut Context<'_, Self>) {
        let mut entries = Vec::new();
        for change in changes {
            if !matches!(change, SessionChange::Entry { .. }) {
                self.take_entries(std::mem::take(&mut entries));
            }
            match change {
                SessionChange::Begin { block, kind } => {
                    let index = self.tail.begin(block, kind);
                    if index == self.live.len()
                        && let Some(begun) = self.tail.blocks().get(index)
                    {
                        self.live.push(live_view(begun, cx));
                    }
                }
                SessionChange::Append { block, text } => self.grow(block, &text, cx),
                SessionChange::Entry { entry, completes } => {
                    if let Some(block) = completes {
                        self.take_entries(std::mem::take(&mut entries));
                        self.seal(block, &entry);
                    }
                    entries.push(entry);
                }
                SessionChange::Summary { summary } => {
                    self.activity_brief = summary.activity.clone();
                    self.summary = Some(summary);
                    self.revision += 1;
                }
                SessionChange::Activity(activity) => {
                    let before = self.activity();
                    if before.stale != activity.stale
                        || before.foreground_calls != activity.foreground_calls
                    {
                        self.revision += 1;
                    }
                    self.take_activity(&activity, cx);
                    self.detail.get_or_insert_with(Default::default).activity = activity;
                }
                SessionChange::Detail { detail } => {
                    self.take_activity(&detail.activity, cx);
                    self.detail = Some(*detail);
                    self.note_queued();
                    self.revision += 1;
                }
            }
        }
        self.take_entries(entries);
    }

    /// A page asked for. A prompt recorded in it retires its echo, as one
    /// the feed brings does: it may be older than the view that opened.
    pub(super) fn take_page(&mut self, page: TimelinePage) {
        self.stalled = false;
        self.settle_prompts(&page.entries);
        let seen = self.window.seen();
        let arrived = match self.asked.take() {
            Some(Asked::Older) => {
                let ops = self.window.prepend(page);
                self.apply(ops);
                Some(Edge::Top)
            }
            Some(Asked::Newer) => {
                super::scroll::unpin(&self.list);
                let ops = self.window.append(page);
                self.apply(ops);
                Some(Edge::Bottom)
            }
            Some(Asked::Latest) | None => {
                let (mut window, _) = Window::of_page(page);
                window.catch_up(seen);
                self.start_over(window);
                self.following = true;
                self.below = 0;
                None
            }
            Some(Asked::At(prompt)) => {
                let (mut window, _) = Window::of_page(page);
                window.catch_up(seen);
                self.start_over(window);
                self.landing = Some(prompt);
                None
            }
        };
        self.evict(arrived);
        #[cfg(feature = "bench")]
        {
            self.paging.held_max = self.paging.held_max.max(self.window.rows().len());
        }
    }

    /// Lays the sentinels out around the window's rows as they should be
    /// now, and copies the rows the view reads.
    pub(in crate::state::chat) fn settle(&mut self) {
        let wanted = self.wanted();
        if wanted.older != self.shown.older {
            if wanted.older {
                self.list.splice(0..0, 1);
            } else {
                self.list.splice(0..1, 0);
            }
            self.shown.older = wanted.older;
        }
        let after = usize::from(self.shown.older) + self.shown.entries;
        if wanted.pending != self.shown.pending {
            self.list
                .splice(after..after + self.shown.pending, wanted.pending);
            self.shown.pending = wanted.pending;
        }
        let at = after + self.shown.pending;
        match (self.shown.live, wanted.live) {
            (false, true) => self.list.splice(at..at, 1),
            (true, false) => self.list.splice(at..at + 1, 0),
            _ => {}
        }
        self.shown.live = wanted.live;
        self.mirror();
    }

    /// What the list should hold around the window's rows.
    fn wanted(&self) -> Shown {
        if let Some(fixed) = &self.fixed {
            return Shown {
                older: false,
                entries: fixed.len(),
                pending: self.shown_echoes().count(),
                live: false,
            };
        }
        let attached = self.window.attached();
        Shown {
            older: self.window.more_before(),
            entries: self.window.rows().len(),
            pending: if attached {
                self.shown_echoes().count()
            } else {
                0
            },
            // While a turn runs its working row is the last line.
            live: attached && (!self.live.is_empty() || self.at_work()),
        }
    }

    /// Copies the window's rows and the sentinels into the rows the view
    /// reads: a clone of each row's `Arc`.
    fn mirror(&mut self) {
        let shown = self.shown;
        let mut rows = Vec::with_capacity(shown.total());
        if shown.older {
            rows.push(Row::LoadingOlder);
        }
        match &self.fixed {
            Some(fixed) => rows.extend(fixed.iter().cloned()),
            None => rows.extend(self.window.rows().iter().cloned().map(Row::Entry)),
        }
        rows.extend(
            self.shown_echoes()
                .take(shown.pending)
                .map(|echo| Row::Pending {
                    id: echo.id,
                    message: echo.message.clone(),
                    state: echo.state.clone(),
                }),
        );
        if shown.live {
            rows.push(Row::Live);
        }
        if !same_rows(&self.rows, &rows) {
            self.revision += 1;
        }
        self.rows = rows;
    }

    /// Starts the list over from `window`. A page asked for next to the old
    /// window is dropped: it would land in the new one.
    fn start_over(&mut self, window: Window) {
        if matches!(self.asked, Some(Asked::Older | Asked::Newer)) {
            self.asked = None;
            self.reading = None;
        }
        self.window = window;
        self.needs.set(0);
        self.shown = self.wanted();
        self.list.reset(self.shown.total());
        *self.visible.get_mut() = None;
    }

    /// Applies the window's row operations `ops` to the list. The rows in
    /// view move with the rows above them: an older page puts them past
    /// `NEAR`, so the next one waits for the wheel, even while the window is
    /// past its cap.
    fn apply(&mut self, ops: Vec<RowOp>) {
        let lead = usize::from(self.shown.older);
        for op in ops {
            match op {
                RowOp::Reset(_) => {
                    let window = std::mem::take(&mut self.window);
                    self.start_over(window);
                    return;
                }
                RowOp::Splice { range, count } => {
                    if range == (0..0) && lead == 1 && self.list.logical_scroll_top().item_ix == 0 {
                        self.prepend_under_loading(count);
                    } else {
                        self.list
                            .splice(range.start + lead..range.end + lead, count);
                    }
                    self.shown.entries = self.shown.entries + count - range.len();
                    if let Some(visible) = self.visible.get_mut()
                        && range.start <= visible.start
                    {
                        let moved = |at: usize| (at + count).saturating_sub(range.len());
                        *visible = moved(visible.start)..moved(visible.end);
                    }
                }
                RowOp::Remeasure(range) => {
                    self.list
                        .remeasure_items(range.start + lead..range.end + lead);
                }
            }
        }
    }

    /// Older rows go in while the view's top is the `LoadingOlder` row
    /// itself, which the list anchors on: spliced in under it, they would
    /// push every row in view down by the page. They go in above it, it
    /// goes, and it comes back first, so the anchor moves to the row that
    /// was under it.
    fn prepend_under_loading(&mut self, count: usize) {
        self.list.splice(0..0, count);
        self.list.splice(count..count + 1, 0);
        self.list.splice(0..0, 1);
    }

    /// Entries the feed sent, in order.
    fn take_entries(&mut self, entries: Vec<TimelineEntry>) {
        if entries.is_empty() {
            return;
        }
        self.settle_prompts(&entries);
        let before = self.window.rows().len();
        let ops = self.window.live(entries);
        self.apply(ops);
        self.count_below(before);
        self.evict(None);
    }

    /// Rows added below a view that doesn't follow count for Jump to
    /// latest.
    fn count_below(&mut self, before: usize) {
        if !self.following && self.window.attached() {
            let added = self.window.rows().len().saturating_sub(before);
            self.below = self
                .below
                .saturating_add(u32::try_from(added).unwrap_or(u32::MAX));
        }
    }

    /// Past the cap, drops the side away from the edge a page `arrived`
    /// at, or else from the view. A view at the bottom, which a flick can
    /// reach while an older page is on its way, is the side to keep. There,
    /// the rows the view needs to be full count as in view: folded ones among
    /// them draw nothing, and one dropped would be read again at once.
    fn evict(&mut self, arrived: Option<Edge>) {
        let arrived = arrived.filter(|_| self.visible.borrow().is_some());
        let rows = self.window.rows().len();
        let visible = match &*self.visible.borrow() {
            Some(visible) if !self.is_short() => visible.clone(),
            _ => rows.saturating_sub(self.needs.get())..rows,
        };
        let ops = self.window.evict(&visible, CAP, arrived);
        self.apply(ops);
    }

    /// The daemon recorded prompts: each takes the place of the echo sent
    /// under its prompt id, in the same frame; `AppState` lets them go on
    /// [`super::Settled`]. One recorded with no id retires nothing.
    fn settle_prompts(&mut self, entries: &[TimelineEntry]) {
        let recorded = entries.iter().filter_map(|entry| match &entry.kind {
            EntryKind::UserPrompt { prompt_id, .. } => *prompt_id,
            _ => None,
        });
        let gone = crate::model::chat::echo::retired(&self.echoes, recorded);
        if gone.is_empty() {
            return;
        }
        self.echoes.retain(|echo| !gone.contains(&echo.id));
        self.settled.gone.extend(gone);
    }

    /// More of block `block`: its text grows, parsed from where it was.
    ///
    /// Appends `text`, through `cx`.
    fn grow(&mut self, block: u32, text: &str, cx: &mut Context<'_, Self>) {
        let Some(index) = self.tail.append(block, text) else {
            return;
        };
        let (Some(live), Some(grown)) = (self.live.get_mut(index), self.tail.blocks().get(index))
        else {
            return;
        };
        live.text = tail(&grown.text, TAIL_CHARS).to_owned().into();
        if let Some(view) = &live.view {
            view.update(cx, |view, cx| view.push_str(text, cx));
        }
        if self.shown.live {
            let at = self.shown.total() - 1;
            self.list.remeasure_items(at..at + 1);
        }
    }

    /// Block `block` ended with `entry`: its parsed text, when it is the
    /// entry's, moves into the render cache as part 0.
    fn seal(&mut self, block: u32, entry: &TimelineEntry) {
        let Some((index, sealed)) = self.tail.complete(block) else {
            return;
        };
        let live = (index < self.live.len()).then(|| self.live.remove(index));
        let (EntryKind::Text { text, .. } | EntryKind::Thinking { text, .. }) = &entry.kind else {
            return;
        };
        if let Some(view) = live.and_then(|live| live.view)
            && sealed.text == *text
        {
            self.cache
                .get_mut()
                .put((entry.seq, 0), render_cache::hash(text), view, None);
        }
    }
}

/// How the live row shows `block`: text and thinking parsed as they grow.
///
/// Entities are made in `cx`.
fn live_view(block: &LiveBlock, cx: &mut Context<'_, SessionTimeline>) -> LiveView {
    let view = matches!(block.kind, LiveKind::Text | LiveKind::Thinking)
        .then(|| cx.new(|cx| TextViewState::markdown(&block.text, cx).selectable(true)));
    LiveView {
        kind: block.kind.clone(),
        text: tail(&block.text, TAIL_CHARS).to_owned().into(),
        view,
    }
}

/// Whether `old` and `new` are the same rows: an entry's by its `Arc`, so
/// the check costs a pointer each.
fn same_rows(old: &[Row], new: &[Row]) -> bool {
    old.len() == new.len()
        && old.iter().zip(new).all(|pair| match pair {
            (Row::Entry(old), Row::Entry(new)) => std::sync::Arc::ptr_eq(old, new),
            (old, new) => old == new,
        })
}
