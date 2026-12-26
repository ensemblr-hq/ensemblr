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
//! A `!` draft runs in a new Dock Shell first, and the message sent is
//! that terminal (`run_in_dock`, ADR 0188).
//! Here too: Stop and the failure rows' recoveries; the queue's strip is
//! `queue`'s, the model and thinking picker `model_pick`'s.

use std::rc::Rc;

use ensemblr_client::{ClientError, GoalCapability, NewSession, SessionSummary, StartTerminal};
use ensemblr_core::SessionId;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use gpui::{Context, Entity, SharedString};
use gpui_component::input::InputContent;

use super::{ComposerEvent, ComposerState};
use crate::model::chat::composer::shell;
use crate::model::chat::echo::{EchoState, new_prompt_id};
use crate::model::chat::failure::Recovery;
use crate::model::chat::{ChatTabs, TabKey};
use crate::state::app::{AppState, StoringProbe};
use crate::strings::chat::composer as words;
use crate::strings::failures;

impl ComposerState {
    /// Returns a probe of `composer`'s attachments on their way, read through
    /// `cx`, which answers after `composer` is gone too: whether one is still
    /// being stored, or `None` once none can be.
    ///
    /// Every store's task holds a clone of `unwanted` until it is stored,
    /// refused or dropped, so a gone composer's clones count its stores.
    pub(crate) fn storing_probe(composer: &Entity<Self>, cx: &gpui::App) -> StoringProbe {
        let tasks = Rc::downgrade(&composer.read(cx).unwanted);
        let composer = composer.downgrade();
        Box::new(move |cx| match composer.upgrade() {
            Some(composer) => Some(composer.read(cx).any_storing()),
            None => (tasks.strong_count() > 0).then_some(true),
        })
    }

