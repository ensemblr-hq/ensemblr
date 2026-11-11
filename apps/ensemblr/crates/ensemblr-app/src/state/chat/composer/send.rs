//! Sending (the plan's §1.5, §3.6): Send follows config.json's follow-up
//! behaviour while a turn runs, Send now steers and Queue queues whatever
//! it says (`SendHow`). Every message shows in its tab's timeline the
//! moment Send is pressed, a draft tab's first one too, as an echo in
//! `AppState` (`model::chat::echo`) until the daemon records it; one sent
//! while a turn runs waits for the daemon to say it steered it, so a
//! queued one goes straight to the queue's strip. A draft tab's first
//! message opens its Session with the model and level picked.
//! The field empties the moment a message leaves. One the daemon refuses,
//! or that can't reach it, stays in the timeline with why, Retry and Edit,
//! which puts it back after what the draft holds (Concierge ADR 0043).
//! Here too: Stop, the failure rows' recoveries, the queue's strip (Send
//! now, drag to reorder, Edit, Remove), the model and thinking picker.

use ensemblr_client::{ClientError, NewSession, SessionSummary, WorkspacesEvent};
use ensemblr_core::catalogue::ModelEntry;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::{SessionId, ThinkingLevel};
use gpui::Context;
use gpui_component::input::InputContent;

