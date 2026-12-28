//! Planning messages and the plan tool they need (ADR 0294): whether the
//! Harness reaches it, and who holds a message refused without it.

use ensemblr_core::followup::Disposition;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_protocol::{AgentFailure, Failure, SessionState};

use super::{Actor, followup};
use crate::sessions::normalize::Change;

impl Actor {
    /// Whether the Harness can reach Ensemblr's plan tool now.
    pub(super) async fn plan_tool_connected(&mut self) -> bool {
        crate::control::launch::plan_tool_connected(
            &self.out.shared,
            (self.out.id, self.out.harness),
            self.out.pi_wired,
            self.session.as_mut(),
        )
        .await
    }

    /// The refusal of a planning message without the plan tool, which is
    /// `held` in the queue or stays with its sender.
    pub(super) fn plan_tool_disconnected(&self, held: bool) -> Failure {
        let session = self.out.id;
        Failure::Agent(AgentFailure::PlanToolDisconnected { session, held })
    }

    /// Refuses `message`, sent as `prompt_id`, for want of the plan tool, and
    /// answers why. A Session's first message goes into its queue, which is
    /// held, and the Session goes idle; a queued one is there already, and any
    /// other stays with its sender.
    pub(super) async fn refuse_plan(
        &mut self,
        message: &Message,
        prompt_id: Option<PromptId>,
    ) -> Failure {
        let queued = match prompt_id.map(|id| self.is_queued(id)).transpose() {
            Ok(queued) => queued.unwrap_or(false),
            Err(failure) => return failure,
        };
        if self.out.turn > 0 {
            return self.plan_tool_disconnected(queued);
        }
        if !queued && let Err(failure) = self.out.enqueue(message, prompt_id) {
            return failure;
        }
        self.out.park();
        self.apply(Change::State(SessionState::Idle)).await;
        self.plan_tool_disconnected(true)
    }

    /// Whether the queue has a message under `prompt_id`.
    pub(super) fn is_queued(&self, prompt_id: PromptId) -> Result<bool, Failure> {
        let queued = followup::queued_message(&self.out.shared, self.out.id, prompt_id, false)?;
        Ok(queued.is_some())
    }

    /// Answers whether the Session can plan now, for a mode change or Resume.
    ///
    /// # Errors
    ///
    /// Refuses when the plan tool is missing, disconnected, or can't be
    /// checked.
    pub(super) async fn check_plan_tool(&mut self) -> Result<(), Failure> {
        if self.plan_tool_connected().await {
            Ok(())
        } else {
            Err(self.plan_tool_disconnected(false))
        }
    }

    /// Records why a message with nobody waiting for its answer, a drained
    /// one or Continue at reset's, wasn't delivered, when `result` is the plan
    /// tool's refusal: only the timeline can say so.
    pub(super) async fn say_undelivered(&mut self, result: &Result<Disposition, Failure>) {
        if matches!(
            result,
            Err(Failure::Agent(AgentFailure::PlanToolDisconnected { .. }))
        ) {
            let entry = EntryKind::Notice {
                notice: SessionNotice::PlanToolDisconnected,
                detail: None,
            };
            self.out.record(entry, None).await;
        }
    }
}
