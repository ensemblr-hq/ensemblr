//! Builder C: the review side of the Main window (plan §3.1): the shown
//! Workspace's Changes and Review feeds, its Checks feed while that tab
//! shows and its files feed while All files does, each Workspace's panel
//! tab and source, the code surface's app-wide toggles, the pull request's
//! title and description as the user writes them, and the document the
//! code surface's commands act on.
//!
//! Two seams meet phase 8, which builds the chat tabs and the composer in
//! the same wave, and the orchestrator joins them at the wave-3 merge:
//!
//! - Add to chat: a view asks for it by emitting [`ToChat`] from
//!   [`ReviewState`]; phase 8's composer subscribes and stores each item as
//!   an Attachment (phase 8's `StoreAttachment`). Until then nobody
//!   listens, and C's tests assert the event.
//! - Agent actions go to the chat tab in front, else the last visited of
//!   the same Workspace while it is open: phase 8's tab strip calls
//!   [`ReviewState::set_chat_target`]. With none, `SendAction` opens a new
//!   Session, in the draft tab in front when there is one.
//!
//! A file or a diff opens as a preview tab: [`ReviewState::open`] emits
//! [`Preview`], and phase 8's tab strip hosts C's code surface for it
//! (`ui::review::code_surface::CodeSurface::new`), as phase 12's
//! `open_tab file|diff` will ask. [`KeepPreview`] asks the strip to keep
//! the preview tab as a tab of its own (⌘⇧O).

pub(crate) mod actions;
pub(crate) mod code_doc;
mod draft;
pub(crate) mod follow;
pub(crate) mod highlight;
pub(crate) mod text_cache;
pub(crate) mod worktrees;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ensemblr_client::{ChangeList, ChecksView, ChecksWant, CommitInfo, FileRef, ReviewView};
use ensemblr_core::review::DiffSource;
use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::comment::Document;
use ensemblr_core::worktree::MergeRefusal;
use ensemblr_core::{EnvironmentId, Lifecycle, RepoPath, SessionId, WorkspaceId, WorktreeId};
use gpui::{App, Context, Entity, EventEmitter, Subscription, Task, WeakEntity};

use crate::model::review::PanelTab;
use crate::model::review::changes::Grouping;
use crate::model::review::files::FileTree;
use crate::model::review::want::checks_want;
use crate::model::workspaces::Store;
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use code_doc::CodeDoc;
pub(crate) use draft::PrDraft;

/// Something for the chat in front to attach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ToChat {
    /// Documents the daemon wrote: comment threads, a diff.
    Documents {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The documents, in order.
        documents: Vec<Document>,
    },
    /// Files or folders of the worktree.
    Paths {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The paths, in order.
        paths: Vec<RepoPath>,
    },
}

/// What a preview tab shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Preview {
    /// A file, read-only, perhaps outside the worktree.
    File {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Child worktree it was opened in and is read in; `None` for
        /// the root.
        worktree: Option<WorktreeId>,
        /// The file.
        file: FileRef,
    },
    /// A changed file's diff.
    Diff {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The source.
        source: DiffSource,
        /// The Child worktree it was opened in and is read in; `None` for
        /// the root.
        worktree: Option<WorktreeId>,
        /// The file.
        path: RepoPath,
    },
    /// A conflicted file, ours against theirs.
    Conflict {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The file.
        path: RepoPath,
    },
}

impl Preview {
    /// Its Workspace.
    pub(crate) const fn workspace(&self) -> WorkspaceId {
        match self {
            Self::File { workspace, .. }
            | Self::Diff { workspace, .. }
            | Self::Conflict { workspace, .. } => *workspace,
        }
    }

    /// The Child worktree it is read in; `None` for the root, which a
    /// conflict always is.
    pub(crate) const fn worktree(&self) -> Option<WorktreeId> {
        match self {
            Self::File { worktree, .. } | Self::Diff { worktree, .. } => *worktree,
            Self::Conflict { .. } => None,
        }
    }

    /// The worktree file it shows; none for a file outside the worktree.
    pub(crate) const fn path(&self) -> Option<&RepoPath> {
        match self {
            Self::Diff { path, .. }
            | Self::Conflict { path, .. }
            | Self::File {
                file: FileRef::Workspace { path },
                ..
            } => Some(path),
            Self::File {
                file: FileRef::External { .. },
                ..
            } => None,
        }
    }

