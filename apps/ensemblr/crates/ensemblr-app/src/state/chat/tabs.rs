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
//!
//! A sub-agent's tab has no composer (`model::chat::sub_agent`): none is
//! made for it, so nothing can send to it, until the user promotes it and
//! its summary comes back at depth 0. Its tab follows its root's, and it
//! doesn't close while it works (`closing`).

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};

use ensemblr_client::{SessionSummary, WorkspacesEvent};
use ensemblr_core::{SessionId, WorkspaceId};
use gpui::{AppContext as _, Context, Entity, EventEmitter, SharedString, Subscription};

use crate::model::chat::previews::Previews;
use crate::model::chat::sub_agent::shows_composer;
use crate::model::chat::{TabKey, tabs};
use crate::state::app::{AppState, Feed};
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::{Recorded, SessionTimeline};
use crate::state::config::ConfigModel;
use crate::state::prefs::Prefs;
use crate::state::review::Preview;
use crate::strings::failures;

mod closing;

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
    /// Sub-agents the daemon was asked to promote, until it answers.
    promoting: HashSet<SessionId>,
    /// The models' catalogue, followed once a sub-agent's tab opened: its
    /// strip names the model as the catalogue does.
    catalogue: Option<Subscription>,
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
    /// Its composer; none on a sub-agent's tab.
    composer: Option<Entity<ComposerState>>,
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
            promoting: HashSet::new(),
            catalogue: None,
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

    /// The open tab's composer; none on a sub-agent's tab.
    pub(crate) fn composer(&self) -> Option<&Entity<ComposerState>> {
        self.open.as_ref().and_then(|open| open.composer.as_ref())
    }

    /// Whether the daemon was asked to promote `session` and hasn't
    /// answered yet.
    pub(crate) fn is_promoting(&self, session: SessionId) -> bool {
        self.promoting.contains(&session)
    }

    /// Promotes the sub-agent `session` to an Orchestrator: its summary
    /// comes back at depth 0 and its tab gets a composer; a refusal is
    /// told.
    pub(crate) fn promote(&mut self, session: SessionId, cx: &mut Context<'_, Self>) {
        if self.promoting.contains(&session) {
            return;
        }
        let Some(working) = self.client_work(cx, move |client| async move {
            client.promote_session(session).await
        }) else {
            return;
        };
        self.promoting.insert(session);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = working.await;
            this.update(cx, |this, cx| {
                this.promoting.remove(&session);
                match answer {
                    Ok(summary) => this.changed(summary, cx),
                    Err(error) => cx.emit(TabsEvent::Failed(failures::of(&error).into())),
                }
                cx.notify();
            })
        })
        .detach();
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

    /// The tab `close_front` would close, when it is a chat tab and not a
    /// preview.
    pub(crate) fn front_chat_tab(&self) -> Option<TabKey> {
        self.previews
            .shown()
            .is_none()
            .then(|| self.active())
            .flatten()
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
        let (order, remembered, arrived) = {
            let app = self.app.read(cx);
            let order = tabs::order(app.store(), app.chat(), self.workspace);
            let mine = app.chat().workspaces.get(&self.workspace);
            let remembered = mine.and_then(|tabs| tabs.active);
            let arrived = mine
                .and_then(|tabs| tabs.focus_when_open)
                .map(TabKey::Session)
                .filter(|key| order.contains(key));
            (order, arrived.or(remembered), arrived.is_some())
        };
        if arrived {
            let workspace = self.workspace;
            self.app.update(cx, |app, _| {
                if let Some(tabs) = app.chat_mut().workspaces.get_mut(&workspace) {
                    tabs.focus_when_open = None;
                }
            });
        }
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
        self.follow_depth(cx);
        self.clear_unread(cx);
        self.take_back(cx);
        self.show_echoes(cx);
    }

    /// Gives the open tab a composer once its Session takes messages (a
    /// sub-agent promoted), and takes it away while it doesn't.
    fn follow_depth(&mut self, cx: &mut Context<'_, Self>) {
        let Some(open) = self.open.as_ref() else {
            return;
        };
        let (key, timeline, has) = (open.key, open.timeline.clone(), open.composer.is_some());
        let wanted = shows_composer(key, self.app.read(cx).store());
        if !wanted {
            self.follow_catalogue(cx);
        }
        if wanted == has {
            return;
        }
        let composer = wanted.then(|| self.new_composer(key, timeline, cx));
        if let Some(open) = self.open.as_mut() {
            open.composer = composer;
        }
        cx.notify();
    }

    /// Asks for the models' catalogue, once, and draws again when it
    /// arrives: a sub-agent's strip names its model from it.
    fn follow_catalogue(&mut self, cx: &mut Context<'_, Self>) {
        if self.catalogue.is_some() {
            return;
        }
        let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) else {
            return;
        };
        self.catalogue = Some(cx.observe(&config, |_, _, cx| cx.notify()));
        config.update(cx, ConfigModel::load_catalogue);
    }

    /// A composer for `key`'s tab, with `timeline`.
    fn new_composer(
        &self,
        key: TabKey,
        timeline: Option<Entity<SessionTimeline>>,
        cx: &mut Context<'_, Self>,
    ) -> Entity<ComposerState> {
        let (app, workspace) = (self.app.clone(), self.workspace);
        cx.new(|cx| ComposerState::new(app, workspace, key, timeline, cx))
    }

    /// Hands the open tab's composer a message refused while another
    /// composer held it.
    fn take_back(&self, cx: &mut Context<'_, Self>) {
        let Some(open) = self.open.as_ref().filter(|_| !self.suspended) else {
            return;
        };
        // A sub-agent's tab keeps it until it has a composer.
        let Some(composer) = open.composer.clone() else {
            return;
        };
        let key = open.key;
        let given = self
            .app
            .update(cx, |app, _| app.chat_mut().given_back.remove(&key));
        if let Some((message, why)) = given {
            composer.update(cx, |composer, cx| composer.take_back(message, why, cx));
        }
    }

    /// Opens `key`'s timeline and composer, dropping the open tab's.
    fn open_tab(&mut self, key: TabKey, cx: &mut Context<'_, Self>) {
        let timeline = match key {
            TabKey::Session(session) => self.new_timeline(session, cx),
            TabKey::Draft(_) => None,
        };
        let composer = shows_composer(key, self.app.read(cx).store())
            .then(|| self.new_composer(key, timeline.clone(), cx));
        if composer.is_none() {
            self.follow_catalogue(cx);
        }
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
        let Some(key) = self.active() else {
            return;
        };
        let composer = shows_composer(key, self.app.read(cx).store())
            .then(|| self.new_composer(key, Some(timeline.clone()), cx));
        let Some(open) = self.open.as_mut() else {
            return;
        };
        open.composer = composer;
        open.timeline = Some(timeline);
        self.show_echoes(cx);
        cx.notify();
    }
}
