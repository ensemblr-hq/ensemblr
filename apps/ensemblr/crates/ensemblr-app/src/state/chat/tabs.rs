//! One Workspace's chat tabs as GPUI state (phase 8, Builder C): the
//! strip's tabs from the summaries and `AppState`'s `ChatTabs`, the open
//! tab, and its [`SessionTimeline`] and composer, made when it opens and
//! dropped when another does (a tab that isn't on screen holds no rows);
//! opening a Session from a draft tab's first message, closing, renaming,
//! moving and marking read through the client.
//!
//! `AppState`'s `ChatTabs` says which tab is open: the model follows it, so
//! a notification's click or a draft tab's first message (which writes the
//! Session's tab there) opens the right tab wherever it came from. A
//! Workspace always has a tab: closing the last opens a draft tab.
//!
//! After the chat tabs come its preview tabs (phase 10): files and diffs
//! review opened, one of them in front of the chat tab while it shows.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};

use ensemblr_client::{SessionSummary, WorkspacesEvent};
use ensemblr_core::{SessionId, WorkspaceId};
use gpui::{AppContext as _, Context, Entity, EventEmitter, SharedString, Subscription};

use crate::model::chat::previews::Previews;
use crate::model::chat::{TabKey, closed, tabs};
use crate::state::app::{AppState, Feed};
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::{Recorded, SessionTimeline};
use crate::state::review::Preview;
use crate::strings::chat::tabs as words;
use crate::strings::failures;

/// Numbers draft tabs, once for the app's run.
static NEXT_DRAFT: AtomicU32 = AtomicU32::new(1);

/// A new draft tab's number: phase 14 seeds a Workspace's first draft
/// before its tabs open.
pub(crate) fn next_draft() -> u32 {
    NEXT_DRAFT.fetch_add(1, Ordering::Relaxed)
}

/// What the tabs tell the window they show in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TabsEvent {
    /// A sentence for a toast: what closing a tab dropped.
    Told(SharedString),
    /// A refusal, for a toast that says it failed.
    Failed(SharedString),
}

/// One Workspace's tabs.
pub(crate) struct TabsModel {
    workspace: WorkspaceId,
    app: Entity<AppState>,
    /// The open tab and what it holds.
    open: Option<Open>,
    /// The order last followed, for the neighbour of a tab that went.
    order: Vec<TabKey>,
    /// The window it shows in is the one the user is in.
    focused: bool,
    /// Its Workspace isn't the one on screen: nothing opens until it is.
    suspended: bool,
    /// Sessions the daemon was asked to mark read, until it answers.
    reading: HashSet<SessionId>,
    /// The preview tabs, and the one in front of the chat tab.
    previews: Previews,
    _subscriptions: Vec<Subscription>,
}

/// The open tab.
struct Open {
    key: TabKey,
    /// A Session tab's timeline; a draft tab's shows its first prompt on
    /// its way, until the tab becomes its Session's.
    timeline: Option<Entity<SessionTimeline>>,
    composer: Entity<ComposerState>,
    /// The timeline's recorded prompts, whose echoes `AppState` lets go.
    _recorded: Option<Subscription>,
}

impl EventEmitter<TabsEvent> for TabsModel {}

impl TabsModel {
    /// The tabs of `workspace`, from `app`'s summaries and chat tabs.
    pub(crate) fn new(
        workspace: WorkspaceId,
        app: Entity<AppState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![cx.observe(&app, |this, _, cx| this.follow(cx))];
        let mut this = Self {
            workspace,
            app,
            open: None,
            order: Vec::new(),
            focused: false,
            suspended: false,
            reading: HashSet::new(),
            previews: Previews::default(),
            _subscriptions: subscriptions,
        };
        this.follow(cx);
        this
    }

    /// Its Workspace.
    pub(crate) const fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    /// Its tabs in the strip's order, as last followed.
    pub(crate) fn order(&self) -> &[TabKey] {
        &self.order
    }

    /// The open tab.
    pub(crate) fn active(&self) -> Option<TabKey> {
        self.open.as_ref().map(|open| open.key)
    }

