//! Starting and stopping the Task's `claude`.

use std::mem;
use std::sync::Arc;
use std::time::Duration;

use concierge_core::{Harness, Model, SessionId};
use concierge_event::TaskEvent;
use concierge_protocol::{TaskStatus, TurnOutcome};
use ensemblr_harness::{Event as ClaudeEvent, Exit, Session, SessionStart};
use tokio::sync::oneshot;
use tokio::time::{Instant, timeout, timeout_at};

use super::{
    Actor, Conversation, McpStatus, Slot, Stale, Started, Starting, Titling, Turn, describe,
};
use crate::task::launch::{self, Launch};
use crate::task::record;

/// How long a turn gets to take an interrupt, and then to end, before its
/// `claude` is stopped anyway.
pub(super) const WIND_DOWN: Duration = Duration::from_secs(5);

impl Actor {
    /// Starts `claude` in the background; [`Actor::started`] takes it from
    /// there. What it starts with is read from the store as it starts, so a
    /// Folder attached to the Task's Project a moment ago is in it. A new
    /// process has no Stop to hold.
    ///
    /// The launch lets go of the daemon's state before the Harness starts,
    /// since the store's thread ends with its last handle and a slow start
    /// shouldn't hold it up. A `claude` that doesn't start drops its
    /// sandbox, and one the actor stopped waiting for ends as its session is
    /// dropped.
    pub(super) async fn start_session(&mut self) {
        self.stop_hold.reset();
        let harness = self.task.harness();
        let Some(backend) = self.shared.harness_backend(harness) else {
            self.start_failed(format!("Install {harness}, then restart Concierge."))
                .await;
            return;
        };
        let shared = Arc::clone(&self.shared);
        let task = self.task.clone();
        let session = self.task.session();
        let (start, fallback) = if self.conversation == Conversation::Resumable {
            (SessionStart::Resume(session), SessionStart::New(session))
        } else {
            (SessionStart::New(session), SessionStart::Resume(session))
        };
        let (sender, receiver) = oneshot::channel();
        let task = tokio::spawn(async move {
            let launch = launch::launch(&shared, &task).await;
            drop(shared);
            let started = match launch {
                Ok(Launch {
                    settings,
                    sandbox,
                    computer_use,
                    notices,
                    connectors,
                    ensemblr,
                }) => backend
                    .start(&settings, start, fallback)
                    .await
                    .map(|session| Started {
                        session: Box::new(session),
                        working_directory: settings.working_directory,
                        sandbox,
                        computer_use,
                        ensemblr,
                        notices,
                        connectors,
                        model: settings.model,
                        effort: settings.effort,
                    }),
                Err(message) => Err(message),
            };
            let _gone = sender.send(started);
        });
        self.stale = Stale::default();
        self.session = Slot::Starting(Starting { receiver, task });
        self.tell_waiting();
    }

    /// Lets go of a Harness the Task had nothing for until
    /// [`Actor::unused_until`]: a `claude` taken from the warm spare that
    /// no message came for, or one whose turn is over (ADR 0168). The next
    /// message starts another, which resumes the session.
    pub(super) async fn release_unused(&mut self) {
        self.unused_until = None;
        if matches!(self.session, Slot::Running(_))
            && !self.is_working()
            && self.preparing.is_none()
        {
            tracing::info!(task = %self.task.id(), "stopping a harness with nothing to do");
            self.stop_session().await;
        }
    }

    /// Counts down to [`Actor::release_unused`] once the running Harness
    /// has nothing to do: no turn, no Subagent, no message on its way, no
    /// title being made. A warm spare's own countdown is left as it runs.
    pub(super) fn arm_idle_stop(&mut self) {
        if self.unused_until.is_none()
            && matches!(self.session, Slot::Running(_))
            && !self.is_working()
            && self.preparing.is_none()
            && !matches!(self.titling, Titling::Waiting { .. })
        {
            self.unused_until = Some(Instant::now() + self.idle_stop);
        }
    }