    /// Sends what the field holds, `content`, as `how` says.
    pub(crate) fn send(
        &mut self,
        how: SendHow,
        content: &InputContent,
        cx: &mut Context<'_, Self>,
    ) {
        if self.sending || self.update_restart_pending(cx) {
            return;
        }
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
        let opens_goal = self.opens_goal(&message, cx);
        let line = shell::command(&message).map(str::to_owned);
        if line.is_none() && shell::is_shell(&message) {
            self.say(words::SHELL_EMPTY, cx);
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
        if opens_goal && let Some(timeline) = &self.timeline {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(
                    Some(crate::state::chat::activity::ActivityPopover::GoalEditor),
                    cx,
                );
            });
            cx.notify();
            return;
        }
        match line {
            Some(line) => self.run_in_dock(line, how, message, cx),
            None => self.deliver(message, how, cx),
        }
        cx.notify();
    }

    /// Whether a bare `/goal` in `message` opens the current Session's goal editor.
    fn opens_goal(&self, message: &Message, cx: &Context<'_, Self>) -> bool {
        message.text.trim() == "/goal"
            && message.tokens.is_empty()
            && message.tray.is_empty()
            && self.timeline.as_ref().is_some_and(|timeline| {
                let activity = timeline.read(cx).activity();
                !activity.stale && activity.capabilities.goal == GoalCapability::Native
            })
    }

    /// Sends `message` as `how` says: a draft tab's opens its Session.
    fn deliver(&mut self, message: Message, how: SendHow, cx: &mut Context<'_, Self>) {
        match self.tab {
            TabKey::Draft(_) => self.open_session(message, None, cx),
            TabKey::Session(session) => self.send_to(session, message, (how, None), cx),
        }
    }

    /// The `!` (ADR 0188): types `line` into a new Dock Shell, which the
    /// daemon brings to the front, then sends the tab that terminal as
    /// `how` says, for its agent to follow. A refused start gives the
    /// draft, `typed`, back with why.
    fn run_in_dock(
        &mut self,
        line: String,
        how: SendHow,
        typed: Message,
        cx: &mut Context<'_, Self>,
    ) {
        let workspace = self.workspace;
        let start = StartTerminal::Command { line: line.clone() };
        let Some(starting) = self.client_run(cx, move |client| async move {
            client.start_terminal(workspace, start).await
        }) else {
            self.give_back(typed, words::NOT_CONNECTED, cx);
            return;
        };
        self.sending = true;
        // Held, not weak: switching tabs drops the view's composer, and a
        // terminal that has started must still reach its Session.
        let composer = cx.entity();
        cx.spawn(async move |_, cx| {
            let started = starting.await;
            cx.update(|cx| {
                composer.update(cx, |this, cx| match started {
                    Ok(info) => {
                        this.sending = false;
                        this.deliver(shell::handed(&line, info.id), how, cx);
                        cx.notify();
                    }
                    Err(error) => {
                        this.sending = false;
                        this.refuse(typed, failures::of(&error), cx);
                    }
                });
            });
        })
        .detach();
    }

    /// Leaves `typed`, refused for `why`, with the tab for its open
    /// composer to take back: this one may be long gone from the view, and
    /// the tab's next one, or the one showing now, is the one the user
    /// sees. What an earlier refusal left stays, in front.
    fn refuse(&self, typed: Message, why: String, cx: &mut Context<'_, Self>) {
        let tab = self.tab;
        self.app.update(cx, |app, cx| {
            let given = &mut app.chat_mut().given_back;
            let message = match given.remove(&tab) {
                Some((earlier, _)) => crate::model::chat::composer::appended(earlier, typed),
                None => typed,
            };
            given.insert(tab, (message, why));
            cx.notify();
        });
    }

    /// What a prompt that wasn't sent offers: Retry sends echo `id` again,
    /// in its place; Edit prompt takes it out and puts it back in the
    /// draft once its attachments have finished storing.
    pub(crate) fn recover_echo(&mut self, recovery: Recovery, id: u64, cx: &mut Context<'_, Self>) {
        if recovery == Recovery::Retry && self.update_restart_pending(cx) {
            return;
        }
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
            (Recovery::EditPrompt, _) if !self.waits_for_storing(cx) => {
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
    /// back in the draft. The failure row handles the Permission mode menu.
    pub(crate) fn recover(&mut self, recovery: Recovery, turn: u32, cx: &mut Context<'_, Self>) {
        if matches!(recovery, Recovery::Retry | Recovery::Continue)
            && self.update_restart_pending(cx)
        {
            return;
        }
        let TabKey::Session(session) = self.tab else {
            return;
        };
        let prompt = self
            .timeline
            .as_ref()
            .and_then(|timeline| timeline.read(cx).prompt(turn));
        match (recovery, prompt) {
            (Recovery::Continue, _) if !self.sending => {
                let carry_on = Message::text(ensemblr_core::failure::CONTINUE_MESSAGE);
                self.send_to(session, carry_on, (SendHow::Auto, None), cx);
            }
            (Recovery::Retry, Some(prompt)) if !self.sending => {
                self.send_to(session, prompt, (SendHow::Auto, None), cx);
            }
            (Recovery::EditPrompt, Some(prompt)) if !self.waits_for_storing(cx) => {
                cx.emit(ComposerEvent::GiveBack(prompt));
            }
            (Recovery::Retry | Recovery::EditPrompt, None) => self.say(words::PROMPT_GONE, cx),
            _ => {}
        }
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
        // Named here, so the tab knows its Session's summary on arrival; a
        // send again names the same one, which the daemon may already have.
        let pending = self
            .app
            .read(cx)
            .chat()
            .pending_opening(self.workspace, number);
        let id = pending.unwrap_or_else(|| SessionId::from_uuid(uuid::Uuid::now_v7()));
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
            worktree: draft.worktree,
        };
        let Some(opening) =
            self.client_run(
                cx,
                move |client| async move { client.open_session(new).await },
            )
        else {
            self.give_back(message, words::NOT_CONNECTED, cx);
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
    pub(super) fn send_to(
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
            self.give_back(message, words::NOT_CONNECTED, cx);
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
                Ok(disposition) => landed(disposition),
                Err(error) => EchoState::Failed(failures::of(&error)),
            };
            cx.update(|cx| {
                app.update(cx, |app, cx| {
                    if app.chat_mut().set_echo(echo, state) {
                        cx.notify();
                    }
                });
            });
            let _closed = this.update(cx, |this, cx| {
                this.sending = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Where a message sent now starts out: deciding while a turn runs,
    /// since the daemon may queue it rather than steer it in, else on its
    /// way, showing at once.
    pub(super) fn first_state(&self, cx: &gpui::App) -> EchoState {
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
    pub(super) fn restate(&self, echo: Option<u64>, state: EchoState, cx: &mut Context<'_, Self>) {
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

    /// Runs `work` on the client, saying in the strip why it failed.
    pub(super) fn work<W, F>(&mut self, cx: &mut Context<'_, Self>, work: W)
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

    /// `work` on the client on the I/O runtime; `None` offline.
    pub(super) fn client_run<W, F, T>(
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
        let (client, io) = (app.client_of_workspace(self.workspace)?.clone(), app.io()?);
        let running = io.run(work(client));
        Some(async move { running.await.unwrap_or(Err(ClientError::Disconnected)) })
    }
}

/// Where a sent message's echo stands after the daemon's `disposition`:
/// on its way until the daemon's prompt takes its place, in the queue's
/// strip, or failed when refused.
pub(super) fn landed(disposition: Disposition) -> EchoState {
    match disposition {
        Disposition::Start | Disposition::Steer => EchoState::Sending,
        Disposition::Queue => EchoState::Queued,
        Disposition::Refuse => EchoState::Failed(words::BLOCKED.to_string()),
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
    app.session_changed(summary, cx);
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
        self.give_back(message, why, cx);
    }

    /// Puts `message`, which couldn't go, back in the field and says `why`.
    fn give_back(
        &mut self,
        message: Message,
        why: impl Into<SharedString>,
        cx: &mut Context<'_, Self>,
    ) {
        cx.emit(ComposerEvent::GiveBack(message));
        self.say(why, cx);
    }
}
