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

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_client::{
    ClientError, ConflictKind, FileDiff, FileRef, TextAnswer, TextMeta, TextRef,
};
use ensemblr_core::review::ContentHash;
use ensemblr_core::review::anchor::{Placement, Side};
use ensemblr_core::review::rows::Expanded;
use ensemblr_core::{RepoPath, WorkspaceId};
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, ListAlignment, ListOffset, ListState,
    SharedString, Subscription, Task, px,
};
use gpui_component::input::TextareaState;

use super::highlight::{self, HighlightCache, Highlighted, Key};
use super::text_cache::TextCache;
use super::{Prefs, Preview, ReviewState};
use crate::model::review::diff_rows::{self, DiffRow, Layout, Note, Notes, Texts};
use crate::model::review::language;
use crate::model::review::text::Lines;
use crate::strings::failures;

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
pub(crate) struct CodeDoc {
    review: Entity<ReviewState>,
    preview: Preview,
    content: Content,
    /// The old side's colours, then the new's.
    colours: [Option<Arc<Highlighted>>; 2],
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
    /// The sideways scroll, shared by every row.
    offset: f32,
    /// The surface's width, a column's width, and the columns a side
    /// holds.
    width: f32,
    advance: f32,
    columns: (u32, u32),
    /// The widest line's columns, which bound the sideways scroll.
    widest: u32,
    focus: FocusHandle,
    /// Colours come in the same frame: the snapshots' deterministic draw.
    sync: bool,
    /// The texts were asked for again, none taken as held.
    retried: bool,
    /// A conflict's worktree file with its markers, once read.
    markers: Option<Lines>,
    /// File mode shows those markers in place of the diff.
    showing_markers: bool,
    tasks: Vec<Task<()>>,
    words_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl CodeDoc {
    /// The document `preview` names, read through `review`.
    pub(crate) fn new(
        review: Entity<ReviewState>,
        preview: Preview,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![cx.observe(&review, |doc, _, cx| doc.relayout(cx))];
        let mut doc = Self {
            review,
            preview,
            content: Content::Loading,
            colours: [None, None],
            expanded: Expanded::default(),
            rows: Vec::new(),
            laid: None,
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW))
                .with_uniform_item_height(px(LINE)),
            cursor: 0,
            composer: None,
            words: [HashMap::new(), HashMap::new()],
            asked: BTreeSet::new(),
            offset: 0.,
            width: 0.,
            advance: 8.,
            columns: (0, 0),
            widest: 0,
            focus: cx.focus_handle(),
            sync: false,
            retried: false,
            markers: None,
            showing_markers: false,
            tasks: Vec::new(),
            words_task: None,
            _subscriptions: subscriptions,
        };
        doc.load(cx);
        doc
    }

    /// The document with `content` already read: snapshots' and view
    /// tests' way in, its colours drawn at once.
    #[cfg(test)]
    pub(crate) fn offline(
        review: Entity<ReviewState>,
        preview: Preview,
        content: Content,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut doc = Self::new(review, preview, cx);
        doc.sync = true;
        doc.tasks.clear();
        doc.receive(content, cx);
        doc
    }

    /// What it previews.
    pub(crate) const fn preview(&self) -> &Preview {
        &self.preview
    }

    /// The review state it reads.
    pub(crate) const fn review(&self) -> &Entity<ReviewState> {
        &self.review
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

    /// What it shows.
    pub(crate) const fn content(&self) -> &Content {
        &self.content
    }

    /// Whether it shows a diff, two sides, rather than a file.
    pub(crate) const fn content_is_diff(&self) -> bool {
        matches!(self.content, Content::Diff { .. })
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

    /// The sideways scroll.
    pub(crate) const fn offset(&self) -> f32 {
        self.offset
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
        self.colours[index(side)].as_deref()
    }

    /// `side`'s changed words on `line`.
    pub(crate) fn words(&self, side: Side, line: u32) -> &[Range<usize>] {
        self.words[index(side)]
            .get(&line)
            .map_or(&[], Vec::as_slice)
    }

    /// Whether the surface is wide enough to split.
    pub(crate) fn can_split(&self) -> bool {
        self.width >= SPLIT_FROM && matches!(self.content, Content::Diff { .. })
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
        if (self.width - width).abs() < 0.5 && self.columns == columns {
            return;
        }
        self.width = width;
        self.advance = advance;
        self.columns = columns;
        self.relayout(cx);
    }

    /// The surface's width.
    pub(crate) const fn width(&self) -> f32 {
        self.width
    }

    /// The sideways scroll's reach: the widest line, in pixels.
    pub(crate) fn widest_px(&self) -> f32 {
        f32::from(u16::try_from(self.widest).unwrap_or(u16::MAX)) * self.advance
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

    /// Reads what the preview names.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        let workspace = Some(self.workspace());
        let preview = self.preview.clone();
        let have = match self.path() {
            Some(path) if !self.retried => self.held(path, cx),
            _ => Vec::new(),
        };
        let read = self.review.update(cx, |review, cx| {
            review.call_in(
                workspace,
                move |client, workspace| read(client, workspace, preview, have),
                cx,
            )
        });
        self.tasks.push(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _gone = this.update(cx, |doc, cx| match read {
                Ok(content) => doc.take(content, cx),
                Err(error) => doc.receive(Content::Failed(failures::of(&error).into()), cx),
            });
        }));
    }

    /// The sides of `path` whose texts the app holds already, so the
    /// answer leaves them out.
    fn held(&self, path: &RepoPath, cx: &mut Context<'_, Self>) -> Vec<ContentHash> {
        let hashes: Vec<ContentHash> = self
            .review
            .read(cx)
            .shown()
            .changes
            .as_ref()
            .and_then(|list| list.files.iter().find(|file| &file.path == path))
            .map(|file| file.old.into_iter().chain(file.new).collect())
            .unwrap_or_default();
        hashes
            .into_iter()
            .filter(|hash| TextCache::has(*hash, cx))
            .collect()
    }

    /// Takes in what was read: its texts go to the cache, and its sides
    /// come from there.
    fn take(&mut self, read: Read, cx: &mut Context<'_, Self>) {
        let content = match read {
            Read::Diff {
                diff,
                conflict,
                markers,
            } => {
                for side in &diff.texts {
                    TextCache::put(side.hash, Arc::from(side.text.as_str()), cx);
                }
                let mut content = diff_content(diff, conflict, markers);
                let mut gone = false;
                if let Content::Diff { old, new, .. } = &mut content {
                    for side in [old, new] {
                        side.lines = side
                            .meta
                            .hash
                            .and_then(|hash| TextCache::get(hash, cx))
                            .map(Lines::new);
                        gone |=
                            side.lines.is_none() && side.meta.hash.is_some() && !side.meta.binary;
                    }
                }
                if gone && !self.retried {
                    // A text the app said it held left its cache meanwhile.
                    self.retried = true;
                    self.load(cx);
                    return;
                }
                content
            }
            Read::File { answer, root } => {
                let lines = answer
                    .text
                    .as_deref()
                    .map(|text| Lines::new(Arc::from(text)));
                Content::File {
                    answer,
                    lines,
                    root,
                }
            }
        };
        self.receive(content, cx);
    }

    /// Reads a conflict's worktree file with its markers, for File mode.
    fn read_markers(&mut self, hash: ContentHash, cx: &mut Context<'_, Self>) {
        if let Some(text) = TextCache::get(hash, cx) {
            self.markers = Some(Lines::new(text));
            return;
        }
        let workspace = Some(self.workspace());
        let read = self.review.update(cx, |review, cx| {
            review.call_in(
                workspace,
                move |client, workspace| async move {
                    client.read_text(workspace, TextRef::Blob { hash }).await
                },
                cx,
            )
        });
        self.tasks.push(cx.spawn(async move |this, cx| {
            let Ok(answer) = read.await else { return };
            let _gone = this.update(cx, |doc, cx| {
                if let Some(text) = answer.text {
                    let text: Arc<str> = Arc::from(text);
                    TextCache::put(hash, Arc::clone(&text), cx);
                    doc.markers = Some(Lines::new(text));
                    doc.relayout(cx);
                }
            });
        }));
    }

    /// Shows `content`: its colours start, its rows lay out.
    pub(crate) fn receive(&mut self, content: Content, cx: &mut Context<'_, Self>) {
        if let Content::Diff {
            markers: Some(hash),
            ..
        } = &content
        {
            let hash = *hash;
            self.content = content;
            self.read_markers(hash, cx);
        } else {
            self.content = content;
        }
        self.widest = [Side::Old, Side::New]
            .into_iter()
            .filter_map(|side| self.lines(side).map(diff_rows::widest))
            .max()
            .unwrap_or(0)
            .min(crate::model::review::text::MAX_COLUMNS);
        self.colours = [None, None];
        self.words = [HashMap::new(), HashMap::new()];
        self.asked.clear();
        self.colour(cx);
        self.relayout(cx);
        cx.notify();
    }

    /// Colours each side that has a grammar and isn't over the display
    /// cap: from the cache, or on the background executor.
    fn colour(&mut self, cx: &mut Context<'_, Self>) {
        let language = language::of(&self.title());
        for side in [Side::Old, Side::New] {
            let Some((hash, lines)) = self.colourable(side) else {
                continue;
            };
            let key = Key::of(hash, language, cx);
            if !key.worth_it() {
                return;
            }
            if let Some(kept) = HighlightCache::get(&key, cx) {
                self.colours[index(side)] = Some(kept);
                continue;
            }
            let theme = highlight::theme(cx);
            if self.sync {
                let coloured = Arc::new(highlight::highlight(&lines, language, &theme));
                HighlightCache::put(key, Arc::clone(&coloured), cx);
                self.colours[index(side)] = Some(coloured);
                continue;
            }
            let work =
                cx.background_spawn(async move { highlight::highlight(&lines, language, &theme) });
            self.tasks.push(cx.spawn(async move |this, cx| {
                let coloured = Arc::new(work.await);
                let _gone = this.update(cx, |doc, cx| {
                    HighlightCache::put(key, Arc::clone(&coloured), cx);
                    doc.colours[index(side)] = Some(coloured);
                    cx.notify();
                });
            }));
        }
    }

    /// `side`'s content and text, when it may be coloured.
    fn colourable(&self, side: Side) -> Option<(ContentHash, Lines)> {
        match (&self.content, side) {
            (Content::Diff { old, .. }, Side::Old) => coloured_side(old),
            (Content::Diff { new, .. }, Side::New) => coloured_side(new),
            (Content::File { answer, lines, .. }, Side::New) if !answer.truncated => {
                Some((answer.hash, lines.clone()?))
            }
            _ => None,
        }
    }

    /// Lays the rows out again if what they depend on changed: the
    /// toggles, the width, the comments, the composer, the gaps.
    pub(crate) fn relayout(&mut self, cx: &mut Context<'_, Self>) {
        let state = self.review.read(cx);
        let laid = Laid {
            layout: self.layout(state.prefs()),
            revision: state.shown().revision,
            composer: self
                .composer
                .as_ref()
                .map(|composer| (composer.side, composer.line)),
            expanded: self.expanded.clone(),
            loaded: !matches!(self.content, Content::Loading),
            markers: self.markers.is_some(),
        };
        if self.laid.as_ref() == Some(&laid) {
            return;
        }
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
                    return diff_rows::file(lines, layout, &Notes::default());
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
        self.cursor = self.cursor.min(rows.len().saturating_sub(1));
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
        let file_only = matches!(self.preview, Preview::File { .. });
        for (index, view) in review.comments.iter().enumerate() {
            if &view.comment.path != path {
                continue;
            }
            let side = view.comment.anchor.side;
            match view.placement {
                Placement::At { line } if !file_only || side == Side::New => {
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
                Some(line) if !file_only || thread.side == Side::New => {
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

/// A diff side's content and text, when it may be coloured.
fn coloured_side(side: &SideDoc) -> Option<(ContentHash, Lines)> {
    if side.meta.truncated || side.meta.binary {
        return None;
    }
    Some((side.meta.hash?, side.lines.clone()?))
}

/// What a read brought back.
enum Read {
    Diff {
        diff: Box<FileDiff>,
        conflict: Option<ConflictKind>,
        markers: Option<ContentHash>,
    },
    File {
        answer: Box<TextAnswer>,
        root: Option<PathBuf>,
    },
}

/// Reads `preview` in `workspace`, leaving out the texts in `have`.
async fn read(
    client: ensemblr_client::Client,
    workspace: WorkspaceId,
    preview: Preview,
    have: Vec<ContentHash>,
) -> Result<Read, ClientError> {
    match preview {
        Preview::Diff { source, path, .. } => {
            let diff = client.read_file_diff(workspace, source, path, have).await?;
            Ok(Read::Diff {
                diff,
                conflict: None,
                markers: None,
            })
        }
        Preview::Conflict { path, .. } => {
            let conflict = client.read_conflict(workspace, path, have).await?;
            Ok(Read::Diff {
                markers: conflict.worktree,
                conflict: Some(conflict.kind),
                diff: Box::new(conflict.diff),
            })
        }
        Preview::File { file, .. } => {
            let markdown = match &file {
                FileRef::Workspace { path } if language::is_markdown(path.as_str()) => {
                    Some(path.clone())
                }
                _ => None,
            };
            let answer = client.read_text(workspace, TextRef::File { file }).await?;
            let root = match markdown {
                Some(path) => root_of(&client, workspace, &path).await,
                None => None,
            };
            Ok(Read::File { answer, root })
        }
    }
}

/// Where the worktree is on this Machine: the document's own path less
/// its repository path, asked as a path the daemon resolves.
async fn root_of(
    client: &ensemblr_client::Client,
    workspace: WorkspaceId,
    path: &RepoPath,
) -> Option<PathBuf> {
    let file = FileRef::External {
        path: PathBuf::from(path.as_str()),
    };
    let answer = client
        .read_text(workspace, TextRef::File { file })
        .await
        .ok()?;
    let resolved = answer.resolved?;
    let mut root = resolved.as_path();
    for _ in path.as_str().split('/') {
        root = root.parent()?;
    }
    Some(root.to_path_buf())
}

/// `side`'s slot in the per-side arrays.
const fn index(side: Side) -> usize {
    match side {
        Side::Old => 0,
        Side::New => 1,
    }
}

/// A diff's content, its texts not yet taken in.
fn diff_content(
    diff: Box<FileDiff>,
    conflict: Option<ConflictKind>,
    markers: Option<ContentHash>,
) -> Content {
    let (old, new) = (diff.old, diff.new);
    Content::Diff {
        diff,
        old: SideDoc {
            meta: old,
            lines: None,
        },
        new: SideDoc {
            meta: new,
            lines: None,
        },
        conflict,
        markers,
    }
}
