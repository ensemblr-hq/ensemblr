//! Sending (the plan's §1.5, §3.6): Send follows config.json's follow-up
//! behaviour while a turn runs, Send now steers and Queue queues whatever
//! it says (`SendHow`). A Session's message shows at once as a pending
//! prompt (part A's `pend`) until the daemon records it; a draft tab's
//! first message opens its Session with the model and level picked. The
//! field empties the moment a message leaves; one the daemon refuses comes
//! back after what the draft holds (Concierge ADR 0043), into the tab's
//! draft in `AppState` when its composer has gone meanwhile. Here too: Stop,
//! the failure rows' recoveries, the queue's strip, the model and thinking
//! picker.

use ensemblr_client::{ClientError, NewSession, SessionSummary, WorkspacesEvent};
use ensemblr_core::catalogue::ModelEntry;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::Message;
use ensemblr_core::{SessionId, ThinkingLevel};
use gpui::{AsyncApp, Context, Entity, SharedString, WeakEntity};
use gpui_component::input::InputContent;

use super::{ComposerEvent, ComposerState};
use crate::model::chat::TabKey;
use crate::model::chat::composer::{appended, next_level};
use crate::model::chat::failure::Recovery;
use crate::state::app::{AppState, Feed};
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::composer as words;
use crate::strings::failures;

impl ComposerState {
    /// Sends what the field holds, `content`, as `how` says.
    pub(crate) fn send(
        &mut self,
        how: SendHow,
        content: &InputContent,
        cx: &mut Context<'_, Self>,
    ) {
        if self.sending {
            return;
        }
        if self.plan_waits(cx) {
            self.say(crate::strings::agent::modes::LOCKED, cx);
            return;
        }
        if self.any_storing() {
            self.say(words::STILL_STORING, cx);
            return;
        }
        let message = self.message(content);
        if message.is_blank() {
            return;
        }
        self.problem = None;
        self.popup = None;
        self.tray.clear();
        let tab = self.tab;
        self.app.update(cx, |app, _| {
            let draft = app.chat_mut().drafts.entry(tab).or_default();
            draft.message = Message::default();
            draft.cursor = 0;
        });
        cx.emit(ComposerEvent::Sent);
        match self.tab {
            TabKey::Draft(_) => self.open_session(message, cx),
            TabKey::Session(session) => self.send_to(session, message, how, cx),
        }
        cx.notify();
    }

    /// Stops the tab's turn.
    pub(crate) fn stop(&mut self, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        self.work(cx, move |client| async move {
            client.interrupt_session(session).await
        });
    }