use super::{ComposerEvent, ComposerState};
use crate::model::chat::composer::next_level;
use crate::model::chat::echo::{EchoState, new_prompt_id};
use crate::model::chat::failure::Recovery;
use crate::model::chat::{ChatTabs, TabKey};
use crate::state::app::{AppState, Feed};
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
        // The daemon refuses it too; the draft stays to send once it settles.
        if let Some(busy) = self.app.read(cx).standing(self.workspace).busy() {
            self.say(crate::strings::work_state::waits(busy), cx);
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
            TabKey::Draft(_) => self.open_session(message, None, cx),
            TabKey::Session(session) => self.send_to(session, message, (how, None), cx),
        }
        cx.notify();
    }

    /// What a prompt that wasn't sent offers: Retry sends echo `id` again,
    /// in its place; Edit prompt takes it out and puts it back in the
    /// draft.
    pub(crate) fn recover_echo(&mut self, recovery: Recovery, id: u64, cx: &mut Context<'_, Self>) {
        let echo = self
            .app
            .read(cx)
            .chat()
            .echoes_of(self.tab)
            .iter()
            .find(|echo| echo.id == id)
            .cloned();
        let Some(echo) = echo else {
            return;
        };
        match (recovery, self.tab) {
            (Recovery::Retry, TabKey::Draft(_)) if !self.sending => {
                self.open_session(echo.message, Some(id), cx);
            }
            (Recovery::Retry, TabKey::Session(session)) if !self.sending => {
                self.send_to(session, echo.message, (SendHow::Auto, Some(id)), cx);
            }
            (Recovery::EditPrompt, _) => {
                self.app.update(cx, |app, cx| {
                    app.chat_mut().take_echo(id);
                    cx.notify();
                });
                cx.emit(ComposerEvent::GiveBack(echo.message));
            }
            _ => {}
        }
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
                let carry_on = Message::text(words::CONTINUE);
                self.send_to(session, carry_on, (SendHow::Auto, None), cx);
            }
            (Recovery::Retry, Some(prompt)) => {
                self.send_to(session, prompt, (SendHow::Auto, None), cx);
            }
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
            self.unqueue(index, cx);
            self.edit_queue(queue, cx);
        }
    }

    /// Moves queued message `from` to place `to`: the one dragged onto a
    /// row takes its place, the ones between shift one over.
    pub(crate) fn move_queued(&mut self, from: usize, to: usize, cx: &mut Context<'_, Self>) {
        let mut queue = self.queue(cx);
        if from == to || from >= queue.len() || to >= queue.len() {
            return;
        }
        let message = queue.remove(from);
        queue.insert(to, message);
        self.edit_queue(queue, cx);
    }

    /// Sends queued message `index` now: it leaves the queue first, so a
    /// turn that ends meanwhile can't start it too, then steers into the
    /// turn that runs, or starts one. Its echo stays out of the timeline
    /// until the daemon records it; a queue that can't be edited keeps it.
    pub(crate) fn send_queued_now(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let TabKey::Session(session) = self.tab else {
            return;
        };
        let mut rest = self.queue(cx);
        if self.sending || index >= rest.len() {
            return;
        }
        let message = rest.remove(index);
        let tab = self.tab;
        let echo = self
            .queued_prompt_id(index, cx)
            .and_then(|id| self.app.read(cx).chat().echo_sent_as(tab, id));
        let Some(unqueued) = self.client_run(cx, move |client| async move {
            client.edit_queue(session, rest).await
        }) else {
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        let first = self.first_state(cx);
        self.restate(echo, first, cx);
        self.sending = true;
        cx.spawn(async move |this, cx| {
            let unqueued = unqueued.await;
            let _closed = this.update(cx, |this, cx| {
                this.sending = false;
                match unqueued {
                    Ok(()) => this.send_to(session, message, (SendHow::Steer, echo), cx),
                    Err(error) => {
                        this.restate(echo, EchoState::Queued, cx);
                        this.say(failures::of(&error), cx);
                    }
                }
            });
        })
        .detach();
    }

    /// Takes queued message `index` back into the draft, to edit.
    pub(crate) fn edit_queued(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let mut queue = self.queue(cx);
        if index < queue.len() {
            let message = queue.remove(index);
            self.unqueue(index, cx);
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
    /// Session's. It shows at once as an echo, `echo` when it is one sent
    /// again, until the daemon records it; failed, with why, when the
    /// Session can't open.
    fn open_session(&mut self, message: Message, echo: Option<u64>, cx: &mut Context<'_, Self>) {
        let TabKey::Draft(number) = self.tab else {
            return;
        };
        let draft = self.draft(cx);
        // Named here, so the tab knows its Session's summary on arrival.
        let id = SessionId::from_uuid(uuid::Uuid::now_v7());
        let prompt_id = self.prompt_id_for(echo, cx);
        let new = NewSession {
            prompt_id: Some(prompt_id),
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
        let (app, workspace, tab) = (self.app.clone(), self.workspace, self.tab);
        let echo = app.update(cx, |app, cx| {
            let chat = app.chat_mut();
            chat.opening(workspace, number, id);
            let id = echo_of(chat, tab, message, (echo, prompt_id), EchoState::Sending);
            cx.notify();
            id
        });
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
                // A Session recorded before its start failed keeps the tab;
                // the echo says why in whichever tab holds it now.
                cx.update(|cx| {
                    app.update(cx, |app, cx| {
                        app.chat_mut().settle(workspace, number, false);
                        app.chat_mut()
                            .set_echo(echo, EchoState::Failed(failures::of(&error)));
                        cx.notify();
                    });
                });
                let _closed = this.update(cx, |this, cx| {
                    this.sending = false;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Sends `session` `message` as `how` says. It shows as an echo, the
    /// echo `echo` again when it is one retried or sent from the queue,
    /// until the daemon records it: at once when no turn runs, else once
    /// the daemon steered it in; a queued one waits in the queue's strip; a
    /// refused one stays, failed, with why.
    fn send_to(
        &mut self,
        session: SessionId,
        message: Message,
        (how, echo): (SendHow, Option<u64>),
        cx: &mut Context<'_, Self>,
    ) {
        let sent = message.clone();
        let prompt_id = self.prompt_id_for(echo, cx);
        let Some(sending) = self.client_run(cx, move |client| async move {
            client.send_as(session, sent, (how, Some(prompt_id))).await
        }) else {
            cx.emit(ComposerEvent::GiveBack(message));
            self.say(words::NOT_CONNECTED, cx);
            return;
        };
        let (app, tab) = (self.app.clone(), self.tab);
        let first = self.first_state(cx);
        let echo = app.update(cx, |app, cx| {
            let id = echo_of(app.chat_mut(), tab, message, (echo, prompt_id), first);
            cx.notify();
            id
        });
        self.sending = true;
        cx.spawn(async move |this, cx| {
            let state = match sending.await {
                // It shows until the daemon's prompt takes its place.
                Ok(Disposition::Start | Disposition::Steer) => Some(EchoState::Sending),
                Ok(Disposition::Queue) => Some(EchoState::Queued),
                Ok(Disposition::Refuse) => Some(EchoState::Failed(words::BLOCKED.to_owned())),
                Err(error) => Some(EchoState::Failed(failures::of(&error))),
            };
            if let Some(state) = state {
                cx.update(|cx| {
                    app.update(cx, |app, cx| {
                        if app.chat_mut().set_echo(echo, state) {
                            cx.notify();
                        }
                    });
                });
            }
            let _closed = this.update(cx, |this, cx| {
                this.sending = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Queued message `index` left the queue unsent: its echo goes.
    fn unqueue(&self, index: usize, cx: &mut Context<'_, Self>) {
        if let Some(prompt_id) = self.queued_prompt_id(index, cx) {
            self.app.update(cx, |app, cx| {
                app.chat_mut().unqueue(prompt_id);
                cx.notify();
            });
        }
    }

    /// The prompt id queued message `index` was sent under, if it has one.
    fn queued_prompt_id(&self, index: usize, cx: &gpui::App) -> Option<PromptId> {
        self.timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).detail())
            .and_then(|detail| detail.queue.get(index))
            .and_then(|queued| queued.prompt_id)
    }

    /// Where a message sent now starts out: deciding while a turn runs,
    /// since the daemon may queue it rather than steer it in, else on its
    /// way, showing at once.
    fn first_state(&self, cx: &gpui::App) -> EchoState {
        let runs = self
            .timeline
            .as_ref()
            .is_some_and(|timeline| timeline.read(cx).at_work());
        if runs {
            EchoState::Deciding
        } else {
            EchoState::Sending
        }
    }

    /// Puts echo `echo`, if there is one, in `state`.
    fn restate(&self, echo: Option<u64>, state: EchoState, cx: &mut Context<'_, Self>) {
        let Some(echo) = echo else {
            return;
        };
        self.app.update(cx, |app, cx| {
            if app.chat_mut().set_echo(echo, state) {
                cx.notify();
            }
        });
    }

    /// The prompt id `message` goes under: failed echo `again`'s, when it
    /// is one retried, else a new one.
    fn prompt_id_for(&self, again: Option<u64>, cx: &gpui::App) -> PromptId {
        again
            .and_then(|id| {
                self.app
                    .read(cx)
                    .chat()
                    .echoes_of(self.tab)
                    .iter()
                    .find(|echo| echo.id == id)
                    .map(|echo| echo.prompt_id)
            })
            .unwrap_or_else(new_prompt_id)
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

/// `message`, sent from `tab` as `prompt_id`, as its echo in `state`:
/// `again`, back on its way when it is a failed one retried or one sent
/// from the queue, else a new one; its id.
fn echo_of(
    chat: &mut ChatTabs,
    tab: TabKey,
    message: Message,
    (again, prompt_id): (Option<u64>, PromptId),
    state: EchoState,
) -> u64 {
    match again {
        Some(id) if chat.echo_mut(id).is_some() => {
            chat.set_echo(id, state);
            id
        }
        _ => chat.echo(tab, message, (prompt_id, state)),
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