    pub(super) async fn started(&mut self, started: Result<Started, String>) {
        match started {
            Ok(Started {
                session,
                working_directory,
                sandbox,
                computer_use,
                ensemblr,
                notices,
                connectors,
                model,
                effort,
            }) => {
                // Ensemblr's link changed while it started (ADR 0124).
                if connectors
                    .ensemblr
                    .is_some_and(|started| started != self.ensemblr_link.borrow().generation)
                {
                    self.stale.ensemblr = true;
                }
                // Back to the default while it started on another model:
                // `set_model` can't promise the real default to a `claude`
                // started with `--model`, so a fresh one starts instead.
                // The messages waiting for it keep waiting.
                if model.is_some() && self.task.model().is_none() {
                    tracing::info!(task = %self.task.id(), "the model went back to the default while claude started; starting it again");
                    drop(session);
                    drop(sandbox);
                    drop(computer_use);
                    drop(ensemblr);
                    self.start_session().await;
                    return;
                }
                tracing::info!(task = %self.task.id(), level = %self.task.access().level(), harness = %self.task.harness(), "claude started");
                self.note_session(session.session_id()).await;
                self.session = Slot::Running(session);
                self.launched_model.clone_from(&model);
                self.effort = effort;
                self.refresh_options();
                // The model changed while it started; it gets the new one
                // before the messages that waited for it.
                if model.as_deref() != self.task.model().map(Model::as_str) {
                    self.send_model().await;
                }
                // So did the thinking level, or what its model offers
                // fits it differently.
                self.send_thinking_level(false).await;
                // It didn't take the model, or what it starts with changed
                // while it started: a fresh one starts, and the messages
                // waiting for it keep waiting for that one.
                if self.stale.any() {
                    tracing::info!(
                        task = %self.task.id(),
                        ensemblr = self.stale.ensemblr,
                        settings = self.stale.settings,
                        effort = self.stale.effort,
                        model = self.stale.model,
                        "claude is out of date as it starts; starting it again"
                    );
                    self.stop_running().await;
                    drop(sandbox);
                    drop(computer_use);
                    drop(ensemblr);
                    self.start_session().await;
                    return;
                }
                self.working_directory = Some(working_directory);
                self.sandbox = sandbox;
                self.computer_use = computer_use;
                self.ensemblr = ensemblr;
                self.failed_servers.clear();
                self.connectors = match self.task.harness() {
                    Harness::ClaudeCode => connectors,
                    Harness::Codex => connectors.refusing_denied(),
                    Harness::Pi => connectors.refusing_denied().naming_tools_as_pi(),
                };
                self.mcp_status = McpStatus::default();
                for text in mem::take(&mut self.queued) {
                    self.write_message(&text).await;
                }
                for text in notices {
                    self.notice(text).await;
                }
                self.settle_status();
            }
            Err(message) => {
                self.session = Slot::Stopped;
                self.start_failed(message).await;
            }
        }
    }

    /// Records the harness session that started, when it isn't the one
    /// the Task had: Codex picks a new thread's id itself (ADR 0087). It
    /// is written before any message reaches the session, so the next
    /// start, here or on another Machine, resumes this one.
    pub(super) async fn note_session(&mut self, session: SessionId) {
        if session == self.task.session() {
            return;
        }
        let task = self.task.id();
        self.task = self.task.clone().with_session(session);
        if let Err(failure) = self
            .record(vec![TaskEvent::SessionStarted { task, session }.into()])
            .await
        {
            tracing::error!(task = %task, %failure, "the Task's new session wasn't saved");
        }
        self.conversation_reached(Conversation::Started);
    }

    /// Stops the running `claude` and nothing else: the turn, the messages
    /// waiting and the status stay for the one that starts next.
    pub(super) async fn stop_running(&mut self) {
        if let Slot::Running(session) = mem::replace(&mut self.session, Slot::Stopped)
            && let Err(error) = (*session).stop().await
        {
            tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't stop claude cleanly");
        }
    }

    pub(super) async fn start_failed(&mut self, message: String) {
        tracing::warn!(task = %self.task.id(), %message, "claude couldn't start");
        let working = self.is_working();
        self.queued.clear();
        self.turn = Turn::default();
        if working {
            self.finish_turn(TurnOutcome::Failed {
                message: message.clone(),
            })
            .await;
        }
        self.set_status(TaskStatus::Failed { message });
    }

    /// Writes `text` to the running Harness. It counts as unread until
    /// the Harness takes it, even if the write fails or the Harness has
    /// exited. EOF handles the retry or failure. Claude Code keeps its
    /// session once the write succeeds. Codex and Pi wait for its replay.
    pub(super) async fn write_message(&mut self, text: &str) {
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        self.unused_until = None;
        self.turn.failed_result_at = None;
        self.turn.unread.push(text.to_owned());
        if session.has_exited() {
            tracing::info!(task = %self.task.id(), "claude exited before a message reached it");
            return;
        }
        match session.send_user_message(text).await {
            Ok(()) => {
                self.stop_hold.release();
                if self.task.harness() == Harness::ClaudeCode {
                    self.conversation_reached(Conversation::Resumable);
                }
                self.ask_for_title();
            }
            Err(error) => {
                tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't send a message to claude");
            }
        }
    }

