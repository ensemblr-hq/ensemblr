//! Closing a tab and bringing a closed one back: the tab goes at once and
//! the daemon is told after (a refusal brings it back, its draft and
//! echoes kept), and the Closed
//! tabs list reopens a Session in front. A sub-agent's tab doesn't close
//! while it works (`tabs::closable`): every way of closing one asks here.

use ensemblr_client::SessionSummary;
use ensemblr_core::SessionId;
use gpui::Context;

use super::{TabsEvent, TabsModel};
use crate::model::chat::echo::EchoState;
use crate::model::chat::{TabKey, closed, tabs};
use crate::strings::chat::tabs as words;
use crate::strings::failures;

impl TabsModel {
    /// Whether `key`'s tab can close now: a draft tab's always, a Session's
    /// unless it is a sub-agent still working (`tabs::closable`). A Session
    /// whose summary hasn't arrived can.
    pub(crate) fn can_close(&self, key: TabKey, cx: &gpui::App) -> bool {
        match key {
            TabKey::Session(session) => self
                .app
                .read(cx)
                .store()
                .sessions
                .get(&session)
                .is_none_or(tabs::closable),
            TabKey::Draft(_) => true,
        }
    }

    /// What closing `key`'s tab would lose: a running turn, its queue, or
    /// what wasn't sent: the draft, an attachment still being stored, by a
    /// composer since gone too, or one that failed to store and waits for its
    /// composer, a failed send's echo, or a message taken back to edit that is
    /// on its way. `cx` reads the app.
    pub(crate) fn close_loss(&self, key: TabKey, cx: &gpui::App) -> Option<tabs::CloseLoss> {
        let app = self.app.read(cx);
        let session = match key {
            TabKey::Session(session) => app.store().sessions.get(&session),
            TabKey::Draft(_) => None,
        };
        let draft = app.chat().drafts.get(&key).map(|draft| &draft.message);
        let held = app
            .chat()
            .echoes_of(key)
            .iter()
            .any(|echo| matches!(echo.state, EchoState::Failed(_)))
            || app.chat().awaits_take(key)
            || app.chat().is_storing(key)
            || (app.chat().unstored.get(&key)).is_some_and(|(message, _)| !message.is_blank());
        tabs::close_loss(
            session.map(|summary| &summary.state),
            session.map_or(0, |summary| summary.queued),
            draft,
            held,
        )
    }

    /// Closes `key`'s tab at once: it goes, the tab after it opens (a new
    /// draft tab when it was the last), all in one update; then a
    /// Session's is closed in the daemon, its queue going, and comes back
    /// if the daemon refuses. A draft tab's unsent text is discarded now; a
    /// Session's stays until the daemon closes it, for a refusal to bring
    /// back. Nothing happens to a sub-agent's tab while it works
    /// ([`Self::can_close`]). `cx` is the tabs'.
    pub(crate) fn close(&mut self, key: TabKey, cx: &mut Context<'_, Self>) {
        if !self.can_close(key, cx) {
            return;
        }
        let next = tabs::after_close(&self.order, key);
        self.order.retain(|tab| *tab != key);
        let workspace = self.workspace;
        self.app.update(cx, |app, _| {
            let chat = app.chat_mut();
            match key {
                TabKey::Session(session) => chat.closing(workspace, session),
                TabKey::Draft(number) => {
                    chat.discard(key);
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
                None => self.auto_tab(cx),
            }
        }
        if let TabKey::Session(session) = key {
            self.close_session(session, cx);
        }
        cx.notify();
    }

    /// Asks the daemon to close `session`, whose tab already went, and
    /// says how many queued messages went with it; a refusal brings the
    /// tab back, in front, and says why. `session` is closed at this app's
    /// time until the daemon's own follows in its summary. `cx` is the tabs'.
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
                                closed_at: i64::try_from(ensemblr_ui::clock::now_ms(cx)).ok(),
                                ..summary
                            },
                            cx,
                        );
                    }
                    let workspace = this.workspace;
                    this.app.update(cx, |app, _| {
                        let chat = app.chat_mut();
                        chat.discard(TabKey::Session(session));
                        chat.closed(workspace, session);
                    });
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
    /// was, in front, in place of the draft tab closing the last one opened,
    /// and `why` is told. `cx` is the tabs'.
    fn refused_close(&mut self, session: SessionId, why: String, cx: &mut Context<'_, Self>) {
        let workspace = self.workspace;
        self.app.update(cx, |app, cx| {
            app.chat_mut().closed(workspace, session);
            app.replace_auto_drafts();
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
}