    /// Whether a comment's line on `side` here is the one the daemon
    /// anchors it to: the worktree's (New) or All changes' base (Old). A
    /// commit's sides and a conflict's ours and theirs are neither.
    pub(crate) const fn anchors(&self, side: Side) -> bool {
        if self.worktree().is_some() {
            return false;
        }
        match self {
            Self::File {
                file: FileRef::Workspace { .. },
                ..
            }
            | Self::Diff {
                source: DiffSource::Uncommitted,
                ..
            } => matches!(side, Side::New),
            Self::Diff {
                source: DiffSource::AllChanges,
                ..
            } => true,
            _ => false,
        }
    }
}

/// The user asked to keep the preview tab in front as a tab of its own
/// (⌘⇧O): phase 8's tab strip listens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeepPreview;

/// A comment thread, Ensemblr's or GitHub's: what a thread's commands act
/// on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ThreadRef {
    /// One of Ensemblr's.
    Local(ensemblr_core::review::CommentId),
    /// One of GitHub's, by its first comment's link.
    Github(String),
}

/// How one Workspace's panel is set; remembered while the app runs (view
/// state, ADR 0105).
#[derive(Debug, Clone, Default)]
pub(crate) struct PanelView {
    /// The tab that shows.
    pub(crate) tab: PanelTab,
    /// What Changes compares.
    pub(crate) source: DiffSource,
    /// The Child worktree Changes and All files show; `None` is the root. A
    /// child's diff and files are read-only (phase 21, ADR 0248).
    pub(crate) worktree: Option<WorktreeId>,
    /// Flat or by folder.
    pub(crate) grouping: Grouping,
    /// The Agents tab lists the Sessions closed lately too; off, it hides
    /// them.
    pub(crate) show_closed_agents: bool,
    /// The closed folders of the folder layout.
    pub(crate) collapsed: BTreeSet<RepoPath>,
    /// All files' tree.
    pub(crate) tree: FileTree,
    /// The Changes row the keyboard is on.
    pub(crate) cursor: Option<RepoPath>,
}

impl PanelView {
    /// Makes the panel show `worktree`, `None` for the root. The files All
    /// files listed belonged to the one shown before, so the tree starts
    /// again.
    pub(crate) fn show_worktree(&mut self, worktree: Option<WorktreeId>) {
        if self.worktree != worktree {
            self.worktree = worktree;
            self.tree = FileTree::default();
        }
    }
}

/// The code surface's toggles, app-wide (phase 10 Q14).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "five independent toggles, each on or off"
)]
pub(crate) struct Prefs {
    /// Old and new side by side, where the surface is wide enough.
    pub(crate) split: bool,
    /// Long lines wrap.
    pub(crate) wrap: bool,
    /// Tabs, trailing spaces and line ends show.
    pub(crate) hidden: bool,
    /// File mode: the whole file around the changes.
    pub(crate) whole: bool,
    /// A Markdown file shows its source, not its preview.
    pub(crate) source: bool,
}

/// What the feeds last said about the shown Workspace.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    /// The Workspace, while one shows.
    pub(crate) workspace: Option<WorkspaceId>,
    /// Its change list for the source shown, shared: every render of the
    /// Changes tab reads it.
    pub(crate) changes: Option<std::sync::Arc<ChangeList>>,
    /// Its comments and todos.
    pub(crate) review: Box<ReviewView>,
    /// Its Checks tab, while that follows.
    pub(crate) checks: Option<Box<ChecksView>>,
    /// The branch's commits, for the source menu.
    pub(crate) commits: Vec<CommitInfo>,
    /// Bumps on every change, so the views know when to lay out again.
    pub(crate) revision: u64,
    /// Bumps when the comments and todos change, or the Workspace: what
    /// an open document's rows hang on.
    pub(crate) review_revision: u64,
}

/// What the change list feed follows: a source in a worktree, `None` the
/// root.
type Followed = (DiffSource, Option<WorktreeId>);

/// The feeds that run for the shown Workspace.
#[derive(Default)]
struct Follows {
    changes: Option<(Followed, Task<()>)>,
    files: Option<(Option<WorktreeId>, Task<()>)>,
    review: Option<Task<()>>,
    checks: Option<ChecksFollow>,
}