    /// Tears down the Harness after EOF and reports that it stopped.
    /// Preserves the settled status if the Harness exits within `WIND_DOWN`
    /// of a failed Result with no pending work or subsequent send.
    /// Unread messages can retry, and messages held after an interrupt
    /// go to the next Harness.
    pub(super) async fn exited(&mut self) {
        let session = match mem::replace(&mut self.session, Slot::Stopped) {
            Slot::Running(session) => *session,
            other => {
                self.session = other;
                return;
            }
        };
        let settled = self
            .turn
            .failed_result_at
            .is_some_and(|at| at.elapsed() <= WIND_DOWN)
            && !self.is_working()
            && self.prompts.is_empty()
            && self.questions.is_empty();
        self.working_directory = None;
        let message = match session.stop().await {
            Ok(exit) => describe_exit(&exit, self.task.harness().agent()),
            Err(error) => format!(
                "{} stopped unexpectedly: {}",
                self.task.harness().agent(),
                describe(&error)
            ),
        };
        self.sandbox = None;
        self.computer_use = None;
        self.ensemblr = None;
        self.refused.clear();
        self.stale.widened.clear();
        self.stop_hold.reset();
        tracing::warn!(task = %self.task.id(), %message, "claude exited");
        self.withdraw_prompts().await;
        self.forget_subagents();
        self.close_open_calls(&message).await;
        if self.resend_unread().await {
            return;
        }
        self.queued.clear();
        if self.turn.is_running() {
            self.settle_outputs().await;
            self.finish_turn(TurnOutcome::Failed {
                message: message.clone(),
            })
            .await;
        }
        let held = mem::take(&mut self.turn.held);
        self.turn = Turn::default();
        if !settled {
            self.set_status(TaskStatus::Failed { message });
        }
        self.deliver_held(held).await;
    }

    /// Hands the messages a `claude` that just exited never read to the
    /// next one, which resumes the session, and returns whether it did.
    /// Only when nothing says Claude started on them: no replay of them,
    /// and no turn under way, whose `init` may have come before its replay.
    /// A message Claude took and then lost stays lost, since sending it
    /// again could answer it twice. They go to the next `claude` once.
    async fn resend_unread(&mut self) -> bool {
        let turn = &self.turn;
        if turn.unread.is_empty() || turn.started || turn.resent || turn.interrupting {
            return false;
        }
        tracing::info!(task = %self.task.id(), messages = turn.unread.len(), "claude exited before it read the messages; sending them to the next one");
        // The messages sent after them wait behind them, in order.
        let unread = mem::take(&mut self.turn.unread);
        let held = mem::take(&mut self.turn.held);
        let queued = mem::take(&mut self.queued);
        self.queued = unread.into_iter().chain(queued).chain(held).collect();
        self.turn = Turn {
            resent: true,
            ..Turn::default()
        };
        self.start_session().await;
        self.settle_status();
        true
    }

    /// Reads the ended Harness's remaining events for at most [`WIND_DOWN`]
    /// before handling its exit.
    pub(super) async fn drain_exited(&mut self) {
        let deadline = Instant::now() + WIND_DOWN;
        loop {
            let Slot::Running(session) = &mut self.session else {
                return;
            };
            match timeout_at(deadline, session.next_event()).await {
                Ok(Some(event)) => self.on_event(event).await,
                Ok(None) => break,
                Err(_) => {
                    tracing::info!(task = %self.task.id(), "claude's last events didn't end in time");
                    break;
                }
            }
        }
        self.exited().await;
    }

    /// Stops `claude` because the Task was archived, the daemon stops, or a
    /// change narrowed what the Task can do. A turn in progress is
    /// interrupted first, and what Claude says until it ends is recorded
    /// like anything else.
    pub(super) async fn stop_session(&mut self) {
        // Messages sent after an interrupt end with the turn they waited
        // behind, as do those `claude` was already given.
        self.turn.held.clear();
        if self.turn.is_running() {
            self.wind_down().await;
        }
        match mem::replace(&mut self.session, Slot::Stopped) {
            Slot::Running(session) => {
                if let Err(error) = (*session).stop().await {
                    tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't stop claude cleanly");
                }
            }
            // Dropping the slot aborts the start.
            Slot::Starting(_) | Slot::Stopped => {}
        }
        self.session_stopped().await;
    }

