//! Session prompts, turn admission, and the follow-up queue.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::followup::{Disposition, SendHow, on_message};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_harness::{Session, SessionError};
use ensemblr_protocol::{Failure, SessionState};

use super::super::modes;
use super::{Actor, Started, conversation, followup};

impl Actor {
    /// Delivers `message` with its prompt id and optional reset provenance,
    /// following the user's follow-up behaviour unless `how` asks otherwise.
    pub(super) async fn message(
        &mut self,
        message: Message,
        how: SendHow,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<Disposition, Failure> {
        let _admitted = self
            .out
            .shared
            .updates
            .admit_prompt()
            .ok_or(Failure::Unsupported)?;
        if let Some(result) = self.composer_goal(&message, prompt_id).await {
            self.flush_prompt().await?;
            return result;
        }
        let how = if self.slash_message(&message).is_some() {
            SendHow::Queue
        } else {
            how
        };
        let result = self.follow_up(message, how, prompt_id, continued_by).await;
        self.flush_prompt().await?;
        result
    }

    /// Sends `message` with its prompt id and reset provenance through
    /// the disposition selected by `how` and the configured follow-up behaviour.
    pub(super) async fn follow_up(
        &mut self,
        message: Message,
        how: SendHow,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<Disposition, Failure> {
        let mode = self.out.shared.state.user_config().follow_up;
        match on_message(self.out.turn_open, mode, how) {
            Disposition::Start => {
                self.start_turn(message, prompt_id, continued_by).await?;
                Ok(Disposition::Start)
            }
            Disposition::Steer => self.steer(message, prompt_id, false).await,
            Disposition::Queue => {
                self.out.enqueue(&message, prompt_id)?;
                Ok(Disposition::Queue)
            }
            Disposition::Refuse => Err(Failure::TurnRunning),
        }
    }

    /// Delivers `prompt_id` once from the durable queue and removes the row
    /// after the timeline records the same prompt durably.
    pub(super) async fn queued_message(
        &mut self,
        prompt_id: PromptId,
    ) -> Result<Disposition, Failure> {
        let shared = Arc::clone(&self.out.shared);
        let id = self.out.id;
        if self.gate.closing {
            return Err(Failure::SessionClosed { session: id });
        }
        let Some(message) = followup::queued_message(&shared, id, prompt_id, false)? else {
            return Ok(Disposition::Queue);
        };
        let _admitted = shared.updates.admit_prompt().ok_or(Failure::Unsupported)?;
        if followup::recorded(&shared, id, prompt_id)? {
            let _ = self.consume_queued(prompt_id)?;
            return Ok(Disposition::Start);
        }
        self.out.disarm_reset();
        if let Some(result) = self.composer_goal(&message, Some(prompt_id)).await {
            return self.finish_queued(prompt_id, result).await;
        }
        if self.out.turn_open {
            if self.slash_message(&message).is_some() {
                return Ok(Disposition::Queue);
            }
            let result = self.steer(message, Some(prompt_id), true).await;
            return self.finish_queued(prompt_id, result).await;
        }
        if !self.reserve_turn() {
            return Err(Failure::Unsupported);
        }
        crate::power::update(&shared);
        let result = self
            .start_admitted_turn(message, Some(prompt_id), None)
            .await
            .map(|()| Disposition::Start);
        self.finish_queued(prompt_id, result).await
    }

    /// Flushes any recorded prompt before the caller releases update admission.
    async fn flush_prompt(&self) -> Result<(), Failure> {
        let shared = Arc::clone(&self.out.shared);
        tokio::task::spawn_blocking(move || shared.sessions.writer.flush(&shared))
            .await
            .map_err(|error| crate::workspaces::internal(&error))
    }

    /// Removes `prompt_id` from the queue once its timeline row survived the flush.
    async fn finish_queued(
        &self,
        prompt_id: PromptId,
        result: Result<Disposition, Failure>,
    ) -> Result<Disposition, Failure> {
        self.flush_prompt().await?;
        if followup::recorded(&self.out.shared, self.out.id, prompt_id)? {
            let _ = self.consume_queued(prompt_id)?;
        }
        result
    }

    /// Consumes this actor's queued `prompt_id` and publishes the new queue.
    fn consume_queued(&self, prompt_id: PromptId) -> Result<Option<Message>, Failure> {
        let message = followup::queued_message(&self.out.shared, self.out.id, prompt_id, true)?;
        self.out.publish_queue();
        Ok(message)
    }

    /// Starts a turn for `message` using its optional prompt and continuation IDs.
    /// Refuses the request while update admission is closed.
    pub(super) async fn start_turn(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<(), Failure> {
        let _admitted = self
            .out
            .shared
            .updates
            .admit_prompt()
            .ok_or(Failure::Unsupported)?;
        if !self.reserve_turn() {
            return Err(Failure::Unsupported);
        }
        crate::power::update(&self.out.shared);
        let result = self
            .start_admitted_turn(message, prompt_id, continued_by)
            .await;
        self.flush_prompt().await?;
        result
    }

    /// Records `message` as the prompt of an admitted turn, then sends the
    /// Harness its prompt, attachments in place. A send that fails holds
    /// the queue.
    ///
    /// Phase 11: the turn's checkpoint is taken first, so the agent's first
    /// edit can't race it (a failed one never holds the turn back: a
    /// notice says so), then the preamble the Session's modes, plan,
    /// linked directories and a restore make goes before the prompt.
    async fn start_admitted_turn(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<(), Failure> {
        self.out.disarm_reset();
        self.out.turn += 1;
        self.out.turn_open = true;
        conversation::turn(&self.out.shared, self.out.id, true);
        let turn = TurnId::from_uuid(uuid::Uuid::now_v7());
        let (shared, workspace, id) = (
            Arc::clone(&self.out.shared),
            self.out.workspace,
            self.out.id,
        );
        let checkpoint = crate::checkpoints::capture(&shared, workspace, id, turn).await;
        let slash = self.slash_message(&message);
        let preamble = if slash.is_some() {
            let _ = modes::starting_turn(&shared, id);
            None
        } else {
            modes::preamble(&shared, id)
        };
        let prompt = message.compose();
        let text = if slash.is_some() {
            prompt
        } else {
            ensemblr_policy::brief::compose_turn(preamble.as_deref(), &prompt)
        };
        let sent = self.session.send_user_message(&text).await;
        if sent.is_ok()
            && let Some(clear) = slash
        {
            self.activity.clear_sent = clear;
        }
        let started = Started {
            linked: crate::links::dirs(&shared, id),
            checkpoint: checkpoint.as_ref().ok().copied().flatten(),
            prompt_id,
            continued_by,
        };
        self.out.prompt(message, false, started).await;
        if let Err(problem) = checkpoint {
            let notice = SessionNotice::CheckpointFailed { problem };
            self.out
                .record(
                    EntryKind::Notice {
                        notice,
                        detail: None,
                    },
                    None,
                )
                .await;
        }
        if let Err(error) = sent {
            self.out.turn_open = false;
            self.update_power();
            conversation::turn(&self.out.shared, self.out.id, false);
            self.out.park();
            let failure = self.activity_failure::<()>(&error, true);
            if self.activity.view.stale {
                self.publish_activity();
            }
            self.clear_status();
            return failure;
        }
        self.start_silence();
        Ok(())
    }

    /// Sends `message` into the turn that runs. A Harness that can't take
    /// it now (Codex in a turn it can't steer) gets it as the next turn,
    /// with a notice that says so. A previously queued message keeps its row.
    async fn steer(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
        queued: bool,
    ) -> Result<Disposition, Failure> {
        match self.session.steer(&message.compose()).await {
            Ok(()) => {
                let started = Started {
                    linked: crate::links::dirs(&self.out.shared, self.out.id),
                    checkpoint: None,
                    prompt_id,
                    continued_by: None,
                };
                self.out.prompt(message, true, started).await;
                conversation::steered(&self.out.shared, self.out.id);
                Ok(Disposition::Steer)
            }
            Err(SessionError::Refused(reason)) => {
                tracing::info!(session = %self.out.id, %reason, "a Steer went into the queue");
                if !queued {
                    self.out.enqueue(&message, prompt_id)?;
                }
                let notice = SessionNotice::SteerQueued;
                self.out
                    .record(
                        EntryKind::Notice {
                            notice,
                            detail: None,
                        },
                        None,
                    )
                    .await;
                Ok(Disposition::Queue)
            }
            Err(error) => {
                tracing::warn!(session = %self.out.id, %error, "couldn't steer a Session");
                Err(self.live_request_failed(&error))
            }
        }
    }

    /// Steers `text`, a mode's blocks, into the turn that runs, set apart as
    /// a preamble; the timeline has the mode change's notice already. With
    /// no turn running nothing is sent: the next turn's preamble has them.
    /// A Harness that can't take it now gets it at the next turn the same
    /// way.
    pub(super) async fn brief(&mut self, text: &str) {
        if !self.out.turn_open {
            return;
        }
        let text = ensemblr_policy::brief::compose_turn(Some(text), "");
        if let Err(error) = self.session.steer(&text).await {
            tracing::info!(session = %self.out.id, %error, "a mode change waits for the next turn");
        }
    }

    /// Stops the turn that runs, if one does, and holds the queue.
    pub(super) async fn interrupt(&mut self) -> Result<(), Failure> {
        self.out.park();
        self.interrupt_turn().await
    }

    /// Whether a user turn or a Harness-started turn is active.
    pub(super) fn turn_running(&self) -> bool {
        self.out.turn_open || self.out.state == SessionState::Running
    }

    /// Interrupts the current turn, leaving the follow-up queue alone.
    pub(super) async fn interrupt_turn(&mut self) -> Result<(), Failure> {
        if !self.turn_running() {
            return Ok(());
        }
        if let Err(error) = self.session.interrupt().await {
            return self.interrupt_failed(&error);
        }
        self.out.normalizer.interrupting();
        Ok(())
    }

    /// Starts the next queued message, if no turn runs, the queue isn't
    /// held and no plan waits for the user, who answers it first, as a
    /// message sent now would be refused. The update gate reserves the
    /// turn before SQLite takes the row. An empty or failed take restores
    /// the running status from the turn and its background activity.
    pub(super) async fn drain(&mut self) {
        self.drain_on_update = false;
        let waiting = self
            .out
            .feed
            .detail()
            .queue
            .first()
            .is_some_and(|next| !next.parked);
        if self.out.turn_open
            || !waiting
            || modes::check_send(&self.out.shared, self.out.id).is_err()
        {
            return;
        }
        let shared = &self.out.shared;
        let id = self.out.id;
        if let Some(prompt) = self
            .out
            .feed
            .detail()
            .queue
            .first()
            .and_then(|queued| queued.prompt_id)
        {
            if matches!(self.queued_message(prompt).await, Err(Failure::Unsupported)) {
                self.drain_on_update = true;
            }
            return;
        }
        let Some(_admitted) = shared.updates.admit_prompt() else {
            self.drain_on_update = true;
            return;
        };
        if !self.reserve_turn() {
            self.drain_on_update = true;
            return;
        }
        match followup::take_next(shared, id) {
            Ok(Some((message, prompt_id))) => {
                crate::power::update(shared);
                self.out.publish_queue();
                let _failed = self.start_admitted_turn(message, prompt_id, None).await;
                let _ = self.flush_prompt().await;
            }
            Ok(None) => self.update_power(),
            Err(failure) => {
                self.update_power();
                tracing::warn!(session = %self.out.id, ?failure, "couldn't read a Session's queue");
            }
        }
    }

    /// Marks this Session as running under update admission and returns whether it was reserved.
    fn reserve_turn(&self) -> bool {
        let shared = &self.out.shared;
        let id = self.out.id;
        let modes = &shared.agent.modes;
        let fallback = if modes.facts(id).is_none() {
            let Some(facts) = modes::read_facts(shared, id) else {
                return false;
            };
            Some(facts)
        } else {
            None
        };
        shared.updates.before_turn(|| {
            if let Some(facts) = fallback {
                modes.put(
                    id,
                    modes::Facts {
                        running: true,
                        ..facts
                    },
                );
            } else {
                modes.change(id, |facts| facts.running = true);
            }
        })
    }
}