/// The Checks feed's task and the want it opens and reopens with, shared
/// so a change of want reaches a reconnect too.
struct ChecksFollow {
    want: std::sync::Arc<std::sync::Mutex<ChecksWant>>,
    _task: Task<()>,
}

impl ChecksFollow {
    /// The want the feed carries now.
    fn current(&self) -> ChecksWant {
        current_want(&self.want)
    }
}

/// The want held in `shared`; every want when its lock was poisoned.
fn current_want(shared: &std::sync::Mutex<ChecksWant>) -> ChecksWant {
    shared
        .lock()
        .map_or_else(|_| ChecksWant::default(), |want| *want)
}

/// Why the last merge couldn't be prepared, and the command it asks the
/// user to run, if any, for the command chip.
#[derive(Debug, Clone)]
pub(crate) struct MergeFailure {
    /// What went wrong.
    pub(crate) why: gpui::SharedString,
    /// The command to run, such as gh's or glab's sign-in.
    pub(crate) command: Option<gpui::SharedString>,
}

/// The review side of one Main window.
pub(crate) struct ReviewState {
    app: Entity<AppState>,
    /// The Main window's layout. None until `laid_out_by`.
    layout: Option<Entity<Layout>>,
    /// The chat agent actions go to, each Workspace's.
    chats: HashMap<WorkspaceId, SessionId>,
    /// The preview tab in front of the chat, as the tab strip last said.
    front: Option<Preview>,
    /// The line to reveal when this preview has its rows.
    reveal: Option<(Preview, u32)>,
    /// The list a Show command asked to take the keyboard on its next draw.
    list_focus: Option<PanelTab>,
    /// The preview a changed-file step asked to take the keyboard on its next draw.
    diff_focus: Option<Preview>,
    views: HashMap<WorkspaceId, PanelView>,
    shown: Shown,
    follows: Follows,
    /// The Workspace and window state a daemon knows of, and the Environment
    /// it was told to; a new connection starts at none shown and the window
    /// inactive.
    visibility_sent: Option<(Option<WorkspaceId>, bool, EnvironmentId)>,
    prefs: Prefs,
    drafts: HashMap<WorkspaceId, PrDraft>,
    /// The document the code surface's commands act on: the last one
    /// focused.
    active: Option<WeakEntity<CodeDoc>>,
    /// The thread the thread commands act on: the last one pointed at.
    thread: Option<ThreadRef>,
    /// Requests to the daemon still on their way: the panel's action
    /// buttons wait while one runs, so a double click sends one.
    in_flight: u32,
    /// The Workspaces whose pull request Refresh is asking GitHub about.
    refreshing: HashSet<WorkspaceId>,
    /// Why the last merge couldn't be prepared: Checks says it under
    /// Merge… until the next try.
    merge_failure: Option<MergeFailure>,
    /// The last refused merge back of each Child worktree, until it is
    /// asked again (`worktrees`).
    merge_refusals: BTreeMap<WorktreeId, MergeRefusal>,
    subscriptions: Vec<Subscription>,
}

impl EventEmitter<ToChat> for ReviewState {}

impl EventEmitter<Preview> for ReviewState {}

impl EventEmitter<KeepPreview> for ReviewState {}