    /// The open tab's timeline, while it has a Session.
    pub(crate) fn timeline(&self) -> Option<&Entity<SessionTimeline>> {
        self.open.as_ref().and_then(|open| open.timeline.as_ref())
    }

    /// The open tab's composer.
    pub(crate) fn composer(&self) -> Option<&Entity<ComposerState>> {
        self.open.as_ref().map(|open| &open.composer)
    }

    /// Brings `key`'s tab to the front: its timeline and composer, the open
    /// one's going, in front of any preview tab.
    pub(crate) fn activate(&mut self, key: TabKey, cx: &mut Context<'_, Self>) {
        if self.previews.hide() {
            cx.notify();
        }
        self.select(key, cx);
    }

    /// Opens `key`'s tab: its timeline and composer, the open one's going.
    fn select(&mut self, key: TabKey, cx: &mut Context<'_, Self>) {
        let workspace = self.workspace;
        self.app.update(cx, |app, cx| {
            let tabs = app.chat_mut().workspaces.entry(workspace).or_default();
            if tabs.active != Some(key) {
                tabs.active = Some(key);
                cx.notify();
            }
        });
        if self.active() != Some(key) && !self.suspended {
            self.open_tab(key, cx);
        }
    }

    /// The preview tabs.
    pub(crate) const fn previews(&self) -> &Previews {
        &self.previews
    }

    /// Brings `preview` to the front in a preview tab.
    pub(crate) fn open_preview(&mut self, preview: Preview, cx: &mut Context<'_, Self>) {
        self.previews.open(preview);
        cx.notify();
    }

    /// Keeps the preview tab in front as a tab of its own (⌘⇧O).
    pub(crate) fn keep_preview(&mut self, cx: &mut Context<'_, Self>) {
        if self.previews.keep() {
            cx.notify();
        }
    }

    /// Brings the `at`th preview tab to the front.
    pub(crate) fn show_preview(&mut self, at: usize, cx: &mut Context<'_, Self>) {
        self.previews.show(at);
        cx.notify();
    }

    /// Closes the tab in front: a preview tab while one is, else the chat's.
    pub(crate) fn close_front(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(at) = self.previews.shown() {
            self.close_preview(at, cx);
        } else if let Some(active) = self.active() {
            self.close(active, cx);
        }
    }

    /// Closes the `at`th preview tab.
    pub(crate) fn close_preview(&mut self, at: usize, cx: &mut Context<'_, Self>) {
        self.previews.close(at);
        cx.notify();
    }

    /// Opens a new draft tab: it has no Session until its first message.
    pub(crate) fn new_tab(&mut self, cx: &mut Context<'_, Self>) {
        let number = next_draft();
        let workspace = self.workspace;
        self.app.update(cx, |app, _| {
            let tabs = app.chat_mut().workspaces.entry(workspace).or_default();
            tabs.drafts.push(number);
        });
        self.order.push(TabKey::Draft(number));
        self.activate(TabKey::Draft(number), cx);
    }

    /// What closing `key`'s tab would lose: a running turn, its queue, or
    /// text not sent.
    pub(crate) fn close_loss(&self, key: TabKey, cx: &gpui::App) -> Option<tabs::CloseLoss> {
        let app = self.app.read(cx);
        let session = match key {
            TabKey::Session(session) => app.store().sessions.get(&session),
            TabKey::Draft(_) => None,
        };
        let text = app
            .chat()
            .drafts
            .get(&key)
            .map_or("", |draft| draft.message.text.as_str());
        tabs::close_loss(
            session.map(|summary| &summary.state),
            session.map_or(0, |summary| summary.queued),
            text,
        )
    }

    /// The tab `close_front` would close, when it is a chat tab and not a
    /// preview.
    pub(crate) fn front_chat_tab(&self) -> Option<TabKey> {
        self.previews
            .shown()
            .is_none()
            .then(|| self.active())
            .flatten()
    }

