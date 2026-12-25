//! One open document of the code surface (plan §3.1): the diff, the
//! conflict or the file it shows, its sides' texts (held by content, so a
//! document opened again asks for none), their colours, the gaps the user
//! opened, the rows laid out for the surface's width and the toggles, the
//! list that draws only the rows on screen, the row the keyboard is on,
//! the comment being written and each hunk's changed words.
//!
//! The rows are laid out when what they depend on changes, never in
//! `render`; a change that touches a few rows splices them, so the scroll
//! stays put, and a new layout keeps the line at the top in view.

pub(crate) mod interact;
mod load;

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_client::{ConflictKind, FileDiff, FileRef, TextAnswer, TextMeta};
use ensemblr_core::review::anchor::{Placement, Side};
use ensemblr_core::review::rows::Expanded;
use ensemblr_core::review::{ContentHash, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
use gpui::{
    Context, Entity, FocusHandle, ListAlignment, ListOffset, ListState, SharedString, Subscription,
    Task, px,
};
use gpui_component::Theme;
use gpui_component::input::TextareaState;

use super::highlight::{Highlighted, Look};
use super::{Prefs, Preview, ReviewState};
use crate::model::review::diff_rows::{self, DiffRow, Layout, Note, Notes, Texts};
use crate::model::review::text::Lines;

/// A line row's height: `mono` 13/20 (DL §2.7).
pub(crate) const LINE: f32 = 20.;

/// How far past the viewport the list lays rows out.
const OVERDRAW: f32 = 400.;

/// How wide the surface must be to split (DL §3.3).
pub(crate) const SPLIT_FROM: f32 = 900.;

/// One side of a diff.
#[derive(Debug, Default)]
pub(crate) struct SideDoc {
    /// What the daemon said of it.
    pub(crate) meta: TextMeta,
    /// Its text, a line at a time, once it is here.
    pub(crate) lines: Option<Lines>,
}

/// The picture a document draws in place of its rows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Picture {
    /// It is no picture, or a commit's, which has no file to draw.
    #[default]
    None,
    /// Its file on this Machine.
    Drawn(PathBuf),
    /// Its bytes couldn't be brought here.
    Unfetched,
}

/// What a document shows.
#[derive(Debug, Default)]
pub(crate) enum Content {
    /// It is on its way.
    #[default]
    Loading,
    /// It couldn't be read: the sentence that says why.
    Failed(SharedString),
    /// A diff, or a conflict's ours against theirs.
    Diff {
        /// The diff.
        diff: Box<FileDiff>,
        /// The old side (ours).
        old: SideDoc,
        /// The new side (theirs).
        new: SideDoc,
        /// Which kind of conflict, for a conflict.
        conflict: Option<ConflictKind>,
        /// A conflict's worktree file with its markers, for File mode.
        markers: Option<ContentHash>,
    },
    /// A file.
    File {
        /// What the daemon read.
        answer: Box<TextAnswer>,
        /// Its text, a line at a time.
        lines: Option<Lines>,
        /// The worktree's root on this Machine, for a Markdown file's
        /// images: the document's own path less its repository path.
        root: Option<PathBuf>,
    },
}

/// A line of the comment composer: 13 px text at the windows' 1.45 line
/// height. It grows from one line to two fifths of the window.
pub(crate) const COMPOSER_LINE: f32 = 13. * 1.45;

/// The comment being written.
#[derive(Debug)]
pub(crate) struct Composer {
    /// Its side.
    pub(crate) side: Side,
    /// Its line; `None` for the whole file.
    pub(crate) line: Option<u32>,
    /// The field.
    pub(crate) input: Entity<TextareaState>,
    /// It is on its way to the daemon.
    pub(crate) sending: bool,
}

/// What the rows were laid out for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Laid {
    layout: Layout,
    revision: u64,
    composer: Option<(Side, Option<u32>)>,
    expanded: Expanded,
    loaded: bool,
    markers: bool,
}