impl ReviewState {
    /// The review side for `app`'s selection. Observes the app and only
    /// reconciles when needed, so daemon updates don't redraw a code surface
    /// that is scrolling.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let this = cx.weak_entity();
        let subscriptions = vec![App::observe(cx, &app, move |_, cx| {
            if let Some(this) = this.upgrade()
                && this.read(cx).wants_reconcile(cx)
            {
                this.update(cx, Self::reconcile);
            }
        })];
        let own = app.read(cx).environments.own_key();
        let mut state = Self {
            app,
            layout: None,
            chats: HashMap::new(),
            front: None,
            reveal: None,
            list_focus: None,
            diff_focus: None,
            views: HashMap::new(),
            shown: Shown::default(),
            follows: Follows::default(),
            visibility_sent: Some((None, false, own)),
            prefs: Prefs::default(),
            drafts: HashMap::new(),
            active: None,
            thread: None,
            in_flight: 0,
            refreshing: HashSet::new(),
            merge_failure: None,
            merge_refusals: BTreeMap::new(),
            subscriptions,
        };
        state.reconcile(cx);
        state
    }

    /// Why the last merge couldn't be prepared, while Checks shows it.
    pub(crate) const fn merge_failure(&self) -> Option<&MergeFailure> {
        self.merge_failure.as_ref()
    }

    /// Records why a merge couldn't be prepared, or clears it for a new try.
    pub(crate) fn set_merge_failure(
        &mut self,
        why: Option<MergeFailure>,
        cx: &mut Context<'_, Self>,
    ) {
        self.merge_failure = why;
        cx.notify();
    }

    /// Whether a request to the daemon is on its way.
    pub(crate) const fn busy(&self) -> bool {
        self.in_flight > 0
    }

    /// Whether Refresh is asking GitHub about the shown Workspace's pull
    /// request.
    pub(crate) fn refreshing(&self) -> bool {
        self.shown
            .workspace
            .is_some_and(|workspace| self.refreshing.contains(&workspace))
    }

    /// Follows the Main window's `layout`.
    #[must_use]
    pub(crate) fn laid_out_by(
        mut self,
        layout: Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        self.subscriptions
            .push(cx.observe(&layout, |this, _, cx| this.reconcile(cx)));
        self.layout = Some(layout);
        self.reconcile(cx);
        self
    }

    /// Sets `session` as the chat `workspace`'s agent actions go to: phase 8's
    /// tab strip does.
    pub(crate) fn set_chat_target(&mut self, workspace: WorkspaceId, session: SessionId) {
        self.chats.insert(workspace, session);
    }

    /// Records the front `preview`, discards reveals for other tabs, and notifies `cx` on a change.
    pub(crate) fn set_front(&mut self, preview: Option<Preview>, cx: &mut Context<'_, Self>) {
        if self.front != preview {
            if self
                .reveal
                .as_ref()
                .is_some_and(|(target, _)| Some(target) != preview.as_ref())
            {
                self.reveal = None;
            }
            self.front = preview;
            cx.notify();
        }
    }

    /// The preview tab in front of the chat, as the tab strip last said.
    pub(crate) const fn front(&self) -> Option<&Preview> {
        self.front.as_ref()
    }

    /// The file of the preview tab in front, while it is of the shown
    /// Workspace and of the worktree the panel lists: its row in Changes and
    /// All files is the selected one.
    pub(crate) fn front_path(&self) -> Option<&RepoPath> {
        self.front()
            .filter(|front| {
                Some(front.workspace()) == self.shown.workspace
                    && front.worktree() == self.view().worktree
            })
            .and_then(Preview::path)
    }

    /// Opens `preview` in a preview tab and clears a pending line reveal.
    pub(crate) fn open(&mut self, preview: Preview, cx: &mut Context<'_, Self>) {
        self.open_preview(preview, None, cx);
    }

    /// Opens `preview` and requests a one-shot reveal of its `line`.
    pub(crate) fn open_at(&mut self, preview: Preview, line: u32, cx: &mut Context<'_, Self>) {
        self.open_preview(preview, Some(line), cx);
    }

    /// Returns whether `preview` owns the pending reveal.
    pub(super) fn has_reveal(&self, preview: &Preview) -> bool {
        self.reveal
            .as_ref()
            .is_some_and(|(target, _)| target == preview)
    }

    /// Takes the pending line if it belongs to `preview`.
    pub(super) fn take_reveal(&mut self, preview: &Preview) -> Option<u32> {
        if self.has_reveal(preview) {
            self.reveal.take().map(|(_, line)| line)
        } else {
            None
        }
    }

    /// Opens `preview` and replaces the pending reveal with its optional `line`.
    fn open_preview(&mut self, preview: Preview, line: Option<u32>, cx: &mut Context<'_, Self>) {
        self.reveal = line.map(|line| (preview.clone(), line));
        if let Preview::Diff { path, .. } | Preview::Conflict { path, .. } = &preview
            && let Some(view) = self.views.get_mut(&preview.workspace())
            && view.worktree == preview.worktree()
        {
            view.cursor = Some(path.clone());
        }
        self.diff_focus = None;
        cx.emit(preview);
        cx.notify();
    }

    /// Opens `preview` and asks its code surface to take the keyboard when drawn.
    pub(crate) fn open_focused_diff(&mut self, preview: Preview, cx: &mut Context<'_, Self>) {
        self.open(preview.clone(), cx);
        self.diff_focus = Some(preview);
    }

    /// Clears the keyboard request after the code surface takes it.
    pub(crate) fn clear_diff_focus(&mut self) {
        self.diff_focus = None;
    }

    /// Whether the keyboard request names the code surface's `preview`.
    pub(crate) fn wants_diff_focus(&self, preview: &Preview) -> bool {
        self.diff_focus.as_ref() == Some(preview)
    }

    /// The app's state.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// The Workspace the panel shows: the selected one, on the Workspace
    /// view, connected.
    pub(crate) fn shown_workspace(app: &AppState) -> Option<WorkspaceId> {
        (app.connection() == Connection::Ready && app.view() == View::Workspace)
            .then(|| app.target())
            .flatten()
    }

    /// The shown Workspace's data.
    pub(crate) const fn shown(&self) -> &Shown {
        &self.shown
    }

    /// The shown Workspace's panel; its default before it was set. Borrowed:
    /// renders read it, and its tree can hold thousands of entries.
    pub(crate) fn view(&self) -> std::borrow::Cow<'_, PanelView> {
        self.shown
            .workspace
            .and_then(|workspace| self.views.get(&workspace))
            .map_or_else(
                || std::borrow::Cow::Owned(PanelView::default()),
                std::borrow::Cow::Borrowed,
            )
    }

    /// `workspace`'s panel, to change; then the feeds follow it.
    pub(crate) fn update_view(
        &mut self,
        workspace: WorkspaceId,
        change: impl FnOnce(&mut PanelView),
        cx: &mut Context<'_, Self>,
    ) {
        change(self.views.entry(workspace).or_default());
        self.reconcile(cx);
        self.shown.revision += 1;
        cx.notify();
    }

    /// Shows `tab` in the shown Workspace's panel, opening the panel.
    pub(crate) fn show_tab(
        &mut self,
        tab: PanelTab,
        width: gpui::Pixels,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(workspace) = self.shown.workspace else {
            return;
        };
        if let Some(layout) = self.layout.clone().filter(|_| !self.panel_open(cx)) {
            layout.update(cx, |layout, cx| {
                layout.toggle(crate::state::layout::Region::RightPanel, width, cx);
            });
        }
        self.list_focus = None;
        self.update_view(workspace, |view| view.tab = tab, cx);
    }

    /// Shows a file list's `tab` at window `width` and asks it to take the keyboard.
    pub(crate) fn show_list(
        &mut self,
        tab: PanelTab,
        width: gpui::Pixels,
        cx: &mut Context<'_, Self>,
    ) {
        self.show_tab(tab, width, cx);
        self.list_focus = self.shown.workspace.map(|_| tab);
    }

    /// Whether `tab` is the shown list and was asked to take the keyboard.
    pub(crate) fn wants_list_focus(&self, tab: PanelTab) -> bool {
        self.list_focus == Some(tab) && self.view().tab == tab
    }

    /// Clears the keyboard request after the shown list takes it.
    pub(crate) fn clear_list_focus(&mut self) {
        self.list_focus = None;
    }

    /// The code surface's toggles.
    pub(crate) const fn prefs(&self) -> Prefs {
        self.prefs
    }

    /// Changes the code surface's toggles.
    pub(crate) fn set_prefs(
        &mut self,
        change: impl FnOnce(&mut Prefs),
        cx: &mut Context<'_, Self>,
    ) {
        change(&mut self.prefs);
        cx.notify();
    }

    /// The document the code surface's commands act on.
    pub(crate) fn active(&self) -> Option<Entity<CodeDoc>> {
        self.active.as_ref().and_then(WeakEntity::upgrade)
    }

    /// Makes `doc` the one the code surface's commands act on.
    pub(crate) fn set_active(&mut self, doc: &Entity<CodeDoc>) {
        self.active = Some(doc.downgrade());
    }

    /// The thread the thread commands act on.
    pub(crate) const fn thread(&self) -> Option<&ThreadRef> {
        self.thread.as_ref()
    }

    /// Makes `thread` the one the thread commands act on.
    pub(crate) fn set_thread(&mut self, thread: ThreadRef) {
        self.thread = Some(thread);
    }

    /// The layout the panel follows, if it follows one.
    pub(crate) const fn layout(&self) -> Option<&Entity<Layout>> {
        self.layout.as_ref()
    }

    /// Whether the right panel is open in the layout.
    fn panel_open(&self, cx: &App) -> bool {
        self.layout
            .as_ref()
            .is_some_and(|layout| layout.read(cx).saved().open.right_panel)
    }

    /// Whether [`Self::reconcile`] has work, as the app's state in `cx`
    /// stands: the shown Workspace changed or moved to another Environment,
    /// its draft was left on another branch, or a feed it needs isn't
    /// followed.
    fn wants_reconcile(&self, cx: &App) -> bool {
        let workspace = Self::shown_workspace(self.app.read(cx));
        if workspace != self.shown.workspace {
            return true;
        }
        let Some(workspace) = workspace else {
            return false;
        };
        let moved = self.visibility_sent.is_some_and(|(shown, _, env)| {
            shown == Some(workspace) && env != self.app.read(cx).key(workspace).env
        });
        if moved {
            return true;
        }
        if self.draft_left_behind(workspace, cx) || self.picked_worktree_gone(workspace, cx) {
            return true;
        }
        let wants = |view: &PanelView| {
            !self
                .follows
                .changes
                .as_ref()
                .is_some_and(|(followed, _)| *followed == (view.source, view.worktree))
                || self.follows.review.is_none()
                || self
                    .follows
                    .checks
                    .as_ref()
                    .is_none_or(|follow| follow.current() != checks_want(view.tab))
                || self.files_follow_differs(view)
        };
        self.views
            .get(&workspace)
            .map_or_else(|| wants(&PanelView::default()), wants)
    }

    /// Starts and stops the feeds for what shows now: Changes and Review
    /// and Checks while a Workspace shows: the status band shows on every
    /// tab, and in the chat tab strip while the panel is closed. It drops a
    /// pull request draft the shown Workspace left on another branch. `cx`
    /// reads the app's state and runs the feeds.
    fn reconcile(&mut self, cx: &mut Context<'_, Self>) {
        let workspace = Self::shown_workspace(self.app.read(cx));
        if workspace != self.shown.workspace {
            self.follows = Follows::default();
            self.list_focus = None;
            self.diff_focus = None;
            self.merge_failure = None;
            self.shown = Shown {
                workspace,
                revision: self.shown.revision + 1,
                review_revision: self.shown.review_revision + 1,
                ..Shown::default()
            };
            if let Some(workspace) = workspace {
                self.views.entry(workspace).or_default();
            }
            let store = self.app.read(cx).store();
            let kept = |gone: &WorkspaceId| still_kept(store, workspace, *gone);
            self.chats.retain(|id, _| kept(id));
            self.views.retain(|id, _| kept(id));
            self.drafts.retain(|id, _| kept(id));
            cx.notify();
        }
        self.report_visibility(cx);
        let Some(workspace) = workspace else {
            return;
        };
        if self.drop_left_draft(workspace, cx) {
            cx.notify();
        }
        if self.picked_worktree_gone(workspace, cx)
            && let Some(view) = self.views.get_mut(&workspace)
        {
            view.show_worktree(None);
        }
        let (source, worktree, tab) = self
            .views
            .get(&workspace)
            .map_or_else(Default::default, |view| {
                (view.source, view.worktree, view.tab)
            });
        self.follow_changes(workspace, source, worktree, cx);
        self.follow_review(workspace, cx);
        self.follow_checks(workspace, checks_want(tab), cx);
        self.follow_files(workspace, tab == PanelTab::AllFiles, worktree, cx);
    }

    /// Takes in a change list, from the feed or a fixture.
    pub(crate) fn receive_changes(&mut self, list: ChangeList, cx: &mut Context<'_, Self>) {
        // A commit made, amended or dropped meanwhile keeps no count the
        // list shows: the source menu lists again on each list after the
        // first, which `follow_changes` listed for.
        if let (true, Some(workspace)) = (self.shown.changes.is_some(), self.shown.workspace) {
            self.relist_commits(workspace, cx);
        }
        self.shown.changes = Some(std::sync::Arc::new(list));
        self.shown.revision += 1;
        cx.notify();
    }

    /// Takes in the comments and todos.
    pub(crate) fn receive_review(&mut self, review: Box<ReviewView>, cx: &mut Context<'_, Self>) {
        self.shown.review = review;
        self.shown.revision += 1;
        self.shown.review_revision += 1;
        cx.notify();
    }

    /// Takes in the Checks tab, seeding the draft from a pull request it
    /// hasn't seen, as [`Self::seed_draft`] does.
    pub(crate) fn receive_checks(&mut self, checks: Box<ChecksView>, cx: &mut Context<'_, Self>) {
        if let Some(workspace) = self.shown.workspace {
            self.seed_draft(workspace, &checks, cx);
        }
        self.shown.checks = Some(checks);
        self.shown.revision += 1;
        cx.notify();
    }

    /// Takes in the branch's commits.
    pub(crate) fn receive_commits(&mut self, commits: Vec<CommitInfo>, cx: &mut Context<'_, Self>) {
        self.shown.commits = commits;
        cx.notify();
    }

    /// Takes in a page of a directory.
    pub(crate) fn receive_listing(
        &mut self,
        workspace: WorkspaceId,
        listing: ensemblr_client::DirListing,
        offset: u32,
        cx: &mut Context<'_, Self>,
    ) {
        self.views
            .entry(workspace)
            .or_default()
            .tree
            .receive(listing, offset);
        self.shown.revision += 1;
        cx.notify();
    }
}

