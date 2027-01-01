//! What the user's Stop keeps refusing until the next message (ADR 0247).

use std::mem;

use ensemblr_harness::{
    Event as ClaudeEvent, PermissionDecision, PermissionRequestId, STOPPED, StopStep,
};
use tokio::time::timeout;

use super::ending::WIND_DOWN;
use super::{Actor, Slot, describe};

impl Actor {
    /// Applies the Stop to `event`, refusing what a stopped turn doesn't
    /// get and interrupting a run nobody asked for. Returns whether that
    /// used the event up. Once such a run has ended, what was sent during it
    /// goes to the Harness, unless Subagents are still stopping.
    pub(super) async fn held_by_stop(&mut self, event: &ClaudeEvent) -> bool {
        let step = self.stop_hold.observe(event);
        let refused = self.refused_by_stop(event).await;
        if matches!(step, StopStep::Interrupt) && !self.interrupt_again().await {
            return refused;
        }
        let run_over = step == StopStep::Drop && matches!(event, ClaudeEvent::Result(_));
        if run_over && self.subagents.stop_by.is_none() {
            let held = mem::take(&mut self.turn.held);
            self.deliver_held(held).await;
        }
        refused || matches!(step, StopStep::Interrupt | StopStep::Drop)
    }

    /// Refuses and withdraws what the stopped turn waits on: its requests
    /// and its Questions. Those of a Subagent still at work stay.
    pub(super) async fn refuse_waiting(&mut self) {
        let calls: Vec<(PermissionRequestId, Option<String>, Option<String>)> = self
            .prompts
            .iter()
            .filter(|waiting| {
                !waiting
                    .agent
                    .as_deref()
                    .is_some_and(|agent| self.is_at_work(agent))
            })
            .map(|waiting| {
                (
                    waiting.id.clone(),
                    waiting.call.clone(),
                    waiting.agent.clone(),
                )
            })
            .collect();
        for (id, call, agent) in calls {
            self.refuse_call(&id, call, agent.as_deref(), STOPPED).await;
        }
        let questions: Vec<(PermissionRequestId, PermissionDecision)> = self
            .questions
            .iter()
            .filter(|asking| asking.agent.is_none())
            .map(|asking| (asking.request.id.clone(), asking.request.refuse(STOPPED)))
            .collect();
        for (id, decision) in questions {
            self.refuse_question(&id, decision).await;
        }
        self.withdraw_turn_prompts().await;
        self.settle_status();
    }

    /// Answers the question `id` with `decision`, a refusal.
    async fn refuse_question(&mut self, id: &PermissionRequestId, decision: PermissionDecision) {
        if let Slot::Running(session) = &mut self.session
            && let Err(error) = session.answer_permission(id, decision).await
        {
            tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't refuse a question");
        }
    }

    /// Answers `event` with a refusal when it is a call, the hook's included,
    /// or a question of the agent's own while the Stop holds. Returns whether it did.
    async fn refused_by_stop(&mut self, event: &ClaudeEvent) -> bool {
        match event {
            ClaudeEvent::PermissionRequest(request) | ClaudeEvent::ToolGate(request)
                if self.stop_hold.refuses(request.agent_id.as_deref()) =>
            {
                self.refuse_unasked(request, STOPPED).await;
                true
            }
            ClaudeEvent::Question(question) if self.stop_hold.refuses(None) => {
                self.refuse_question(&question.id, question.refuse(STOPPED))
                    .await;
                true
            }
            _ => false,
        }
    }

    /// Interrupts the running Harness again. When it can't, the Stop lets go,
    /// so what the Harness does shows and can be stopped. Returns whether it
    /// took the interrupt.
    async fn interrupt_again(&mut self) -> bool {
        let Slot::Running(session) = &mut self.session else {
            return true;
        };
        let problem = match timeout(WIND_DOWN, session.interrupt()).await {
            Ok(Ok(())) => return true,
            Ok(Err(error)) => describe(&error),
            Err(_) => "it didn't acknowledge the interrupt in time".to_owned(),
        };
        tracing::warn!(task = %self.task.id(), %problem, "couldn't stop a run that started after a Stop");
        self.stop_hold.reset();
        false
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
}