    /// What a failure row asks: Continue sends the Session a message to
    /// carry on, Retry sends `turn`'s prompt again, Edit prompt puts it
    /// back in the draft.
    pub(crate) fn recover(&mut self, recovery: Recovery, turn: u32, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        let prompt = self
            .timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).prompt(turn));
        match (recovery, prompt) {
            (Recovery::Continue, _) => {
                self.send_to(session, Message::text(words::CONTINUE), SendHow::Auto, cx);
            }
            (Recovery::Retry, Some(prompt)) => self.send_to(session, prompt, SendHow::Auto, cx),
            (Recovery::EditPrompt, Some(prompt)) => cx.emit(ComposerEvent::GiveBack(prompt)),
            (Recovery::Retry | Recovery::EditPrompt, None) => self.say(words::PROMPT_GONE, cx),
            // The row opens the Permission mode menu itself.
            (Recovery::ChangePermissionMode, _) => {}
        }
    }

    /// Takes queued message `index` out of the queue.
    pub(crate) fn remove_queued(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let mut queue = self.queue(cx);
        if index < queue.len() {
            queue.remove(index);
            self.edit_queue(queue, cx);
        }
    }

    /// Moves queued message `index` one place earlier, or later.
    pub(crate) fn move_queued(&mut self, index: usize, earlier: bool, cx: &mut Context<'_, Self>) {
        let mut queue = self.queue(cx);
        let other = if earlier {
            index.checked_sub(1)
        } else {
            Some(index + 1)
        };
        if let Some(other) = other.filter(|other| *other < queue.len() && index < queue.len()) {
            queue.swap(index, other);
            self.edit_queue(queue, cx);
        }
    }

    /// Takes queued message `index` back into the draft, to edit.
    pub(crate) fn edit_queued(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let mut queue = self.queue(cx);
        if index < queue.len() {
            let message = queue.remove(index);
            self.edit_queue(queue, cx);
            cx.emit(ComposerEvent::GiveBack(message));
        }
    }

    /// Lets a held queue go again.
    pub(crate) fn resume_queue(&mut self, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        self.work(cx, move |client| async move {
            client.resume_queue(session).await
        });
    }

    /// The model and level the tab runs on: a draft tab's pick, a
    /// Session's own.
    pub(crate) fn model(&self, cx: &gpui::App) -> (Option<String>, Option<ThinkingLevel>) {
        match self.tab {
            TabKey::Draft(_) => {
                let draft = self.draft(cx);
                (draft.model, draft.thinking)
            }
            TabKey::Session(session) => self
                .app
                .read(cx)
                .store()
                .sessions
                .get(&session)
                .map(|summary| (summary.model.clone(), summary.thinking))
                .unwrap_or_default(),
        }
    }

    /// Picks `entry` at `level` (`None`: its default).
    pub(crate) fn pick_model(
        &mut self,
        entry: &ModelEntry,
        level: Option<ThinkingLevel>,
        cx: &mut Context<'_, Self>,
    ) {
        let (model, level) = (entry.id.clone(), level.or(entry.default_level));
        match self.tab {
            TabKey::Draft(_) => {
                let tab = self.tab;
                self.app.update(cx, |app, _| {
                    let draft = app.chat_mut().drafts.entry(tab).or_default();
                    draft.model = Some(model);
                    draft.thinking = level;
                });
                cx.notify();
            }
            TabKey::Session(session) => self.summary_work(cx, move |client| async move {
                let summary = client.set_session_model(session, Some(model)).await?;
                match level {
                    Some(level) if summary.thinking != Some(level) => {
                        client.set_session_thinking(session, Some(level)).await
                    }
                    _ => Ok(summary),
                }
            }),
        }
    }

    /// ⌥T: the next thinking level of the tab's model.
    pub(crate) fn cycle_thinking(&mut self, cx: &mut Context<'_, Self>) {
        let (model, level) = self.model(cx);
        let entry = self.catalogue.as_ref().and_then(|catalogue| {
            catalogue
                .groups
                .iter()
                .flat_map(|group| &group.models)
                .find(|entry| {
                    model
                        .as_ref()
                        .map_or(entry.is_default, |model| entry.id == *model)
                })
                .cloned()
        });
        let Some(entry) = entry else {
            return;
        };
        let next = next_level(&entry.levels, level.or(entry.default_level));
        if next.is_some() {
            self.pick_model(&entry, next, cx);
        }
    }

    /// Asks for the models the picker offers.
    pub(super) fn load_catalogue(&self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), app.io().cloned()) else {
            return;
        };
        let listing = io.run(async move { client.list_models().await });
        cx.spawn(async move |this, cx| {
            if let Some(Ok(catalogue)) = listing.await {
                let _closed = this.update(cx, |this, cx| {
                    this.catalogue = Some(catalogue);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Opens the draft tab's Session with `message`: the tab becomes the
    /// Session's.
    fn open_session(&mut self, message: Message, cx: &mut Context<'_, Self>) {
        let TabKey::Draft(number) = self.tab else {
            return;
        };
        let draft = self.draft(cx);
        // Named here, so the tab knows its Session's summary on arrival.
        let id = SessionId::from_uuid(uuid::Uuid::now_v7());
        let new = NewSession {
            id: Some(id),
            workspace: self.workspace,
            model: draft.model,
            thinking: draft.thinking,
            prompt: Some(message.clone()),
            modes: Some(draft.modes),
            linked: draft.linked,
        };
        let Some(opening) =
            self.client_run(
                cx,
                move |client| async move { client.open_session(new).await },
            )
        else {
            cx.emit(ComposerEvent::GiveBack(message));
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        self.sending = true;
        let (app, workspace) = (self.app.clone(), self.workspace);
        app.update(cx, |app, _| app.chat_mut().opening(workspace, number, id));
        cx.spawn(async move |this, cx| match opening.await {
            Ok(summary) => {
                cx.update(|cx| {
                    app.update(cx, |app, cx| opened(app, workspace, number, summary, cx));
                });
                let _closed = this.update(cx, |this, cx| {
                    this.sending = false;
                    cx.notify();
                });
                cx.update(|cx| {
                    app.update(cx, |app, _| app.chat_mut().settle(workspace, number, true));
                });
            }
            Err(error) => {
                // A Session recorded before its start failed keeps the tab,
                // and the message goes back into its composer.
                let tab = cx.update(|cx| {
                    app.update(cx, |app, _| app.chat_mut().settle(workspace, number, false))
                });
                give_back(&this, &app, tab, message, failures::of(&error).into(), cx);
            }
        })
        .detach();
    }

    /// Sends `session` `message`, shown pending until the daemon records
    /// it.
    fn send_to(
        &mut self,
        session: SessionId,
        message: Message,
        how: SendHow,
        cx: &mut Context<'_, Self>,
    ) {
        let sent = message.clone();
        let Some(sending) = self.client_run(cx, move |client| async move {
            client.send(session, sent, how).await
        }) else {
            cx.emit(ComposerEvent::GiveBack(message));
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        let pending = self.timeline.clone().map(|timeline| {
            let id = timeline.update(cx, |timeline, cx| timeline.pend(message.clone(), cx));
            (timeline, id)
        });
        self.sending = true;
        let (app, tab) = (self.app.clone(), self.tab);
        cx.spawn(async move |this, cx| {
            let sent = sending.await;
            let refused = match sent {
                // The daemon's prompt takes the pending one's place.
                Ok(Disposition::Start | Disposition::Steer) => None,
                Ok(Disposition::Queue) => {
                    unpend(pending.as_ref(), cx);
                    None
                }
                Ok(Disposition::Refuse) => Some(SharedString::from(words::BLOCKED)),
                Err(error) => Some(failures::of(&error).into()),
            };
            match refused {
                Some(why) => {
                    unpend(pending.as_ref(), cx);
                    give_back(&this, &app, tab, message, why, cx);
                }
                None => {
                    let _closed = this.update(cx, |this, cx| {
                        this.sending = false;
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    /// The Session's queue as it is now.
    fn queue(&self, cx: &gpui::App) -> Vec<Message> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).detail())
            .map(|detail| {
                detail
                    .queue
                    .iter()
                    .map(|queued| queued.message.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Replaces the Session's queue with `queue`.
    fn edit_queue(&mut self, queue: Vec<Message>, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        self.work(cx, move |client| async move {
            client.edit_queue(session, queue).await
        });
    }

    /// Runs `work` on the client, saying in the strip why it failed.
    fn work<W, F>(&mut self, cx: &mut Context<'_, Self>, work: W)
    where
        W: FnOnce(ensemblr_client::Client) -> F + 'static,
        F: Future<Output = Result<(), ClientError>> + Send + 'static,
    {
        let Some(working) = self.client_run(cx, work) else {
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        cx.spawn(async move |this, cx| {
            if let Err(error) = working.await {
                let _closed = this.update(cx, |this, cx| this.say(failures::of(&error), cx));
            }
        })
        .detach();
    }

    /// Runs `work`, whose answer is the Session's summary, into the
    /// summaries.
    fn summary_work<W, F>(&mut self, cx: &mut Context<'_, Self>, work: W)
    where
        W: FnOnce(ensemblr_client::Client) -> F + 'static,
        F: Future<Output = Result<SessionSummary, ClientError>> + Send + 'static,
    {
        let Some(working) = self.client_run(cx, work) else {
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        let app = self.app.clone();
        cx.spawn(async move |this, cx| match working.await {
            Ok(summary) => cx.update(|cx| {
                app.update(cx, |app, cx| {
                    app.receive(
                        Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])),
                        cx,
                    );
                });
            }),
            Err(error) => {
                let _closed = this.update(cx, |this, cx| this.say(failures::of(&error), cx));
            }
        })
        .detach();
    }

    /// `work` on the client on the I/O runtime; `None` offline.
    fn client_run<W, F, T>(
        &self,
        cx: &mut Context<'_, Self>,
        work: W,
    ) -> Option<impl Future<Output = Result<T, ClientError>> + use<W, F, T>>
    where
        W: FnOnce(ensemblr_client::Client) -> F + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
        T: Send + 'static,
    {
        let app = self.app.read(cx);
        let (client, io) = (app.client()?.clone(), app.io()?);
        let running = io.run(work(client));
        Some(async move { running.await.unwrap_or(Err(ClientError::Disconnected)) })
    }
}

/// Draft tab `draft`'s first message opened `summary`'s Session: the tab
/// is the Session's from now on, open if it still was.
fn opened(
    app: &mut AppState,
    workspace: ensemblr_core::WorkspaceId,
    draft: u32,
    summary: SessionSummary,
    cx: &mut Context<'_, AppState>,
) {
    // The id the daemon gave, should it not be the one asked for.
    app.chat_mut().opening(workspace, draft, summary.id);
    app.receive(
        Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])),
        cx,
    );
}

/// Takes the pending prompt back out of its timeline.
fn unpend(pending: Option<&(Entity<SessionTimeline>, u64)>, cx: &mut AsyncApp) {
    if let Some((timeline, id)) = pending {
        let id = *id;
        cx.update(|cx| timeline.update(cx, |timeline, cx| timeline.unpend(id, cx)));
    }
}

/// `message`, refused for `why`, goes back into the field after what it
/// holds; into the tab's draft when its composer has gone.
fn give_back(
    this: &WeakEntity<ComposerState>,
    app: &Entity<AppState>,
    tab: TabKey,
    message: Message,
    why: SharedString,
    cx: &mut AsyncApp,
) {
    let (back, said) = (message.clone(), why.to_string());
    let given = this.update(cx, |this, cx| {
        this.sending = false;
        if this.tab != tab {
            return false;
        }
        cx.emit(ComposerEvent::GiveBack(back));
        this.say(why, cx);
        true
    });
    if !given.unwrap_or(false) {
        // Its tab's composer takes it back once that tab is open.
        cx.update(|cx| {
            app.update(cx, |app, cx| {
                let given_back = &mut app.chat_mut().given_back;
                let (kept, _) = given_back.remove(&tab).unwrap_or_default();
                given_back.insert(tab, (appended(kept, message), said));
                cx.notify();
            });
        });
    }
}

impl ComposerState {
    /// Takes `message`, refused for `why` while another composer held it,
    /// back into the field.
    pub(crate) fn take_back(&mut self, message: Message, why: String, cx: &mut Context<'_, Self>) {
        self.sending = false;
        cx.emit(ComposerEvent::GiveBack(message));
        self.say(why, cx);
    }
}
