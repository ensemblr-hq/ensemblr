//! Session prompts, turn admission, and the follow-up queue.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::followup::{Disposition, SendHow, on_message};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry, TimelineSeq, TurnFailure};
use ensemblr_harness::SessionError;
use ensemblr_protocol::{AgentFailure, Failure, SessionState};
use ensemblr_update::daemon::Admitted;

use super::super::modes;
use super::{Actor, Publisher, Started, conversation, followup};
use crate::control::bridge::TurnEnd;
use crate::sessions::normalize;
use crate::sessions::opening;
use crate::state::lock;
use crate::store::TimelineRow;

impl Actor {
    /// Delivers `message` with its prompt id and optional reset provenance,
    /// following the user's follow-up behaviour unless `how` asks otherwise.
    /// The caller answers for one sent again under its id
    /// ([`Self::sent_before`]).
    pub(super) async fn message(
        &mut self,
        message: Message,
        how: SendHow,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<Disposition, Failure> {
        let admitted = self
            .out
            .shared
            .updates
            .admit()
            .ok_or(Failure::UpdateInProgress)?;
        if let Some(result) = self.composer_goal(&message, prompt_id, &admitted).await {
            return result;
        }
        let how = if self.slash_message(&message).is_some() {
            SendHow::Queue
        } else {
            how
        };
        self.follow_up(message, how, prompt_id, continued_by, Some(&admitted))
            .await
    }

    /// What became of the message sent as `prompt_id` before, whose sender
    /// may have lost the answer: the timeline or the queue has it. `None` when
    /// neither does. The queue is read before the takes, since a take ends its
    /// row before it is remembered.
    ///
    /// # Errors
    ///
    /// [`AgentFailure::QueuedMessageTaken`] when it was taken out of the queue
    /// to edit, or a store failure.
    pub(super) fn sent_before(&self, prompt_id: PromptId) -> Result<Option<Disposition>, Failure> {
        let session = self.out.id;
        if followup::recorded(&self.out.shared, session, prompt_id)? {
            return Ok(Some(Disposition::Start));
        }
        if self.is_queued(prompt_id)? {
            return Ok(Some(Disposition::Queue));
        }
        if lock(&self.out.feed.takes).any(prompt_id) {
            return Err(Failure::Agent(AgentFailure::QueuedMessageTaken { session }));
        }
        Ok(None)
    }

    /// Sends `message` with its prompt id and reset provenance through
    /// the disposition selected by `how` and the configured follow-up behaviour.
    /// While a Clear has the Session, what would start or steer a turn queues;
    /// behind an older message the queue holds, it waits for Resume with it.
    /// A message that reaches the actor while a plan waits queues behind the
    /// review, whatever `how` says: an idle Session's sends are refused before
    /// it, so this one passed while a turn ran or before the plan came.
    pub(super) async fn follow_up(
        &mut self,
        message: Message,
        how: SendHow,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
        admission: Option<&Admitted>,
    ) -> Result<Disposition, Failure> {
        self.check_command(&message).await?;
        let mode = self.out.shared.state.user_config().follow_up;
        let disposition = match on_message(self.out.turn_open, mode, how) {
            Disposition::Start | Disposition::Steer
                if modes::check_send(&self.out.shared, self.out.id).is_err() =>
            {
                Disposition::Queue
            }
            Disposition::Refuse => Disposition::Refuse,
            _ if self.stop_hold.winding_down() => {
                return self.send_after_run(&message, prompt_id, continued_by);
            }
            Disposition::Start | Disposition::Steer if self.clear_holds() => Disposition::Queue,
            disposition => disposition,
        };
        match disposition {
            Disposition::Start => {
                self.start_turn(message, prompt_id, continued_by, admission)
                    .await?;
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
        let admitted = self
            .out
            .shared
            .updates
            .admit()
            .ok_or(Failure::UpdateInProgress)?;
        self.send_claimed(prompt_id, None, &admitted).await
    }

    /// Sends the current text of `prompt_id` under its existing `admission`,
    /// as the automatic continue `continued_by` armed when it is one.
    /// A blank message (Approve with no draft) records no prompt, so it
    /// leaves the queue once its turn starts rather than when the timeline
    /// has it, which would never come and would start it again.
    pub(super) async fn send_claimed(
        &mut self,
        prompt_id: PromptId,
        continued_by: Option<ContinueBy>,
        admission: &Admitted,
    ) -> Result<Disposition, Failure> {
        let shared = Arc::clone(&self.out.shared);
        let id = self.out.id;
        if self.gate.closing {
            return Err(Failure::SessionClosed { session: id });
        }
        let Some((message, _claim)) = followup::claim(&shared, &self.out.feed, prompt_id)? else {
            return Ok(Disposition::Queue);
        };
        self.delivering = Some(prompt_id);
        if followup::recorded(&shared, id, prompt_id)? {
            let _ = self.consume_queued(prompt_id)?;
            return Ok(Disposition::Start);
        }
        if let Err(refusal) = self.check_command(&message).await {
            self.out.park();
            return Err(refusal);
        }
        self.out.disarm_reset();
        if self.stop_hold.winding_down() || self.clear_holds() {
            self.send_queued_after_run(prompt_id, continued_by);
            return Ok(Disposition::Queue);
        }
        if let Some(result) = self
            .composer_goal(&message, Some(prompt_id), admission)
            .await
        {
            if result.as_ref().is_err_and(|error| {
                !matches!(
                    error,
                    Failure::PromptNotSaved
                        | Failure::Agent(AgentFailure::PlanReviewPending { .. })
                )
            }) {
                self.out.park();
            }
            return self.finish_queued(prompt_id, result);
        }
        if self.out.turn_open {
            if self.slash_message(&message).is_some() {
                return Ok(Disposition::Queue);
            }
            let result = self.steer(message, Some(prompt_id), true).await;
            return self.finish_queued(prompt_id, result);
        }
        let blank = message.is_blank();
        let result = self
            .start_turn(message, Some(prompt_id), continued_by, Some(admission))
            .await
            .map(|()| Disposition::Start);
        if blank && result.is_ok() {
            let _ = self.consume_queued(prompt_id)?;
            return result;
        }
        self.finish_queued(prompt_id, result)
    }

    /// Refuses `message` before it is sent or queued when it opens with a
    /// bundled Factory command this Session's Harness can't run.
    ///
    /// The command and why it wasn't sent are recorded as a notice, since a
    /// queued message and a pickup's first one have no one waiting to read
    /// the returned [`Failure::CommandUnavailable`]. The prompt stays
    /// unrecorded, so a retry isn't taken for delivered. A Session still
    /// starting goes idle: no turn will move it, and `Starting` counts
    /// against a pickup's limit.
    async fn check_command(&mut self, message: &Message) -> Result<(), Failure> {
        let typed = opening::typed(message);
        let Some(command) = self.session.unavailable_command(&typed) else {
            return Ok(());
        };
        let command = command.to_owned();
        let notice = SessionNotice::CommandUnavailable {
            command: command.clone(),
        };
        let entry = EntryKind::Notice {
            notice,
            detail: None,
        };
        self.out.record(entry, None).await;
        if self.out.state == SessionState::Starting && !self.turn_running() {
            self.apply(normalize::Change::State(SessionState::Idle))
                .await;
        }
        Err(Failure::CommandUnavailable { command })
    }

    /// `prompt_id` if it names the claimed message being delivered, so a
    /// plain send that reuses a queued row's id leaves its claim alone.
    fn claimed(&self, prompt_id: Option<PromptId>) -> Option<PromptId> {
        prompt_id.filter(|id| self.delivering == Some(*id))
    }

    /// Removes `prompt_id` from the queue once its timeline row is durable.
    fn finish_queued(
        &self,
        prompt_id: PromptId,
        result: Result<Disposition, Failure>,
    ) -> Result<Disposition, Failure> {
        if matches!(
            &result,
            Err(Failure::Agent(AgentFailure::PlanToolDisconnected { .. }))
        ) {
            self.out.park();
        }
        if matches!(result, Err(Failure::PromptNotSaved)) {
            return result;
        }
        if followup::recorded(&self.out.shared, self.out.id, prompt_id)? {
            let _ = self.consume_queued(prompt_id)?;
        }
        result
    }

    /// Consumes this actor's queued `prompt_id`, releases its claim and publishes the queue.
    /// Returns the removed message, or `None` when the row was already absent.
    ///
    /// # Errors
    /// Returns a store failure when the queued message cannot be read or removed.
    fn consume_queued(&self, prompt_id: PromptId) -> Result<Option<Message>, Failure> {
        let message = followup::queued_message(&self.out.shared, self.out.id, prompt_id, true)?;
        conversation::prompt_removed(&self.out.shared, self.out.id, prompt_id, true);
        self.out
            .shared
            .control
            .bridge
            .started
            .release(self.out.id, prompt_id);
        self.out.publish_queue();
        Ok(message)
    }

    /// Starts a turn for `message` using its optional prompt and continuation IDs.
    /// A planning message without the plan tool is refused before delivery
    /// ([`Self::refuse_plan`]).
    pub(super) async fn start_turn(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
        admission: Option<&Admitted>,
    ) -> Result<(), Failure> {
        modes::check_send(&self.out.shared, self.out.id)?;
        if modes::plans(&self.out.shared, self.out.id) && !self.plan_tool_connected().await {
            return Err(self.refuse_plan(&message, prompt_id).await);
        }
        self.start_ready_turn(message, prompt_id, continued_by, admission, true)
            .await
    }

    /// Sends Claude's goal Clear under `admission`, also during plan review.
    pub(super) async fn start_clear(
        &mut self,
        prompt_id: Option<PromptId>,
        admission: Option<&Admitted>,
    ) -> Result<(), Failure> {
        self.start_ready_turn(
            Message::text("/goal clear"),
            prompt_id,
            None,
            admission,
            false,
        )
        .await
    }

    /// Reserves `message` with its prompt and continuation IDs under `admission`.
    /// Only goal Clear disables `check_plan` before delivery.
    async fn start_ready_turn(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
        admission: Option<&Admitted>,
        check_plan: bool,
    ) -> Result<(), Failure> {
        let owned;
        let _admission = if let Some(admission) = admission {
            admission
        } else {
            owned = self
                .out
                .shared
                .updates
                .admit()
                .ok_or(Failure::UpdateInProgress)?;
            &owned
        };
        if !self.reserve_turn() {
            return Err(Failure::UpdateInProgress);
        }
        crate::power::update(&self.out.shared);
        self.start_admitted_turn(message, prompt_id, continued_by, check_plan)
            .await
    }

    /// Records `message` as the prompt of an admitted turn, then sends the
    /// Harness its prompt, attachments in place. If `check_plan` is set,
    /// a plan submitted during preparation keeps the prompt unsent.
    /// A send that fails holds the queue.
    ///
    /// Phase 11: the turn's checkpoint is taken first, so the agent's first
    /// edit can't race it (a failed one never holds the turn back: a
    /// notice says so), then the preamble the Session's modes, plan,
    /// linked directories and a restore make goes before the prompt.
    ///
    /// A Concierge claim held for `prompt_id` briefs `message` here and is
    /// committed once the Harness takes it (ADR 0256). The Continue at reset
    /// switch goes only once the turn is open, so a Session that continues by
    /// itself is at work throughout.
    /// An accepted `/clear` owes the next ordinary turn the memory index again;
    /// the Harness drivers expose no common conversation-cleared event.
    /// `continued_by` records reset continuation provenance. Returns success once
    /// the prepared prompt is settled and the Harness has accepted the turn.
    ///
    /// # Errors
    /// Returns preparation, plan-review, prompt-storage or Harness delivery failures.
    async fn start_admitted_turn(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
        check_plan: bool,
    ) -> Result<(), Failure> {
        let turn_number = self.out.turn + 1;
        let turn = TurnId::from_uuid(uuid::Uuid::now_v7());
        let (shared, workspace, id) = (
            Arc::clone(&self.out.shared),
            self.out.workspace,
            self.out.id,
        );
        let checkpoint = crate::checkpoints::capture(&shared, workspace, id, turn).await;
        let message = shared
            .control
            .bridge
            .started
            .briefed(id, self.claimed(prompt_id), message);
        let started = Started {
            linked: crate::links::dirs(&shared, id),
            checkpoint: checkpoint.as_ref().ok().copied().flatten(),
            prompt_id,
            continued_by,
        };
        let prompt = message.compose();
        let slash = self.slash_message(&message);
        let clears_context = opening::typed(&message).trim() == "/clear";
        let opening = opening::of(&shared, workspace, id, turn_number, &message);
        let pending = self
            .prepare_turn_prompt(message.clone(), started, turn_number, check_plan)
            .await?;
        self.out.turn = turn_number;
        self.out.turn_open = true;
        self.activity.clear_turn = slash == Some(true);
        conversation::turn(&shared, id, true);
        self.out.disarm_reset();
        let (text, preamble, indexed) = if slash.is_some() || clears_context {
            let _ = modes::starting_turn(&shared, id);
            (prompt, modes::Preamble::default(), false)
        } else {
            let preamble = modes::preamble(&shared, id, prompt_id).await;
            let base = preamble.text.clone();
            let (context, indexed) = if opening::is_command(&message) {
                (base, false)
            } else {
                self.memory.added(&shared, id, workspace, base)
            };
            let text = opening::turn_text(opening.as_ref(), context.as_deref(), &message);
            (text, preamble, indexed)
        };
        let sent = self.session.send_user_message(&text).await;
        if sent.is_ok() {
            conversation::accepted(&shared, id, prompt_id, self.out.turn);
            self.stop_hold.release();
            crate::control::bridge::commit(&shared, id, self.claimed(prompt_id));
            if let Some(clear) = slash {
                self.activity.clear_sent = clear;
            }
            if clears_context {
                self.memory = self.memory.forgotten();
            }
            if preamble.approval {
                crate::plans::delivered(&shared, id);
            }
            if !opening::is_command(&message) {
                preamble.told(&shared, id);
                self.memory = self.memory.told(indexed);
            }
        }
        let settled = self.out.settle_prompt(pending, sent.as_ref().err()).await;
        match &settled {
            Ok(true) if sent.is_ok() => self.out.unkept.push(self.out.seq),
            Ok(false) if sent.as_ref().err().is_some_and(undelivered) => self.out.turn -= 1,
            _ => {}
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
            self.out.close_turn(TurnEnd::Silent);
            self.out.park();
            let failure = self.activity_failure::<()>(&error, true);
            if self.activity.view.stale {
                self.publish_activity();
            }
            self.clear_status();
            settled?;
            return failure;
        }
        settled?;
        self.start_silence();
        Ok(())
    }

    /// Persists `message` with its `started` facts and `turn_number`.
    /// Returns the unpublished record and, with `check_plan`, discards it
    /// if a plan awaits review. On refusal, releases the turn reservation.
    async fn prepare_turn_prompt(
        &mut self,
        message: Message,
        started: Started,
        turn_number: u32,
        check_plan: bool,
    ) -> Result<Option<(TimelineEntry, usize)>, Failure> {
        let pending = if message.is_blank() {
            None
        } else {
            let kind = user_prompt(message, false, started);
            match self.out.persist_prompt(kind, turn_number).await {
                Ok(entry) => Some(entry),
                Err(error) => {
                    conversation::turn(&self.out.shared, self.out.id, false);
                    self.update_power();
                    return Err(error);
                }
            }
        };
        if check_plan && let Err(error) = modes::check_send(&self.out.shared, self.out.id) {
            conversation::turn(&self.out.shared, self.out.id, false);
            self.update_power();
            if let Some(pending) = pending {
                self.out.discard_prepared(pending).await?;
            }
            return Err(error);
        }
        Ok(pending)
    }
}

impl Actor {
    /// Steers `message` with its optional prompt ID. A temporary refusal
    /// queues it for another turn or leaves it in place if already `queued`.
    /// A Concierge claim held for `prompt_id` briefs what is steered and is
    /// committed once the Harness takes it; the queue keeps `message` without
    /// the brief (ADR 0256).
    async fn steer(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
        queued: bool,
    ) -> Result<Disposition, Failure> {
        modes::check_send(&self.out.shared, self.out.id)?;
        if modes::plans(&self.out.shared, self.out.id) && !self.plan_tool_connected().await {
            return Err(self.plan_tool_disconnected(queued));
        }
        let briefed = self.out.shared.control.bridge.started.briefed(
            self.out.id,
            self.claimed(prompt_id),
            message.clone(),
        );
        let text = opening::turn_text(None, None, &briefed);
        let started = Started {
            linked: crate::links::dirs(&self.out.shared, self.out.id),
            checkpoint: None,
            prompt_id,
            continued_by: None,
        };
        let kind = user_prompt(briefed, true, started);
        let pending = self.out.persist_prompt(kind, self.out.turn).await?;
        if let Err(error) = modes::check_send(&self.out.shared, self.out.id) {
            self.out.discard_prepared(pending).await?;
            return Err(error);
        }
        let sent = self.session.steer(&text).await;
        if sent.is_ok() {
            conversation::accepted(&self.out.shared, self.out.id, prompt_id, self.out.turn);
        }
        if let Err(SessionError::Refused(reason)) = &sent {
            tracing::info!(session = %self.out.id, %reason, "a Steer went into the queue");
            self.out
                .defer_steer(pending, message, prompt_id, queued)
                .await?;
            return Ok(Disposition::Queue);
        }
        self.out
            .settle_prompt(Some(pending), sent.as_ref().err())
            .await?;
        if let Err(error) = sent {
            tracing::warn!(session = %self.out.id, %error, "couldn't steer a Session");
            return Err(self.live_request_failed(&error));
        }
        crate::control::bridge::commit(&self.out.shared, self.out.id, self.claimed(prompt_id));
        self.stop_hold.release();
        self.out.unkept.push(self.out.seq);
        conversation::steered(&self.out.shared, self.out.id);
        Ok(Disposition::Steer)
    }

    /// Steers `text`, a mode's blocks, into the turn that runs, set apart as
    /// a preamble; the timeline has the mode change's notice already. With
    /// no turn running nothing is sent: the next turn's preamble has them.
    /// A Harness that can't take it now gets it at the next turn the same
    /// way.
    pub(super) async fn brief(&mut self, text: &str) {
        if !self.out.turn_open || self.stop_hold.winding_down() {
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
    /// message sent now would be refused. Nobody waits for the answer, so a
    /// refusal is recorded. An outdated process hands it to a new one.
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
        if self.outdated {
            self.handing_over = self.handing_over.or_else(|| self.first_queued_id());
            return;
        }
        let Some(admitted) = self.out.shared.updates.admit() else {
            self.drain_on_update = true;
            return;
        };
        let mut prompt = self.first_queued_id();
        while let Some(id) = prompt {
            let result = self.send_claimed(id, None, &admitted).await;
            self.say_undelivered(&result).await;
            if matches!(result, Err(Failure::UpdateInProgress)) {
                self.drain_on_update = true;
            }
            if result.is_err() || self.out.turn_open {
                break;
            }
            prompt = self.first_queued_id().filter(|next| *next != id);
        }
    }

    /// Returns the first unparked row's id, once its id has been saved.
    pub(super) fn first_queued_id(&self) -> Option<PromptId> {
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
        if shared.updates.is_stopping() {
            return false;
        }
        {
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
        }
        true
    }
}

impl Publisher {
    /// Atomically removes a refused Steer's prepared entry and queues its
    /// `message` with `prompt_id` if it was not already `queued`.
    async fn defer_steer(
        &mut self,
        (entry, bytes): (TimelineEntry, usize),
        message: Message,
        prompt_id: Option<PromptId>,
        queued: bool,
    ) -> Result<(), Failure> {
        let shared = Arc::clone(&self.shared);
        let session = self.id;
        let seq = entry.seq.0;
        let result = tokio::task::spawn_blocking(move || {
            if queued {
                shared
                    .state
                    .store()
                    .forget_unsent_prompt(session, seq, |_| Ok(()))
                    .map_err(|error| prompt_write_failed(&error))
            } else {
                followup::queue_refused_steer(&shared, session, seq, &message, prompt_id)
                    .map_err(|error| prompt_write_failed(&error))
            }
        })
        .await
        .map_err(|error| prompt_write_failed(&error))
        .and_then(std::convert::identity);
        if let Err(error) = result {
            self.publish_prompt(entry, bytes);
            return Err(error);
        }
        if !queued {
            self.publish_queue();
        }
        self.record(
            EntryKind::Notice {
                notice: SessionNotice::SteerQueued,
                detail: None,
            },
            None,
        )
        .await;
        Ok(())
    }

    /// Publishes a pending entry and returns true, or removes it after a definite
    /// delivery failure and returns false. An uncertain delivery keeps the row
    /// and records a visible failure. A cleanup error leaves a visible record.
    pub(super) async fn settle_prompt(
        &mut self,
        pending: Option<(TimelineEntry, usize)>,
        error: Option<&SessionError>,
    ) -> Result<bool, Failure> {
        let Some((entry, bytes)) = pending else {
            return Ok(false);
        };
        if error.is_some_and(undelivered) {
            self.discard_prepared((entry, bytes)).await?;
            return Ok(false);
        }
        self.publish_prompt(entry, bytes);
        if error.is_some() {
            self.record(
                EntryKind::Failure {
                    failure: TurnFailure::Other,
                    detail: None,
                },
                None,
            )
            .await;
        }
        Ok(true)
    }

    /// Removes `pending` before publication, or shows it with a failure if removal fails.
    pub(super) async fn discard_prepared(
        &mut self,
        (entry, bytes): (TimelineEntry, usize),
    ) -> Result<(), Failure> {
        let shared = Arc::clone(&self.shared);
        let session = self.id;
        let seq = entry.seq.0;
        let removed = tokio::task::spawn_blocking(move || {
            shared
                .state
                .store()
                .forget_unsent_prompt(session, seq, |_| Ok(()))
        })
        .await
        .map_err(|error| prompt_write_failed(&error))
        .and_then(|result| result.map_err(|error| prompt_write_failed(&error)));
        if let Err(error) = removed {
            self.publish_prompt(entry, bytes);
            self.record(
                EntryKind::Failure {
                    failure: TurnFailure::Other,
                    detail: None,
                },
                None,
            )
            .await;
            return Err(error);
        }
        Ok(())
    }

    /// Records a locally handled composer command and its prompt id without
    /// adding it to the Harness's branch points.
    pub(super) async fn command_prompt(
        &mut self,
        message: Message,
        prompt_id: Option<PromptId>,
    ) -> Result<(), Failure> {
        let (entry, bytes) = self.prepare_command_prompt(message, prompt_id).await?;
        self.publish_prompt(entry, bytes);
        Ok(())
    }

    /// Writes `message` with its `prompt_id` without publishing it yet.
    pub(super) async fn prepare_command_prompt(
        &self,
        message: Message,
        prompt_id: Option<PromptId>,
    ) -> Result<(TimelineEntry, usize), Failure> {
        self.persist_prompt(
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

/// Whether the Harness error proves the prompt never reached the turn.
const fn undelivered(error: &SessionError) -> bool {
    matches!(error, SessionError::Refused(_) | SessionError::Exited)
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