/// One document.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags, each set by its own read"
)]
pub(crate) struct CodeDoc {
    review: Entity<ReviewState>,
    preview: Preview,
    content: Content,
    /// The old side's colours, then the new's.
    colours: [Option<Arc<Highlighted>>; 2],
    /// The look those colours were made for.
    look: Look,
    expanded: Expanded,
    rows: Vec<DiffRow>,
    laid: Option<Laid>,
    list: ListState,
    cursor: usize,
    composer: Option<Composer>,
    /// Each side's changed words, by line: old, then new.
    words: [HashMap<u32, Vec<Range<usize>>>; 2],
    /// The hunks whose words were asked for.
    asked: BTreeSet<u32>,
    /// The sideways scroll: old (and every unified row), then new, as
    /// each split column scrolls on its own.
    offset: [f32; 2],
    /// The surface's width, a column's width, and the columns a side
    /// holds.
    width: f32,
    advance: f32,
    columns: (u32, u32),
    /// The widest line's columns, which bound the sideways scroll, and
    /// each side's, which bound its split column's.
    widest: u32,
    widest_side: [u32; 2],
    focus: FocusHandle,
    /// Colours come in the same frame: the snapshots' deterministic draw.
    sync: bool,
    /// The texts were asked for again, none taken as held.
    retried: bool,
    /// The Changes list's texts the diff was last read again for.
    reread: Option<load::Hashes>,
    /// The review revision a read again failed at: the next one tries again.
    reread_failed: Option<u64>,
    /// A conflict's worktree file with its markers, once read.
    markers: Option<Lines>,
    /// File mode shows those markers in place of the diff.
    showing_markers: bool,
    /// A picture file's picture.
    picture: Picture,
    /// The read on its way: a newer one drops it, so an older answer
    /// landing late never replaces a newer one.
    reading: Option<Task<()>>,
    /// Each side's colouring on its way, old then new: new content or a
    /// newer colouring drops it, so old runs never style new text.
    colouring: [Option<Task<()>>; 2],
    tasks: Vec<Task<()>>,
    /// How many posted comments the daemon answered: tests wait on it.
    #[cfg(test)]
    answered: usize,
    _subscriptions: Vec<Subscription>,
}