    /// Closes `key`'s tab at once: it goes, the tab after it opens (a new
    /// draft tab when it was the last), all in one update; then a
    /// Session's is closed in the daemon, its queue going, and comes back
    /// if the daemon refuses.
    pub(crate) fn close(&mut self, key: TabKey, cx: &mut Context<'_, Self>) {
        let next = tabs::after_close(&self.order, key);
        self.order.retain(|tab| *tab != key);
        let workspace = self.workspace;
        self.app.update(cx, |app, _| {
            let chat = app.chat_mut();
            chat.drafts.remove(&key);
            chat.echoes.remove(&key);
            match key {
                TabKey::Session(session) => chat.closing(workspace, session),
                TabKey::Draft(number) => {
                    if let Some(tabs) = chat.workspaces.get_mut(&workspace) {
                        tabs.drafts.retain(|draft| *draft != number);
                        tabs.opening.retain(|opening| opening.draft != number);
                    }
                }
            }
        });
        if self.active() == Some(key) {
            match next {
                Some(next) => self.activate(next, cx),
                None => self.new_tab(cx),
            }
        }
        if let TabKey::Session(session) = key {
            self.close_session(session, cx);
        }
        cx.notify();
    }

    /// Asks the daemon to close `session`, whose tab already went, and
    /// says how many queued messages went with it; a refusal brings the
    /// tab back, in front, and says why.
    fn close_session(&mut self, session: SessionId, cx: &mut Context<'_, Self>) {
        let summary = self.app.read(cx).store().sessions.get(&session).cloned();
        let Some(closing) = self.client_work(cx, move |client| async move {
            client.close_session(session).await
        }) else {
            let offline = failures::of(&ensemblr_client::ClientError::Disconnected);
            self.refused_close(session, offline, cx);
            return;
        };
        cx.spawn(async move |this, cx| {
            let closed = closing.await;
            this.update(cx, |this, cx| match closed {
                Ok(dropped) => {
                    if let Some(summary) = summary {
                        this.changed(
                            SessionSummary {
                                state: ensemblr_client::SessionState::Closed,
                                // The daemon's own time follows in its summary.
                                closed_at: i64::try_from(ensemblr_ui::clock::now_ms(cx)).ok(),
                                ..summary
                            },
                            cx,
                        );
                    }
                    let workspace = this.workspace;
                    this.app
                        .update(cx, |app, _| app.chat_mut().closed(workspace, session));
                    if dropped > 0 {
                        cx.emit(TabsEvent::Told(words::dropped(dropped).into()));
                    }
                }
                Err(error) => this.refused_close(session, failures::of(&error), cx),
            })
        })
        .detach();
    }

    /// The daemon refused to close `session`: its tab comes back where it
    /// was, in front, and `why` is told.
    fn refused_close(&mut self, session: SessionId, why: String, cx: &mut Context<'_, Self>) {
        let workspace = self.workspace;
        self.app.update(cx, |app, cx| {
            app.chat_mut().closed(workspace, session);
            cx.notify();
        });
        self.activate(TabKey::Session(session), cx);
        cx.emit(TabsEvent::Failed(why.into()));
    }

    /// The Workspace's closed tabs, newest first (the Closed tabs list).
    pub(crate) fn closed_tabs(&self, cx: &gpui::App) -> Vec<closed::ClosedTab> {
        let app = self.app.read(cx);
        closed::closed(app.store(), app.chat(), self.workspace)
    }

    /// Reopen Closed Tab (⌘⇧T): the newest closed tab comes back.
    pub(crate) fn reopen_last(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(newest) = self.closed_tabs(cx).first() {
            self.reopen(newest.session, cx);
        }
    }

