//! Starting the Task's `claude`, and what follows when it exits by itself.

use std::mem;
use std::sync::Arc;

use concierge_core::{FailureCause, Harness, Model, SessionId, Task, TurnFailure};
use concierge_event::TaskEvent;
use concierge_protocol::{TaskStatus, TurnOutcome};
use ensemblr_harness::{Event as ClaudeEvent, Exit, SessionStart, exit_summary, plain_text};
use tokio::sync::oneshot;
use tokio::time::{Instant, timeout_at};

use super::agents::{Leaving, is_hand_over};
use super::ending::WIND_DOWN;
use super::{
    Actor, Conversation, McpStatus, Slot, Stale, Started, Starting, Titling, Turn, describe,
};
use crate::agents::Launched as AgentsLaunched;
use crate::harness::HarnessBackend;
use crate::registry::Shared;
use crate::task::failed::Failed;
use crate::task::launch::{self, Launch, Seat};

impl Starting {
    /// Starts a Harness through `backend` for `task` in `seat`, in the
    /// background, once `before`, the processes that held its session until
    /// now, are gone. `resumes` says whether the session has a conversation to
    /// go on with. Returns the start, which ends when it is dropped.
    ///
    /// The launch lets go of the daemon's state, `shared`, before the Harness
    /// starts, since the store's thread ends with its last handle and a slow
    /// start shouldn't hold it up. A Harness that doesn't start drops its
    /// sandbox, and one the actor stopped waiting for ends as its session is
    /// dropped.
    pub(super) fn begin(
        shared: &Arc<Shared>,
        backend: HarnessBackend,
        task: Task,
        seat: Seat,
        resumes: bool,
        before: Option<Leaving>,
    ) -> Self {
        let shared = Arc::clone(shared);
        let session = task.session();
        let level = task.access().level();
        let (start, fallback) = if resumes {
            (SessionStart::Resume(session), SessionStart::New(session))
        } else {
            (SessionStart::New(session), SessionStart::Resume(session))
        };
        let (sender, receiver) = oneshot::channel();
        let task = tokio::spawn(async move {
            if let Some(before) = before {
                before.gone().await;
            }
            let launch = launch::launch(&shared, &task, &seat).await;
            drop(shared);
            let started = match launch {
                Ok(Launch {
                    settings,
                    shared_memory,
                    sandbox,
                    computer_use,
                    notices,
                    connectors,
                    ensemblr,
                    folders,
                    agents,
                }) => backend
                    .start(&settings, start, fallback)
                    .await
                    .map(|session| Started {
                        session,
                        shared_memory,
                        working_directory: settings.working_directory,
                        sandbox,
                        computer_use,
                        ensemblr,
                        agents,
                        notices,
                        connectors,
                        folders,
                        model: settings.model,
                        effort: settings.effort,
                        level,
                    }),
                Err(message) => Err(message.into()),
            };
            let _gone = sender.send(started);
        });
        Self { receiver, task }
    }

    /// Ends the start, and returns once nothing of it is left.
    pub(super) async fn abandon(mut self) {
        self.task.abort();
        let _ended_either_way = (&mut self.task).await;
    }
}