impl CodeDoc {
    /// The document `preview` names, read through `review`.
    pub(crate) fn new(
        review: Entity<ReviewState>,
        preview: Preview,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.observe(&review, |doc, _, cx| doc.relayout(cx)),
            cx.observe_global::<Theme>(Self::restyle),
        ];
        let mut doc = Self {
            review,
            preview,
            content: Content::Loading,
            colours: [None, None],
            look: Look::now(cx),
            expanded: Expanded::default(),
            rows: Vec::new(),
            laid: None,
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW))
                .with_uniform_item_height(px(LINE)),
            cursor: 0,
            composer: None,
            words: [HashMap::new(), HashMap::new()],
            asked: BTreeSet::new(),
            offset: [0., 0.],
            width: 0.,
            advance: 8.,
            columns: (0, 0),
            widest: 0,
            widest_side: [0, 0],
            focus: cx.focus_handle(),
            sync: false,
            retried: false,
            reread: None,
            reread_failed: None,
            markers: None,
            showing_markers: false,
            picture: Picture::None,
            reading: None,
            colouring: [None, None],
            tasks: Vec::new(),
            #[cfg(test)]
            answered: 0,
            _subscriptions: subscriptions,
        };
        doc.load(cx);
        doc
    }

    /// The document with `content` already read: snapshots' and view
    /// tests' way in, its colours drawn at once.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn offline(
        review: Entity<ReviewState>,
        preview: Preview,
        content: Content,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut doc = Self::new(review, preview, cx);
        doc.sync = true;
        doc.reading = None;
        doc.receive(content, cx);
        doc
    }

    /// Colours what it receives next on the background executor, as a
    /// connected document does.
    #[cfg(test)]
    pub(crate) const fn colour_in_background(&mut self) {
        self.sync = false;
    }

    /// How many posted comments the daemon answered, taken or refused.
    #[cfg(test)]
    pub(crate) const fn answered(&self) -> usize {
        self.answered
    }

    /// Draws the picture at `path`: snapshots' and view tests' way to a
    /// picture without a daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_picture(&mut self, path: PathBuf) {
        self.picture = Picture::Drawn(path);
    }

    /// Whether a comment on `side` can go on a line here.
    pub(crate) const fn anchors(&self, side: Side) -> bool {
        self.preview.anchors(side)
    }

    /// The Child worktree it was opened in; `None` for the root.
    pub(crate) const fn worktree(&self) -> Option<WorktreeId> {
        self.preview.worktree()
    }

    /// Its Workspace.
    pub(crate) const fn workspace(&self) -> WorkspaceId {
        self.preview.workspace()
    }

    /// The file it shows, in the worktree; `None` for one outside it.
    pub(crate) fn path(&self) -> Option<&RepoPath> {
        match &self.preview {
            Preview::Diff { path, .. }
            | Preview::Conflict { path, .. }
            | Preview::File {
                file: FileRef::Workspace { path },
                ..
            } => Some(path),
            Preview::File { .. } => None,
        }
    }

    /// The preview this document was opened for.
    pub(crate) const fn preview(&self) -> &Preview {
        &self.preview
    }

    /// The name the header shows.
    pub(crate) fn title(&self) -> String {
        match &self.preview {
            Preview::File {
                file: FileRef::External { path },
                ..
            } => path.display().to_string(),
            _ => self.path().map(ToString::to_string).unwrap_or_default(),
        }
    }

    /// The source of the diff it shows; `None` for a file or a conflict.
    pub(crate) const fn diff_source(&self) -> Option<DiffSource> {
        match &self.preview {
            Preview::Diff { source, .. } => Some(*source),
            Preview::File { .. } | Preview::Conflict { .. } => None,
        }
    }

    /// What it shows.
    pub(crate) const fn content(&self) -> &Content {
        &self.content
    }

    /// Whether it shows a diff, two sides, rather than a file.
    pub(crate) const fn content_is_diff(&self) -> bool {
        matches!(self.content, Content::Diff { .. })
    }

    /// Whether it is a picture file with text too, an SVG: it shows the
    /// picture or, with Source on, the text.
    pub(crate) fn picture_has_source(&self) -> bool {
        matches!(self.picture, Picture::Drawn(_)) && self.lines(Side::New).is_some()
    }

    /// The picture the body draws in place of rows: a picture file's,
    /// unless it has text and `source` asks for that.
    pub(crate) fn shown_picture(&self, source: bool) -> Option<&Path> {
        if source && self.picture_has_source() {
            return None;
        }
        match &self.picture {
            Picture::Drawn(path) => Some(path),
            Picture::None | Picture::Unfetched => None,
        }
    }

    /// Whether it has a picture that couldn't be brought to this Machine.
    pub(crate) fn picture_unfetched(&self) -> bool {
        self.picture == Picture::Unfetched
    }

    /// Whether the body draws a Markdown file rendered, its rows hidden,
    /// unless `source` asks for its text.
    pub(crate) fn renders_markdown(&self, source: bool) -> bool {
        !source
            && matches!(self.content, Content::File { .. })
            && crate::model::review::language::is_markdown(&self.title())
    }

    /// The rows, as laid out.
    pub(crate) fn rows(&self) -> &[DiffRow] {
        &self.rows
    }

    /// The list that draws them.
    pub(crate) fn list(&self) -> &ListState {
        &self.list
    }

    /// The row the keyboard is on.
    pub(crate) const fn cursor(&self) -> usize {
        self.cursor
    }

    /// The comment being written.
    pub(crate) const fn composer(&self) -> Option<&Composer> {
        self.composer.as_ref()
    }

    /// Its focus: the code surface's key context.
    pub(crate) const fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// The sideways scroll of `side`'s text: in a split diff each column
    /// has its own; unified rows share the first.
    pub(crate) const fn offset(&self, side: Side, split: bool) -> f32 {
        *slot(&self.offset, if split { side } else { Side::Old })
    }

    /// `side`'s text.
    pub(crate) const fn lines(&self, side: Side) -> Option<&Lines> {
        if self.showing_markers {
            return self.markers.as_ref();
        }
        match (&self.content, side) {
            (Content::Diff { old, .. }, Side::Old) => old.lines.as_ref(),
            (Content::Diff { new, .. }, Side::New) => new.lines.as_ref(),
            (Content::File { lines, .. }, Side::New) => lines.as_ref(),
            _ => None,
        }
    }

    /// `side`'s colours, once they are here.
    pub(crate) fn colours(&self, side: Side) -> Option<&Highlighted> {
        if self.showing_markers {
            return None;
        }
        slot(&self.colours, side).as_deref()
    }

    /// `side`'s changed words on `line`.
    pub(crate) fn words(&self, side: Side, line: u32) -> &[Range<usize>] {
        slot(&self.words, side)
            .get(&line)
            .map_or(&[], Vec::as_slice)
    }

    /// Whether the surface is wide enough to split. `width` leaves out the
    /// scrollbar's gutter; the threshold is the pane's, as Split's tip says.
    pub(crate) fn can_split(&self) -> bool {
        self.width + ensemblr_ui::scrollbars::GUTTER >= SPLIT_FROM
            && matches!(self.content, Content::Diff { .. })
    }

    /// Whether `width`, `advance` and `columns` differ from what the surface
    /// holds: the view asks before it writes, as it measures on every frame.
    /// A new mono font moves the advance a little with the columns the same.
    pub(crate) fn geometry_differs(&self, width: f32, advance: f32, columns: (u32, u32)) -> bool {
        (self.width - width).abs() >= 0.5
            || (self.advance - advance).abs() >= 0.01
            || self.columns != columns
    }

    /// The surface is `width` wide, holding `columns` a unified line and
    /// a split side: the rows lay out again when wrap depends on it.
    pub(crate) fn set_geometry(
        &mut self,
        width: f32,
        advance: f32,
        columns: (u32, u32),
        cx: &mut Context<'_, Self>,
    ) {
        if !self.geometry_differs(width, advance, columns) {
            return;
        }
        self.width = width;
        self.advance = advance;
        self.columns = columns;
        self.relayout(cx);
        // The header reads the width too (Split, the View menu), even when
        // the rows lay out the same.
        cx.notify();
    }

    /// The surface's width.
    pub(crate) const fn width(&self) -> f32 {
        self.width
    }

    /// One column's width in the code face, in px.
    pub(crate) const fn advance(&self) -> f32 {
        self.advance
    }

    /// The sideways scroll's reach: the widest line, in pixels; in a
    /// split diff, `side`'s widest.
    pub(crate) fn widest_px(&self, side: Side, split: bool) -> f32 {
        let widest = if split {
            *slot(&self.widest_side, side)
        } else {
            self.widest
        };
        f32::from(u16::try_from(widest).unwrap_or(u16::MAX)) * self.advance
    }

    /// How the rows are laid out now.
    fn layout(&self, prefs: Prefs) -> Layout {
        let split = prefs.split && self.can_split();
        let columns = if split {
            self.columns.1
        } else {
            self.columns.0
        };
        Layout {
            split,
            whole: prefs.whole,
            wrap: (prefs.wrap && columns > 0).then_some(columns),
            hidden: prefs.hidden,
        }
    }

    /// Lays the rows out for the current toggles, width, comments,
    /// composer and gaps, and schedules any requested reveal.
    ///
    /// The reveal runs after the scroll anchor is restored and after a
    /// review notification has released its borrow on the review.
    pub(crate) fn relayout(&mut self, cx: &mut Context<'_, Self>) {
        self.reread_if_moved(cx);
        let state = self.review.read(cx);
        let laid = Laid {
            layout: self.layout(state.prefs()),
            revision: state.shown().review_revision,
            composer: self
                .composer
                .as_ref()
                .map(|composer| (composer.side, composer.line)),
            expanded: self.expanded.clone(),
            loaded: !matches!(self.content, Content::Loading),
            markers: self.markers.is_some(),
        };
        let reveal = laid.loaded && state.has_reveal(&self.preview);
        if self.laid.as_ref() != Some(&laid) {
            let prefs = state.prefs();
            let notes = self.notes(&state.shown().review, laid.composer);
            self.showing_markers = prefs.whole && self.markers.is_some();
            let rows = self.build(laid.layout, &notes, prefs);
            let relaid = self
                .laid
                .as_ref()
                .is_some_and(|before| before.layout != laid.layout);
            self.apply(rows, relaid);
            self.laid = Some(laid);
            cx.notify();
        }
        if reveal {
            let doc = cx.weak_entity();
            cx.defer(move |cx| {
                let _gone = doc.update(cx, Self::reveal_line);
            });
        }
    }

    /// Takes this document's pending reveal and scrolls its text to the line.
    /// A rendered Markdown file or picture has no visible line rows to reveal.
    /// Before the list has a viewport, anchor it directly to the target row.
    fn reveal_line(&mut self, cx: &mut Context<'_, Self>) {
        let Some(line) = self
            .review
            .update(cx, |review, _| review.take_reveal(&self.preview))
        else {
            return;
        };
        let source = self.review.read(cx).prefs().source;
        if !matches!(self.picture, Picture::Drawn(_))
            && !self.renders_markdown(source)
            && let Some(row) = self.row_of_line(line)
        {
            self.set_cursor(row, cx);
            if self.list.viewport_bounds().size.height == px(0.) {
                self.list.scroll_to(ListOffset {
                    item_ix: row,
                    offset_in_item: px(0.),
                });
            }
        }
    }

    /// The rows for `layout`.
    fn build(&self, layout: Layout, notes: &Notes, prefs: Prefs) -> Vec<DiffRow> {
        match &self.content {
            Content::Diff {
                diff,
                old,
                new,
                markers,
                ..
            } => {
                if prefs.whole
                    && markers.is_some()
                    && let Some(lines) = &self.markers
                {
                    // The marker text numbers its lines its own way: only
                    // what sits on the whole file shows over it.
                    let on_file = Notes {
                        file: notes.file.clone(),
                        composer: notes.composer.filter(|(_, line)| line.is_none()),
                        ..Notes::default()
                    };
                    return diff_rows::file(lines, layout, &on_file);
                }
                diff_rows::diff(
                    &diff.hunks,
                    Texts {
                        old: old.lines.as_ref(),
                        new: new.lines.as_ref(),
                    },
                    layout,
                    &self.expanded,
                    notes,
                )
            }
            Content::File {
                lines: Some(lines), ..
            } => diff_rows::file(lines, layout, notes),
            Content::File { .. } | Content::Loading | Content::Failed(_) => Vec::new(),
        }
    }

    /// Puts `rows` in: a splice when only some changed, a new layout that
    /// keeps the line at the top when the whole layout did.
    fn apply(&mut self, rows: Vec<DiffRow>, relaid: bool) {
        if relaid || self.rows.is_empty() {
            let top = self.list.logical_scroll_top();
            let anchor = diff_rows::anchor_from(&self.rows, top.item_ix);
            self.list.reset_with_uniform_height(rows.len(), px(LINE));
            if let Some(index) = anchor.and_then(|anchor| diff_rows::find(&rows, anchor)) {
                self.list.scroll_to(ListOffset {
                    item_ix: index,
                    offset_in_item: top.offset_in_item,
                });
            }
        } else if let Some((range, count)) = diff_rows::splice(&self.rows, &rows) {
            self.list.splice(range, count);
        }
        // The keyboard stays on its line when a thread lands above it.
        let kept = self
            .rows
            .get(self.cursor)
            .and_then(diff_rows::anchor)
            .and_then(|line| diff_rows::find(&rows, line));
        self.cursor = kept
            .unwrap_or(self.cursor)
            .min(rows.len().saturating_sub(1));
        self.rows = rows;
    }

    /// Where `review`'s threads on this file sit, and the composer.
    fn notes(
        &self,
        review: &ensemblr_client::ReviewView,
        composer: Option<(Side, Option<u32>)>,
    ) -> Notes {
        let mut notes = Notes {
            composer,
            ..Notes::default()
        };
        let Some(path) = self.path() else {
            return notes;
        };
        for (index, view) in review.comments.iter().enumerate() {
            if &view.comment.path != path {
                continue;
            }
            let side = view.comment.anchor.side;
            match view.placement {
                Placement::At { line } if self.preview.anchors(side) => {
                    place(&mut notes, side, line, Note::Local(index));
                }
                Placement::File => notes.file.push(Note::Local(index)),
                Placement::At { .. } | Placement::Outdated => {}
            }
        }
        for (index, thread) in review.github.threads.iter().enumerate() {
            if thread.outdated || thread.path.as_ref() != Some(path) {
                continue;
            }
            // shortcut: GitHub's head line is taken as the worktree's; the
            // daemon relocating it from the head blob is the upgrade.
            match thread.line {
                Some(line) if self.preview.anchors(thread.side) => {
                    place(&mut notes, thread.side, line, Note::Github(index));
                }
                Some(_) => {}
                None => notes.file.push(Note::Github(index)),
            }
        }
        notes
    }
}

