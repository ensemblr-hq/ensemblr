//! What the user's Stop keeps refusing until the next message (ADR 0247).

use ensemblr_harness::{Event as ClaudeEvent, STOPPED, Session, StopStep};
use tokio::time::timeout;

use super::session::WIND_DOWN;
use super::{Actor, Slot, describe};

impl Actor {
    /// Applies the Stop to `event`, refusing what a stopped turn doesn't
    /// get and interrupting a run nobody asked for. Returns whether that
    /// used the event up.
    pub(super) async fn held_by_stop(&mut self, event: &ClaudeEvent) -> bool {
        let step = self.stop_hold.observe(event);
        let refused = self.refused_by_stop(event).await;
        if matches!(step, StopStep::Reassert | StopStep::Interrupt) && !self.interrupt_again().await
        {
            return refused;
        }
        refused || matches!(step, StopStep::Interrupt | StopStep::Drop)
    }

    /// Answers `event` with a refusal when it is a call or a question of the
    /// agent's own while the Stop holds. Returns whether it did.
    async fn refused_by_stop(&mut self, event: &ClaudeEvent) -> bool {
        match event {
            ClaudeEvent::PermissionRequest(request)
                if self.stop_hold.refuses(request.agent_id.as_deref()) =>
            {
                self.refuse_unasked(&request.id, request.tool_use_id.clone(), STOPPED)
                    .await;
                true
            }
            ClaudeEvent::Question(question) if self.stop_hold.refuses(None) => {
                let decision = question.refuse(STOPPED);
                if let Slot::Running(session) = &mut self.session
                    && let Err(error) = session.answer_permission(&question.id, decision).await
                {
                    tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't refuse a question");
                }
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
}