    /// Reopens closed `session` in a tab, last, and brings it to the
    /// front once the daemon answers; a refusal is told.
    pub(crate) fn reopen(&mut self, session: SessionId, cx: &mut Context<'_, Self>) {
        let Some(reopening) = self.client_work(cx, move |client| async move {
            client.reopen_session(session).await
        }) else {
            let offline = failures::of(&ensemblr_client::ClientError::Disconnected);
            cx.emit(TabsEvent::Failed(offline.into()));
            return;
        };
        cx.spawn(async move |this, cx| {
            let answer = reopening.await;
            this.update(cx, |this, cx| match answer {
                Ok(summary) => {
                    this.changed(summary, cx);
                    this.activate(TabKey::Session(session), cx);
                }
                Err(error) => cx.emit(TabsEvent::Failed(failures::of(&error).into())),
            })
        })
        .detach();
    }

    /// Names `session`'s tab.
    pub(crate) fn rename(&self, session: SessionId, name: &str, cx: &mut Context<'_, Self>) {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return;
        }
        self.session_work(cx, move |client| async move {
            client.rename_session(session, name).await
        });
    }

    /// Moves `session`'s tab before `before`'s, or last.
    pub(crate) fn move_tab(
        &self,
        session: SessionId,
        before: Option<SessionId>,
        cx: &mut Context<'_, Self>,
    ) {
        if before == Some(session) {
            return;
        }
        self.session_work(cx, move |client| async move {
            client.move_session(session, before).await
        });
    }

    /// Opens the tab ⌘`n` names: 1 to 8 by place, 9 the last.
    pub(crate) fn go_to(&mut self, n: u8, cx: &mut Context<'_, Self>) {
        if let Some(key) = tabs::go_to(&self.order, n) {
            self.activate(key, cx);
        }
    }

    /// Opens the next tab, or the previous, round the ends.
    pub(crate) fn step(&mut self, forward: bool, cx: &mut Context<'_, Self>) {
        if let Some(key) = tabs::step(&self.order, self.active(), forward) {
            self.activate(key, cx);
        }
    }

    /// The window it shows in became the one the user is in, or stopped
    /// being it.
    pub(crate) fn set_focused(&mut self, focused: bool, cx: &mut Context<'_, Self>) {
        if self.focused != focused {
            self.focused = focused;
            self.clear_unread(cx);
        }
    }

    /// Its Workspace went off screen: its open timeline unsubscribes and
    /// drops its parsed text, keeping its window and heights.
    pub(crate) fn suspend(&mut self, cx: &mut Context<'_, Self>) {
        if self.suspended {
            return;
        }
        self.suspended = true;
        if let Some(timeline) = self.timeline().cloned() {
            timeline.update(cx, SessionTimeline::suspend);
        }
    }

    /// Its Workspace is on screen again.
    pub(crate) fn resume(&mut self, cx: &mut Context<'_, Self>) {
        if !self.suspended {
            return;
        }
        self.suspended = false;
        let app = self.app.read(cx);
        let connected = app.client().cloned().zip(app.io().cloned());
        // A draft tab's timeline follows nothing: it shows its echoes.
        let following = matches!(self.active(), Some(TabKey::Session(_)));
        if let (Some(timeline), Some((client, io)), true) =
            (self.timeline().cloned(), connected, following)
        {
            timeline.update(cx, |timeline, cx| timeline.resume(client, &io, cx));
        }
        self.follow(cx);
    }

    /// Follows the summaries and `AppState`'s chat tabs: a tab always, the
    /// one it says is open, its unread cleared while the user sees it.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let (order, remembered) = {
            let app = self.app.read(cx);
            let order = tabs::order(app.store(), app.chat(), self.workspace);
            let remembered = app
                .chat()
                .workspaces
                .get(&self.workspace)
                .and_then(|tabs| tabs.active);
            (order, remembered)
        };
        if order.is_empty() {
            self.order.clear();
            self.new_tab(cx);
            return;
        }
        let current = self.active();
        let wanted = remembered
            .filter(|key| order.contains(key))
            .or(current.filter(|key| order.contains(key)))
            .or_else(|| current.and_then(|gone| tabs::after_close(&self.order, gone)))
            .filter(|key| order.contains(key))
            .or_else(|| order.first().copied());
        let changed = order != self.order;
        self.order = order;
        if let Some(wanted) = wanted
            && (current != Some(wanted) || remembered != Some(wanted))
        {
            self.select(wanted, cx);
        } else if changed {
            cx.notify();
        }
        self.clear_unread(cx);
        self.take_back(cx);
        self.show_echoes(cx);
    }

    /// Hands the open tab's composer a message refused while another
    /// composer held it.
    fn take_back(&self, cx: &mut Context<'_, Self>) {
        let Some(open) = self.open.as_ref().filter(|_| !self.suspended) else {
            return;
        };
        let key = open.key;
        let given = self
            .app
            .update(cx, |app, _| app.chat_mut().given_back.remove(&key));
        if let Some((message, why)) = given {
            open.composer
                .update(cx, |composer, cx| composer.take_back(message, why, cx));
        }
    }

    /// Opens `key`'s timeline and composer, dropping the open tab's.
    fn open_tab(&mut self, key: TabKey, cx: &mut Context<'_, Self>) {
        let timeline = match key {
            TabKey::Session(session) => self.new_timeline(session, cx),
            TabKey::Draft(_) => None,
        };
        let (app, workspace) = (self.app.clone(), self.workspace);
        let composer = cx.new(|cx| ComposerState::new(app, workspace, key, timeline.clone(), cx));
        let recorded = timeline
            .as_ref()
            .map(|timeline| self.retire_recorded(timeline, cx));
        self.open = Some(Open {
            key,
            timeline,
            composer,
            _recorded: recorded,
        });
        self.show_echoes(cx);
        self.clear_unread(cx);
        cx.notify();
    }

    /// Hands the open tab's timeline its prompts sent and not yet
    /// recorded; a draft tab with one gets a timeline of its own to show
    /// it, the moment Send is pressed.
    fn show_echoes(&mut self, cx: &mut Context<'_, Self>) {
        let Some((key, shown)) = self
            .open
            .as_ref()
            .filter(|_| !self.suspended)
            .map(|open| (open.key, open.timeline.clone()))
        else {
            return;
        };
        let echoes = self.app.read(cx).chat().echoes_of(key).to_vec();
        let timeline = match (shown, key) {
            // Its prompt taken back to edit: the draft's heading again.
            (Some(_), TabKey::Draft(_)) if echoes.is_empty() => {
                self.swap_timeline(None, cx);
                return;
            }
            (Some(timeline), _) => timeline,
            (None, TabKey::Draft(draft)) if !echoes.is_empty() => {
                let session = self.opening_of(draft, cx);
                let timeline = cx.new(|cx| SessionTimeline::echoes_only(session, cx));
                let recorded = self.retire_recorded(&timeline, cx);
                self.swap_timeline(Some((timeline.clone(), recorded)), cx);
                timeline
            }
            (None, _) => return,
        };
        timeline.update(cx, |timeline, cx| timeline.set_echoes(&echoes, cx));
    }

    /// Gives the open tab `timeline` and its subscription, or none.
    fn swap_timeline(
        &mut self,
        timeline: Option<(Entity<SessionTimeline>, Subscription)>,
        cx: &mut Context<'_, Self>,
    ) {
        let (timeline, recorded) = timeline.unzip();
        self.open = self.open.take().map(|open| Open {
            timeline,
            _recorded: recorded,
            ..open
        });
        cx.notify();
    }

    /// The Session draft tab `draft`'s first prompt opens, or none yet.
    fn opening_of(&self, draft: u32, cx: &gpui::App) -> SessionId {
        self.app
            .read(cx)
            .chat()
            .workspaces
            .get(&self.workspace)
            .and_then(|tabs| tabs.opening.iter().find(|opening| opening.draft == draft))
            .map_or_else(
                || SessionId::from_uuid(uuid::Uuid::nil()),
                |opening| opening.session,
            )
    }

    /// Lets `AppState` go of the echoes `timeline` saw recorded.
    fn retire_recorded(
        &self,
        timeline: &Entity<SessionTimeline>,
        cx: &mut Context<'_, Self>,
    ) -> Subscription {
        let app = self.app.clone();
        cx.subscribe(timeline, move |_, _, Recorded(ids), cx| {
            app.update(cx, |app, cx| {
                if app.chat_mut().retire(ids) {
                    cx.notify();
                }
            });
        })
    }

    /// A timeline following `session`, while connected.
    fn new_timeline(
        &self,
        session: SessionId,
        cx: &mut Context<'_, Self>,
    ) -> Option<Entity<SessionTimeline>> {
        let app = self.app.read(cx);
        let (client, io) = (app.client()?.clone(), app.io()?.clone());
        let tool_calls = app.chat().preferences.tool_calls;
        let known = app.store().sessions.get(&session).cloned();
        Some(cx.new(|cx| SessionTimeline::new(session, known, client, &io, tool_calls, cx)))
    }

    /// Tells the daemon the user read the open tab's Session, while its
    /// window is the one the user is in and it has something unread.
    fn clear_unread(&mut self, cx: &mut Context<'_, Self>) {
        let Some(TabKey::Session(session)) = self.active() else {
            return;
        };
        let unread = self
            .app
            .read(cx)
            .store()
            .sessions
            .get(&session)
            .is_some_and(|summary| summary.unread > 0);
        if !self.focused || self.suspended || !unread || !self.reading.insert(session) {
            return;
        }
        let Some(marking) =
            self.client_work(
                cx,
                move |client| async move { client.mark_read(session).await },
            )
        else {
            self.reading.remove(&session);
            return;
        };
        cx.spawn(async move |this, cx| {
            let marked = marking.await;
            this.update(cx, |this, _| {
                this.reading.remove(&session);
                if let Err(error) = marked {
                    tracing::warn!(%error, "couldn't mark a Session read");
                }
            })
        })
        .detach();
    }

    /// Runs `work` on the client, on the I/O runtime; `None` offline.
    fn client_work<W, F, T>(
        &self,
        cx: &mut Context<'_, Self>,
        work: W,
    ) -> Option<impl Future<Output = Result<T, ensemblr_client::ClientError>> + use<W, F, T>>
    where
        W: FnOnce(ensemblr_client::Client) -> F + 'static,
        F: Future<Output = Result<T, ensemblr_client::ClientError>> + Send + 'static,
        T: Send + 'static,
    {
        let app = self.app.read(cx);
        let (client, io) = (app.client()?.clone(), app.io()?);
        let running = io.run(work(client));
        Some(async move {
            running
                .await
                .unwrap_or(Err(ensemblr_client::ClientError::Disconnected))
        })
    }

    /// Runs `work`, whose answer is a Session's summary: it goes into the
    /// summaries at once, or the refusal is told.
    fn session_work<W, F>(&self, cx: &mut Context<'_, Self>, work: W)
    where
        W: FnOnce(ensemblr_client::Client) -> F + 'static,
        F: Future<Output = Result<SessionSummary, ensemblr_client::ClientError>> + Send + 'static,
    {
        let Some(working) = self.client_work(cx, work) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let answer = working.await;
            this.update(cx, |this, cx| match answer {
                Ok(summary) => this.changed(summary, cx),
                Err(error) => cx.emit(TabsEvent::Failed(failures::of(&error).into())),
            })
        })
        .detach();
    }

    /// `summary` goes into the summaries, as the subscription would bring
    /// it.
    fn changed(&self, summary: SessionSummary, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |app, cx| {
            app.receive(
                Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])),
                cx,
            );
        });
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl TabsModel {
    /// Shows `timeline` as the open tab's, with a composer of its own: the
    /// snapshots' and view tests' way to show rows without a daemon.
    pub(crate) fn show_timeline(
        &mut self,
        timeline: Entity<SessionTimeline>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(open) = self.open.as_mut() else {
            return;
        };
        let (app, workspace, key) = (self.app.clone(), self.workspace, open.key);
        let shown = timeline.clone();
        open.composer = cx.new(|cx| ComposerState::new(app, workspace, key, Some(shown), cx));
        open.timeline = Some(timeline);
        self.show_echoes(cx);
        cx.notify();
    }
}