/// `note` under `side`'s line `line`.
fn place(notes: &mut Notes, side: Side, line: u32, note: Note) {
    let map = match side {
        Side::Old => &mut notes.old,
        Side::New => &mut notes.new,
    };
    map.entry(line).or_default().push(note);
}

/// `side`'s slot of a per-side pair: old, then new.
const fn slot<T>(pair: &[T; 2], side: Side) -> &T {
    let [old, new] = pair;
    match side {
        Side::Old => old,
        Side::New => new,
    }
}

/// `side`'s slot of a per-side pair, to change.
const fn slot_mut<T>(pair: &mut [T; 2], side: Side) -> &mut T {
    let [old, new] = pair;
    match side {
        Side::Old => old,
        Side::New => new,
    }
}

/// Which sideways offset `side`'s text scrolls by.
pub(crate) const fn scroll_slot(side: Side, split: bool) -> usize {
    match (side, split) {
        (Side::New, true) => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::TextAnswer;
    use gpui::{AppContext as _, TestAppContext};

    use super::*;
    use crate::model::workspaces::testing::workspace_id;
    use crate::state::app::AppState;

    /// Creates the offline review in `cx` and returns it with the preview
    /// identity of a text file.
    fn fixture(cx: &mut TestAppContext) -> (Entity<ReviewState>, Preview) {
        cx.update(ensemblr_ui::theme::init);
        let app = cx.new(|_| AppState::offline());
        let review = cx.new(|cx| ReviewState::new(app, cx));
        let preview = Preview::File {
            worktree: None,
            workspace: workspace_id(1),
            file: FileRef::Workspace {
                path: RepoPath::parse("a.rs").unwrap(),
            },
        };
        (review, preview)
    }

    /// Creates an offline document in `cx` for `preview` with three lines
    /// of text and observes its `review` for reveal requests.
    fn file_doc(
        review: Entity<ReviewState>,
        preview: Preview,
        cx: &mut TestAppContext,
    ) -> Entity<CodeDoc> {
        cx.new(|cx| {
            CodeDoc::offline(
                review,
                preview,
                Content::File {
                    answer: Box::new(TextAnswer {
                        hash: ContentHash::from_bytes([1; 20]),
                        text: None,
                        bytes: 5,
                        lines: 3,
                        truncated: false,
                        outside: false,
                        resolved: None,
                    }),
                    lines: Some(Lines::new("a\nb\nc".into())),
                    root: None,
                },
                cx,
            )
        })
    }

    /// Checks that a pending reveal is applied when the matching file loads.
    #[gpui::test]
    fn a_file_opened_at_a_line_puts_the_cursor_on_it(cx: &mut TestAppContext) {
        let (review, preview) = fixture(cx);
        review.update(cx, |review, cx| review.open_at(preview.clone(), 2, cx));
        let doc = file_doc(review.clone(), preview.clone(), cx);
        cx.run_until_parked();
        doc.read_with(cx, |doc, _| {
            assert_eq!(doc.cursor(), 1);
            assert_eq!(doc.list().logical_scroll_top().item_ix, 1);
        });
        review.update(cx, |review, _| {
            assert_eq!(review.take_reveal(&preview), None);
        });
    }

    /// Checks that another open moves the cursor in an existing document and
    /// that a line beyond the current file lands on its last line.
    #[gpui::test]
    fn opening_an_open_file_at_a_line_moves_its_cursor_there(cx: &mut TestAppContext) {
        let (review, preview) = fixture(cx);
        let doc = file_doc(review.clone(), preview.clone(), cx);
        for (line, row) in [(2, 1), (40, 2), (1, 0)] {
            review.update(cx, |review, cx| review.open_at(preview.clone(), line, cx));
            cx.run_until_parked();
            doc.read_with(cx, |doc, _| assert_eq!(doc.cursor(), row));
        }
    }

    /// Checks that a different document leaves the pending reveal available.
    #[gpui::test]
    fn a_reveal_for_another_preview_is_left_alone(cx: &mut TestAppContext) {
        let (review, preview) = fixture(cx);
        let other = Preview::File {
            worktree: None,
            workspace: workspace_id(1),
            file: FileRef::External {
                path: "/other.rs".into(),
            },
        };
        let doc = file_doc(review.clone(), other, cx);
        review.update(cx, |review, cx| review.open_at(preview.clone(), 2, cx));
        cx.run_until_parked();
        doc.read_with(cx, |doc, _| assert_eq!(doc.cursor(), 0));
        let matching = file_doc(review, preview, cx);
        cx.run_until_parked();
        matching.read_with(cx, |doc, _| assert_eq!(doc.cursor(), 1));
    }
}