impl Actor {
    /// Starts `claude` in the background; [`Actor::started`] takes it from
    /// there. What it starts with is read from the store as it starts, so a
    /// Folder attached to the Task's Project a moment ago is in it. A new
    /// process has no Stop to hold.
    pub(super) async fn start_session(&mut self) {
        self.stop_hold.reset();
        self.ensemblr_restart = super::bridge::Restart::default();
        let harness = self.task.harness();
        let Some(backend) = self.shared.harness_backend(harness) else {
            self.start_failed(format!("Install {harness}, then restart Concierge.").into())
                .await;
            return;
        };
        let starting = Starting::begin(
            &self.shared,
            backend,
            self.task.clone(),
            Seat::Task,
            self.conversation == Conversation::Resumable,
            None,
        );
        self.stale = Stale::default();
        self.started_at = Instant::now();
        self.session = Slot::Starting(starting);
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

    /// Takes the `claude` that finished starting, or why it didn't. What
    /// changed while it started reaches it before the messages that waited:
    /// Ensemblr's link (ADR 0124), the model and the thinking level, or a fresh
    /// one starts with them and the messages keep waiting. A model that went
    /// back to the default starts it again too, since `set_model` can't promise
    /// the real default to a `claude` started with `--model`.
    pub(super) async fn started(&mut self, started: Result<Started, Failed>) {
        match started {
            Ok(Started {
                shared_memory,
                session,
                working_directory,
                sandbox,
                computer_use,
                ensemblr,
                agents,
                notices,
                connectors,
                folders,
                model,
                effort,
                level,
            }) => {
                if connectors
                    .ensemblr
                    .is_some_and(|started| started != self.ensemblr_link.borrow().generation)
                {
                    self.stale.ensemblr = true;
                }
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
                self.shared_memory = shared_memory;
                self.session = Slot::Running(session);
                self.launched_model.clone_from(&model);
                self.effort = effort;
                self.launched_level = Some(level);
                self.refresh_options();
                if model.as_deref() != self.task.model().map(Model::as_str) {
                    self.send_model().await;
                }
                self.send_thinking_level(false).await;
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
                self.folders = folders;
                self.sandbox = sandbox;
                self.computer_use = computer_use;
                self.ensemblr = ensemblr;
                self.agents_launched = agents;
                self.connect_agents();
                self.failed_servers.clear();
                self.connectors = connectors.held_by(self.task.harness());
                self.mcp_status = McpStatus::default();
                for text in mem::take(&mut self.queued) {
                    self.write_message(&text).await;
                }
                for text in notices {
                    self.notice(text).await;
                }
                self.settle_status();
            }
            Err(failed) => {
                self.session = Slot::Stopped;
                self.start_failed(failed).await;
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

    /// Lets go of what the Task's `claude` ran in and with, now that it has
    /// stopped: its directory, its sandbox, and the tokens of the servers it
    /// reached. No call of its own waits any more.
    pub(super) fn release_places(&mut self) {
        self.working_directory = None;
        self.sandbox = None;
        self.computer_use = None;
        self.ensemblr = None;
        self.agents_launched = AgentsLaunched::default();
        self.agents.calls_over();
    }

    /// Stops the running `claude` and nothing else: the turn, the messages
    /// waiting and the status stay for the one that starts next. The calls
    /// its hook let go on end with it, and those of the agents at work on
    /// other processes don't.
    pub(super) async fn stop_running(&mut self) {
        self.allowances.retain(|_, allowance| {
            let agent = allowance.agent.as_deref();
            agent.is_some_and(|agent| self.agents.runs_as(agent))
        });
        if let Slot::Running(mut session) = mem::replace(&mut self.session, Slot::Stopped)
            && let Err(error) = session.stop().await
        {
            tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't stop claude cleanly");
        }
    }

    /// `claude` couldn't start, as `failed` says: the turn that waited for it
    /// fails. Agents at work go on, and so does the Task with them.
    pub(super) async fn start_failed(&mut self, failed: Failed) {
        let message = failed.message.clone();
        tracing::warn!(task = %self.task.id(), %message, "claude couldn't start");
        let working = self.is_working();
        self.queued.clear();
        self.turn = Turn::default();
        if working {
            self.fail_turn(failed).await;
        }
        self.agents.keep_endings();
        if self.agents.is_running() {
            self.settle_status();
        } else {
            self.set_status(TaskStatus::Failed { message });
        }
    }

    /// Writes `text` to the running Harness. It counts as unread until
    /// the Harness takes it, even if the write fails or the Harness has
    /// exited. EOF handles the retry or failure. Claude Code keeps its
    /// session once the write succeeds. Codex and Pi wait for its replay.
    pub(super) async fn write_message(&mut self, text: &str) {
        let begins_turn = !self.has_turn();
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        if begins_turn {
            self.ensemblr_restart.begin_turn();
        }
        self.unused_until = None;
        self.turn.failed_result_at = None;
        self.turn.unread.push(text.to_owned());
        if session.has_exited() {
            tracing::info!(task = %self.task.id(), "claude exited before a message reached it");
            return;
        }
        match send_with_memory(&mut self.shared_memory, text, |outbound| async move {
            session.send_user_message(&outbound).await
        })
        .await
        {
            Ok(sent_prefix) => {
                if sent_prefix.is_some() {
                    self.turn.memory_prefix = sent_prefix;
                }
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
    /// of a failed Result with no pending work or subsequent send, and reports
    /// nothing wrong when the user had stopped the turn it exits in.
    /// Unread messages can retry, and messages held after an interrupt
    /// go to the next Harness.
    pub(super) async fn exited(&mut self) {
        let mut session = match mem::replace(&mut self.session, Slot::Stopped) {
            Slot::Running(session) => session,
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
        self.cut_off_agents().await;
        let agent = self.task.harness().agent();
        let (message, crash) = match session.stop().await {
            Ok(exit) => (
                describe_exit(&exit, agent),
                FailureCause::said_last(TurnFailure::Crash { exit: exit.code }, &exit.stderr),
            ),
            Err(error) => {
                let said = describe(&error);
                (
                    format!("{agent} stopped unexpectedly: {said}"),
                    FailureCause::said(TurnFailure::Crash { exit: None }, &said),
                )
            }
        };
        drop(session);
        self.release_places();
        self.refused.clear();
        self.allowances.clear();
        self.stale.widened.clear();
        self.stop_hold.reset();
        tracing::warn!(task = %self.task.id(), %message, "claude exited");
        self.withdraw_prompts().await;
        self.forget_subagents();
        self.close_open_calls(&message).await;
        if self.resend_unread().await {
            return;
        }
        self.note_hand_over();
        self.agents.keep_endings();
        self.queued.clear();
        let was_stopped = self.turn.is_running() && self.turn.interrupting;
        if self.turn.is_running() {
            self.end_unfinished_turn(message.clone(), crash).await;
        }
        let held = mem::take(&mut self.turn.held);
        self.turn = Turn::default();
        if !was_stopped && !settled {
            self.set_status(TaskStatus::Failed { message });
        }
        self.deliver_held(held).await;
        if was_stopped {
            self.settle_status();
        }
    }

    /// Ends the turn whose Harness exited without a result: as interrupted when
    /// the user had stopped it, and else as failed, which `message` says and
    /// `crash` sorts unless the Harness said why before.
    async fn end_unfinished_turn(&mut self, message: String, crash: FailureCause) {
        self.settle_outputs().await;
        if self.turn.interrupting {
            let said = self.turn.heard.recovered();
            self.record_activities(said).await;
            self.finish_turn(TurnOutcome::Interrupted).await;
        } else {
            let failed = self.turn.heard.settle(message, crash);
            self.fail_turn(failed).await;
        }
    }

    /// The Task's agent has read how its agents ended, unless the message that
    /// says so still waits for a Harness, or for the running one to take it.
    pub(super) fn note_hand_over(&mut self) {
        let mut waiting = self.turn.unread.iter().chain(&self.queued);
        if !waiting.any(|text| is_hand_over(text)) {
            self.agents.handed_over();
        }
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
    /// before handling its exit. A hook among them has nobody left to answer,
    /// so it raises no card.
    pub(super) async fn drain_exited(&mut self) {
        let deadline = Instant::now() + WIND_DOWN;
        loop {
            let Slot::Running(session) = &mut self.session else {
                return;
            };
            match timeout_at(deadline, session.next_event()).await {
                Ok(Some(ClaudeEvent::ToolGate(_))) => {}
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
}

/// What a Task says when `agent`'s process ended by itself, as `exit` reports
/// it.
fn describe_exit(exit: &Exit, agent: &str) -> String {
    let detail = plain_text(&exit_summary(exit.code, &exit.stderr));
    format!("{agent} stopped. Send a message to start it again. ({detail})")
}

/// Sends `text` through `send`, adding the pending snapshot to ordinary text.
/// Returns the prefix it put in front, and consumes `pending` only after
/// successful delivery.
pub(super) async fn send_with_memory<E, F: Future<Output = Result<(), E>>>(
    pending: &mut Option<String>,
    text: &str,
    send: impl FnOnce(String) -> F,
) -> Result<Option<String>, E> {
    let prefix = pending
        .as_ref()
        .filter(|_| !text.trim_start().starts_with('/'))
        .map(|memory| format!("{memory}\n\n"));
    let outbound = prefix
        .as_ref()
        .map_or_else(|| text.to_owned(), |prefix| format!("{prefix}{text}"));
    send(outbound).await?;
    if prefix.is_some() {
        *pending = None;
    }
    Ok(prefix)
}

#[cfg(test)]
mod memory_delivery_tests {
    use super::send_with_memory;

    #[tokio::test]
    async fn a_failed_send_and_a_slash_command_leave_the_snapshot_owed() {
        let mut pending = Some("current snapshot".to_owned());
        let failed = send_with_memory(&mut pending, "hello", |text| async move {
            assert_eq!(text, "current snapshot\n\nhello");
            Err::<(), _>("broken pipe")
        })
        .await;
        assert_eq!(failed, Err("broken pipe"));
        send_with_memory(&mut pending, "/help", |text| async move {
            assert_eq!(text, "/help");
            Ok::<(), ()>(())
        })
        .await
        .unwrap();
        assert!(pending.is_some());
        send_with_memory(&mut pending, "retry", |text| async move {
            assert_eq!(text, "current snapshot\n\nretry");
            Ok::<(), ()>(())
        })
        .await
        .unwrap();
        assert!(pending.is_none());
    }
}
