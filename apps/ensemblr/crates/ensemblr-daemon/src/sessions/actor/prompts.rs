//! Session prompts, turn admission, and the follow-up queue.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::followup::{Disposition, SendHow, on_message};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry, TimelineSeq};
use ensemblr_harness::{Session, SessionError};
use ensemblr_protocol::{Failure, SessionState};

use super::super::modes;
use super::{Actor, Publisher, Started, conversation, followup};
use crate::store::TimelineRow;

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
        if let Some(prompt_id) = prompt_id
            && followup::recorded(&self.out.shared, self.out.id, prompt_id)?
        {
            return Ok(Disposition::Start);
        }
        if let Some(result) = self.composer_goal(&message, prompt_id).await {
            return result;
        }
        let how = if self.slash_message(&message).is_some() {
            SendHow::Queue
        } else {
            how
        };
        self.follow_up(message, how, prompt_id, continued_by).await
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
            return self.finish_queued(prompt_id, result);
        }
        if self.out.turn_open {
            if self.slash_message(&message).is_some() {
                return Ok(Disposition::Queue);
            }
            let result = self.steer(message, Some(prompt_id), true).await;
            return self.finish_queued(prompt_id, result);
        }
        if !self.reserve_turn() {
            return Err(Failure::Unsupported);
        }
        crate::power::update(&shared);
        let result = self
            .start_admitted_turn(message, Some(prompt_id), None)
            .await
            .map(|()| Disposition::Start);
        self.finish_queued(prompt_id, result)
    }

    /// Removes `prompt_id` from the queue once its timeline row is durable.
    fn finish_queued(
        &self,
        prompt_id: PromptId,
        result: Result<Disposition, Failure>,
    ) -> Result<Disposition, Failure> {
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
        self.start_admitted_turn(message, prompt_id, continued_by)
            .await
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
        let turn_number = self.out.turn + 1;
        let turn = TurnId::from_uuid(uuid::Uuid::now_v7());
        let (shared, workspace, id) = (
            Arc::clone(&self.out.shared),
            self.out.workspace,
            self.out.id,
        );
        let checkpoint = crate::checkpoints::capture(&shared, workspace, id, turn).await;
        let started = Started {
            linked: crate::links::dirs(&shared, id),
            checkpoint: checkpoint.as_ref().ok().copied().flatten(),
            prompt_id,
            continued_by,
        };
        let prompt = message.compose();
        let slash = self.slash_message(&message);
        if let Err(error) = self.out.prompt(message, false, turn_number, started).await {
            conversation::turn(&shared, id, false);
            self.update_power();
            return Err(error);
        }
        self.out.turn = turn_number;
        self.out.turn_open = true;
        conversation::turn(&shared, id, true);
        let preamble = if slash.is_some() {
            let _ = modes::starting_turn(&shared, id);
            None
        } else {
            modes::preamble(&shared, id)
        };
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
        let text = message.compose();
        let started = Started {
            linked: crate::links::dirs(&self.out.shared, self.out.id),
            checkpoint: None,
            prompt_id,
            continued_by: None,
        };
        let kind = user_prompt(message.clone(), true, started);
        let (entry, bytes) = self.out.persist_prompt(kind, self.out.turn).await?;
        match self.session.steer(&text).await {
            Ok(()) => {
                self.out.publish_prompt(entry, bytes);
                self.out.unkept.push(self.out.seq);
                conversation::steered(&self.out.shared, self.out.id);
                Ok(Disposition::Steer)
            }
            Err(SessionError::Refused(reason)) => {
                let shared = Arc::clone(&self.out.shared);
                let id = self.out.id;
                let seq = entry.seq.0;
                if let Err(error) = tokio::task::spawn_blocking(move || {
                    shared.state.store().forget_refused_steer(id, seq)
                })
                .await
                .map_err(|error| prompt_write_failed(&error))
                .and_then(|result| result.map_err(|error| prompt_write_failed(&error)))
                {
                    self.out.publish_prompt(entry, bytes);
                    return Err(error);
                }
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
                self.out.publish_prompt(entry, bytes);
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
    /// message sent now would be refused. A legacy row gets an id before
    /// going through the same admission and delivery as other prompts.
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
        let Some(_admitted) = self.out.shared.updates.admit_prompt() else {
            self.drain_on_update = true;
            return;
        };
        let mut prompt = self.first_queued_id();
        if prompt.is_none() {
            if let Err(error) = followup::name_legacy(&self.out.shared, self.out.id) {
                tracing::warn!(session = %self.out.id, %error, "couldn't name the queued prompt");
                return;
            }
            self.out.publish_queue();
            prompt = self.first_queued_id();
        }
        if let Some(prompt) = prompt
            && matches!(self.queued_message(prompt).await, Err(Failure::Unsupported))
        {
            self.drain_on_update = true;
        }
    }

    /// Returns the first unparked row's id, once its id has been saved.
    fn first_queued_id(&self) -> Option<PromptId> {
        self.out
            .feed
            .detail()
            .queue
            .first()
            .filter(|queued| !queued.parked)
            .and_then(|queued| queued.prompt_id)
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

impl Publisher {
    /// Records the user's prompt in the turn that runs now: as they wrote
    /// it, with its attachments, never the composed prompt. A blank one
    /// isn't recorded: a turn Approve starts (phase 11) shows its decision
    /// instead.
    async fn prompt(
        &mut self,
        message: Message,
        steered: bool,
        turn: u32,
        started: Started,
    ) -> Result<(), Failure> {
        if message.is_blank() {
            return Ok(());
        }
        let kind = user_prompt(message, steered, started);
        self.commit_prompt(kind, turn).await?;
        self.unkept.push(self.seq);
        Ok(())
    }

    /// Records a locally handled composer command and its prompt id without
    /// adding it to the Harness's branch points.
    pub(super) async fn command_prompt(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
    ) -> Result<(), Failure> {
        self.commit_prompt(
            EntryKind::UserPrompt {
                text: message.text,
                tokens: message.tokens,
                tray: message.tray,
                steered: false,
                linked: Vec::new(),
                checkpoint: None,
                prompt_id,
                continued_by: None,
            },
            self.turn,
        )
        .await
    }

    /// Commits the prompt `kind` in `turn` before publishing it or sending it to a Harness.
    async fn commit_prompt(&mut self, kind: EntryKind, turn: u32) -> Result<(), Failure> {
        let (entry, bytes) = self.persist_prompt(kind, turn).await?;
        self.publish_prompt(entry, bytes);
        Ok(())
    }

    /// Writes the prompt in `turn` and returns its entry and size for later publication.
    async fn persist_prompt(
        &self,
        kind: EntryKind,
        turn: u32,
    ) -> Result<(TimelineEntry, usize), Failure> {
        let seq = self.seq + 1;
        let entry = TimelineEntry {
            seq: TimelineSeq(seq),
            turn,
            at: chrono::Utc::now().timestamp_millis(),
            parent_call: None,
            kind: self.redact_entry_detail(kind),
        };
        let row = TimelineRow::new(self.id, &entry).map_err(|error| prompt_write_failed(&error))?;
        let bytes = row.bytes();
        let shared = Arc::clone(&self.shared);
        tokio::task::spawn_blocking(move || {
            shared.sessions.writer.flush(&shared);
            shared.state.store().append_prompt(&row)
        })
        .await
        .map_err(|error| prompt_write_failed(&error))?
        .map_err(|error| prompt_write_failed(&error))?;
        Ok((entry, bytes))
    }

    /// Publishes a committed prompt `entry` with its encoded size.
    fn publish_prompt(&mut self, entry: TimelineEntry, bytes: usize) {
        self.seq = entry.seq.0;
        crate::metrics::add(&self.shared.metrics.entries_stored, 1);
        crate::metrics::add(&self.shared.metrics.store_commits, 1);
        crate::review::entry_seen(&self.shared, self.workspace, &entry.kind);
        self.feed.entry(&self.shared.live.hub, entry, None, bytes);
    }
}

/// Records the detail of a failed prompt commit and returns its wire error.
fn prompt_write_failed(error: &impl std::fmt::Display) -> Failure {
    tracing::warn!(%error, "couldn't save the prompt");
    Failure::PromptNotSaved
}

/// Builds the timeline kind for a user's `message` with its delivery metadata.
fn user_prompt(message: Message, steered: bool, started: Started) -> EntryKind {
    let Message { text, tokens, tray } = message;
    EntryKind::UserPrompt {
        text,
        steered,
        tokens,
        tray,
        linked: started.linked,
        checkpoint: started.checkpoint,
        prompt_id: started.prompt_id,
        continued_by: started.continued_by,
    }
}
