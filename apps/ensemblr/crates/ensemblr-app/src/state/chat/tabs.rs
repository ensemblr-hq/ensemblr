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
//!
//! `open_tab` makes the open tab's timeline and composer.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};

use ensemblr_client::SessionSummary;
use ensemblr_core::{SessionId, WorkspaceId};
use gpui::{Context, Entity, EventEmitter, SharedString, Subscription};

use crate::model::chat::previews::Previews;
use crate::model::chat::{TabKey, tabs};
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::review::Preview;
use crate::strings::failures;

mod closing;
mod open_tab;
#[cfg(test)]
mod tests;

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
    _activity: Option<Subscription>,
}

impl EventEmitter<TabsEvent> for TabsModel {}

impl TabsModel {
    /// The tabs of `workspace`, from `app`'s summaries and chat tabs.
    pub(crate) fn new(
        workspace: WorkspaceId,
        app: Entity<AppState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let tabs = cx.entity().downgrade();
        app.update(cx, |app, _| app.follow_activity(workspace, tabs));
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

    /// Its Workspace was made again under `workspace` (an Environment
    /// switch): the same tabs, strip and composer go on there, rather than
    /// new ones being built for the new id, and the command facts are read
    /// from them under it.
    ///
    /// Updates the composer and the app through `cx`.
    pub(crate) fn rekey(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        self.workspace = workspace;
        let tabs = cx.weak_entity();
        self.app
            .update(cx, |app, _| app.follow_activity(workspace, tabs));
        if let Some(composer) = self.composer().cloned() {
            composer.update(cx, |composer, cx| composer.rekey(workspace, cx));
        }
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
            self.preview_changed(cx);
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
        self.bring_preview_forward(cx, |previews| previews.open(preview));
    }

    /// Keeps the preview tab in front as a tab of its own (⌘⇧O).
    pub(crate) fn keep_preview(&mut self, cx: &mut Context<'_, Self>) {
        if self.previews.keep() {
            cx.notify();
        }
    }

    /// Brings the `at`th preview tab to the front.
    pub(crate) fn show_preview(&mut self, at: usize, cx: &mut Context<'_, Self>) {
        self.bring_preview_forward(cx, |previews| previews.show(at));
    }

    /// Moves the `from`th preview tab into the gap before the `to`th (`to`
    /// their count: last).
    pub(crate) fn move_preview(&mut self, from: usize, to: usize, cx: &mut Context<'_, Self>) {
        if self.previews.move_tab(from, to) {
            cx.notify();
        }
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
        self.preview_changed(cx);
    }

    /// Closes the activity popover, changes which preview is shown through
    /// `show`, and refreshes the tab and window commands.
    fn bring_preview_forward(
        &mut self,
        cx: &mut Context<'_, Self>,
        show: impl FnOnce(&mut Previews),
    ) {
        self.close_activity(cx);
        show(&mut self.previews);
        self.preview_changed(cx);
    }

    /// Refreshes the tabs and window commands after a preview change.
    fn preview_changed(&self, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |_, cx| cx.notify());
        cx.notify();
    }

    /// Stops tail reads before the chat goes behind another tab.
    fn close_activity(&self, cx: &mut Context<'_, Self>) {
        if let Some(timeline) = self.timeline().cloned() {
            timeline.update(cx, |timeline, cx| timeline.set_activity_popover(None, cx));
        }
    }

    /// Opens a new draft tab: it has no Session until its first message.
    pub(crate) fn new_tab(&mut self, cx: &mut Context<'_, Self>) {
        self.add_tab(false, cx);
    }

    /// Opens the draft tab a Workspace with no tab gets: nobody asked for
    /// it, so a Session arriving takes its place
    /// (`ChatTabs::replace_auto_drafts`).
    pub(super) fn auto_tab(&mut self, cx: &mut Context<'_, Self>) {
        self.add_tab(true, cx);
    }

    /// Opens a new draft tab, `auto` when Ensemblr opens it on its own.
    fn add_tab(&mut self, auto: bool, cx: &mut Context<'_, Self>) {
        let number = next_draft();
        let workspace = self.workspace;
        self.app.update(cx, |app, _| {
            let tabs = app.chat_mut().workspaces.entry(workspace).or_default();
            tabs.drafts.push(number);
            if auto {
                tabs.auto = Some(number);
            }
        });
        self.order.push(TabKey::Draft(number));
        self.activate(TabKey::Draft(number), cx);
    }

    /// Opens a new draft tab whose Session will run in Child worktree
    /// `worktree` for its whole life (phase 21).
    pub(crate) fn new_tab_in_worktree(
        &mut self,
        worktree: ensemblr_core::WorktreeId,
        cx: &mut Context<'_, Self>,
    ) {
        self.new_tab(cx);
        let Some(TabKey::Draft(number)) = self.active() else {
            return;
        };
        self.app.update(cx, |app, _| {
            app.chat_mut()
                .drafts
                .entry(TabKey::Draft(number))
                .or_default()
                .worktree = Some(worktree);
        });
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
        let connected = app
            .client_of_workspace(self.workspace)
            .cloned()
            .zip(app.io().cloned());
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
    /// one it says is open, its unread cleared while the user sees it. An
    /// Environment reconnecting, after its Machine or this one slept, lists
    /// none of its Sessions for a while: the tabs wait for it as they are
    /// rather than giving way to a new chat, a draft tab or what an archived
    /// copy on another Machine holds. A message sent meanwhile still shows,
    /// and comes back once refused. `cx` is the tabs'.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        if !self.order.is_empty() && !self.app.read(cx).holder_ready(self.workspace) {
            self.take_back(cx);
            self.show_echoes(cx);
            return;
        }
        self.follow_client(cx);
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
            self.auto_tab(cx);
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

    /// Moves the open transcript to its Environment's client once that one
    /// is made anew: the old one may still answer, over a route left behind.
    /// `cx` is the tabs'.
    fn follow_client(&mut self, cx: &mut Context<'_, Self>) {
        if self.suspended || !matches!(self.active(), Some(TabKey::Session(_))) {
            return;
        }
        let app = self.app.read(cx);
        let Some((client, io)) = app
            .client_of_workspace(self.workspace)
            .cloned()
            .zip(app.io().cloned())
        else {
            return;
        };
        let replaced = |timeline: &&Entity<SessionTimeline>| {
            let held = timeline.read(cx).client.as_ref();
            held.is_some_and(|held| !held.same(&client))
        };
        let Some(timeline) = self.timeline().filter(replaced).cloned() else {
            return;
        };
        timeline.update(cx, |timeline, cx| {
            timeline.suspend(cx);
            timeline.resume(client, &io, cx);
        });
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
        let (client, io) = (app.client_of_workspace(self.workspace)?.clone(), app.io()?);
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
            app.session_changed(summary, cx);
        });
    }
}
