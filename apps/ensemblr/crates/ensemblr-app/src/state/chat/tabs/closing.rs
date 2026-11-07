//! Closing a tab and bringing a closed one back: the tab goes at once and
//! the daemon is told after (a refusal brings it back), and the Closed
//! tabs list reopens a Session in front.

use ensemblr_client::SessionSummary;
use ensemblr_core::SessionId;
use gpui::Context;

use super::{TabsEvent, TabsModel};
use crate::model::chat::{TabKey, closed, tabs};
use crate::strings::chat::tabs as words;
use crate::strings::failures;

impl TabsModel {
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
}