/// Whether what is kept for `workspace` stays as the shown Workspace
/// changes to `shown`: it is shown, or still live. An archived or removed
/// one never shows again under its id, so its chat, panel and draft go.
fn still_kept(store: &Store, shown: Option<WorkspaceId>, workspace: WorkspaceId) -> bool {
    shown == Some(workspace)
        || store
            .workspace(workspace)
            .is_some_and(|summary| summary.lifecycle == Lifecycle::Live)
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::Lifecycle;

    use ensemblr_client::FileRef;
    use ensemblr_core::RepoPath;
    use ensemblr_core::review::DiffSource;
    use ensemblr_core::review::anchor::Side;

    use gpui::{AppContext as _, TestAppContext};

    use super::{MergeFailure, Preview, ReviewState, still_kept};
    use crate::model::View;
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::{workspace, workspace_id};
    use crate::state::app::Feed;
    use crate::state::fake_daemon::{FakeDaemon, wait_until};

    /// Checks that leaving a preview discards its reveal before a document can consume it.
    #[gpui::test]
    fn changing_the_front_preview_clears_an_unconsumed_reveal(cx: &mut TestAppContext) {
        let app = cx.new(|_| crate::state::app::AppState::offline());
        let review = cx.new(|cx| ReviewState::new(app, cx));
        let preview = Preview::File {
            worktree: None,
            workspace: workspace_id(1),
            file: FileRef::External {
                path: "/example.rs".into(),
            },
        };
        review.update(cx, |review, cx| {
            review.open_at(preview.clone(), 2, cx);
            review.set_front(Some(preview.clone()), cx);
            assert!(review.has_reveal(&preview));
            review.set_front(None, cx);
            assert_eq!(review.take_reveal(&preview), None);
        });
    }

    #[gpui::test]
    fn a_merge_failure_stays_on_the_workspace_it_happened_in(cx: &mut TestAppContext) {
        let app = crate::ui::chat::view::tests::offline(Vec::new(), cx);
        let review = cx.new(|cx| ReviewState::new(app.clone(), cx));
        review.update(cx, |review, cx| {
            let why = MergeFailure {
                why: "not signed in".into(),
                command: None,
            };
            review.set_merge_failure(Some(why), cx);
        });
        let dialog = cx.new(|cx| crate::ui::review::dialogs::MergeDialog::new(review.clone(), cx));
        app.update(cx, |app, cx| app.select(workspace_id(2), cx));
        cx.run_until_parked();

        assert!(review.read_with(cx, |review, _| review.merge_failure().is_none()));
        assert!(matches!(
            dialog.read_with(cx, |dialog, _| format!("{:?}", dialog.step())),
            step if step.starts_with("Failed")
        ));
    }

    /// Checks that switching to the Board before this Machine's daemon has a
    /// client still tells the Environment left behind, and that coming back
    /// tells it again.
    #[gpui::test]
    fn an_environment_left_behind_is_told_without_an_own_client(cx: &mut TestAppContext) {
        let remote = crate::state::app::tests::remote(cx);
        let _review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
        let told = |none: bool| {
            remote
                .other
                .requests("review")
                .iter()
                .map(ToString::to_string)
                .filter(|request| request.contains("app_visibility"))
                .filter(|request| request.contains("\"workspace\":null") == none)
                .count()
        };
        remote
            .app
            .update(cx, |app, cx| app.select(workspace_id(2), cx));
        wait_until(cx, |_| told(false) == 1);

        remote.app.update(cx, |app, cx| {
            app.drop_own_client();
            app.show(View::Board, cx);
        });
        wait_until(cx, |_| told(true) == 1);

        remote
            .app
            .update(cx, |app, cx| app.show(View::Workspace, cx));
        wait_until(cx, |_| told(false) == 2);
    }

    /// Checks that a shown Workspace whose live row reaches this Machine
    /// before the source archives it is hidden there and shown here.
    #[gpui::test]
    fn a_workspace_moved_under_the_same_id_moves_the_visibility_hint(cx: &mut TestAppContext) {
        let remote = crate::state::app::tests::remote(cx);
        let _review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
        let shown = serde_json::json!(workspace_id(2)).to_string();
        let told = |daemon: &FakeDaemon, what: &str| {
            daemon
                .requests("review")
                .iter()
                .map(ToString::to_string)
                .filter(|request| request.contains("app_visibility"))
                .filter(|request| request.contains(&format!("\"workspace\":{what}")))
                .count()
        };
        wait_until(cx, |cx| {
            remote.app.read_with(cx, |app, _| {
                app.environments
                    .own
                    .store
                    .workspace(workspace_id(1))
                    .is_some()
            })
        });
        remote
            .app
            .update(cx, |app, cx| app.select(workspace_id(2), cx));
        wait_until(cx, |_| told(&remote.other, &shown) == 1);

        remote.app.update(cx, |app, cx| {
            let moved = workspace(2, 1, "moved");
            app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(moved)));
            cx.notify();
        });
        wait_until(cx, |_| {
            told(&remote.other, "null") == 1 && told(&remote.own, &shown) == 1
        });
    }

    #[test]
    fn review_state_is_kept_only_for_live_or_shown_workspaces() {
        let mut store = Store::default();
        store
            .workspaces
            .insert(workspace_id(1), workspace(1, 1, "live"));
        let mut archived = workspace(2, 1, "archived");
        archived.lifecycle = Lifecycle::Archived;
        store.workspaces.insert(workspace_id(2), archived);
        store
            .workspaces
            .insert(workspace_id(3), workspace(3, 1, "removed"));
        let _ = store.apply(WorkspacesEvent::WorkspaceRemoved(workspace_id(3)));

        assert!(still_kept(&store, None, workspace_id(1)));
        assert!(!still_kept(&store, None, workspace_id(2)));
        assert!(!still_kept(&store, None, workspace_id(3)));
        assert!(still_kept(&store, Some(workspace_id(3)), workspace_id(3)));
    }

    #[test]
    fn comments_go_only_on_the_sides_the_daemon_anchors_to() {
        let (workspace, path) = (workspace_id(1), RepoPath::parse("x.rs").unwrap());
        let diff = |source| Preview::Diff {
            worktree: None,
            workspace,
            source,
            path: path.clone(),
        };
        let all = diff(DiffSource::AllChanges);
        assert!(all.anchors(Side::Old) && all.anchors(Side::New));
        let uncommitted = diff(DiffSource::Uncommitted);
        assert!(!uncommitted.anchors(Side::Old) && uncommitted.anchors(Side::New));
        let commit = diff(DiffSource::Commit {
            commit: ensemblr_core::review::CommitId::from_bytes([1; 20]),
        });
        assert!(!commit.anchors(Side::Old) && !commit.anchors(Side::New));
        let conflict = Preview::Conflict {
            workspace,
            path: path.clone(),
        };
        assert!(!conflict.anchors(Side::New));
        let file = Preview::File {
            worktree: None,
            workspace,
            file: FileRef::Workspace { path },
        };
        assert!(file.anchors(Side::New) && !file.anchors(Side::Old));
    }
}