    /// The interrupted turn's deadline passed. What `claude` already said
    /// is read first, since the turn may have ended in it; if it hasn't,
    /// `claude` is stopped.
    pub(super) async fn stop_overdue(&mut self) {
        self.read_what_was_said(|actor| actor.turn.stop_by.is_some())
            .await;
        if self.turn.stop_by.is_some() {
            self.force_stop().await;
        }
    }

    /// Takes in what `claude` has already said, without waiting for more,
    /// for as long as `pending` holds.
    pub(super) async fn read_what_was_said(&mut self, pending: fn(&Self) -> bool) {
        while pending(self) {
            let Slot::Running(session) = &mut self.session else {
                break;
            };
            // Only what's there already: a zero timeout polls the event
            // once, and reading events is cancel safe.
            match timeout(Duration::ZERO, session.next_event()).await {
                Ok(Some(event)) => self.on_session_event(event).await,
                Ok(None) | Err(_) => break,
            }
        }
    }

    /// Stops a `claude` that didn't end its turn after an interrupt, didn't
    /// take the interrupt at all, or didn't stop its Subagents: terminates
    /// it and everything it started, and ends the turn as interrupted. The
    /// next message starts it again and resumes the session, as after an
    /// Access level change; so do the messages sent after the interrupt,
    /// straight away.
    pub(super) async fn force_stop(&mut self) {
        tracing::warn!(task = %self.task.id(), "claude didn't stop in time; stopping it");
        if let Slot::Running(session) = mem::replace(&mut self.session, Slot::Stopped) {
            match (*session).terminate().await {
                Ok(exit) => {
                    tracing::info!(task = %self.task.id(), code = ?exit.code, "claude stopped");
                }
                Err(error) => {
                    tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't stop claude cleanly");
                }
            }
        }
        self.session_stopped().await;
        let held = mem::take(&mut self.turn.held);
        self.deliver_held(held).await;
    }

    /// What follows stopping the Task's `claude`: the turn it was on ends
    /// as interrupted, with the messages waiting for it, and what that
    /// `claude` ran in goes. Messages held after an interrupt stay, so the
    /// Task keeps working for them. The calls it left open read as stopped,
    /// as their turn does, and a process that is gone has no Stop to hold.
    async fn session_stopped(&mut self) {
        let working = self.is_working();
        self.queued.clear();
        self.turn = Turn {
            held: mem::take(&mut self.turn.held),
            ..Turn::default()
        };
        self.withdraw_prompts().await;
        self.forget_subagents();
        self.open_calls.clear();
        self.refused.clear();
        if working {
            self.settle_outputs().await;
            self.finish_turn(TurnOutcome::Interrupted).await;
        }
        self.working_directory = None;
        self.unused_until = None;
        self.sandbox = None;
        self.computer_use = None;
        self.ensemblr = None;
        self.stale.widened.clear();
        self.stop_hold.reset();
        self.settle_status();
    }

    /// Interrupts the running turn and follows `claude` until the turn
    /// ends, each step for at most [`WIND_DOWN`].
    async fn wind_down(&mut self) {
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        self.turn.interrupting = true;
        // A `claude` that doesn't take the interrupt won't end the turn
        // either; it's stopped straight away.
        match timeout(WIND_DOWN, session.interrupt()).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::info!(task = %self.task.id(), error = %describe(&error), "couldn't interrupt claude before stopping it");
                return;
            }
            Err(_) => {
                tracing::info!(task = %self.task.id(), "claude didn't take the interrupt in time");
                return;
            }
        }
        let deadline = Instant::now() + WIND_DOWN;
        loop {
            let Slot::Running(session) = &mut self.session else {
                return;
            };
            let Ok(Some(event)) = timeout_at(deadline, session.next_event()).await else {
                return;
            };
            // Nobody gets asked about a tool, or asked Questions, on the
            // way out.
            if matches!(
                event,
                ClaudeEvent::PermissionRequest(_) | ClaudeEvent::Question(_)
            ) {
                continue;
            }
            let ends_turn = matches!(event, ClaudeEvent::Result(_));
            self.on_event(event).await;
            if ends_turn {
                return;
            }
        }
    }
}

/// What a Task says when `agent`'s process ended by itself.
fn describe_exit(exit: &Exit, agent: &str) -> String {
    let how = exit.code.map_or_else(
        || "stopped by a signal".to_owned(),
        |code| format!("exit code {code}"),
    );
    let detail = match exit.stderr.trim().lines().last() {
        Some(line) => format!("{how}: {}", record::sanitize(line)),
        None => how,
    };
    format!("{agent} stopped. Send a message to start it again. ({detail})")
}
