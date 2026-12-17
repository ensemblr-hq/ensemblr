//! The user's Stop, and what it keeps refusing until the next message
//! (ADR 0247).

use ensemblr_core::HarnessId;
use ensemblr_harness::{Event, PermissionDecision, STOPPED, Session as _, StopStep};
use ensemblr_protocol::{Failure, SessionState};

use super::Actor;

impl Actor {
    /// The user's Stop: stops the turn that runs, holds the queue, and keeps
    /// the Stop in force until the next message.
    ///
    /// # Errors
    ///
    /// Returns what the Harness refuses the interrupt with.
    pub(super) async fn stop(&mut self) -> Result<(), Failure> {
        let running = self.turn_running();
        let unstarted = self.out.state != SessionState::Running;
        self.interrupt().await?;
        if running {
            let repeat = unstarted && self.out.harness == HarnessId::ClaudeCode;
            self.stop_hold.arm(true, repeat);
        }
        Ok(())
    }

    /// Applies the Stop to `event`, refusing what a stopped turn doesn't
    /// get and interrupting a run nobody asked for. Returns whether that
    /// used the event up.
    pub(super) async fn held_by_stop(&mut self, event: &Event) -> bool {
        let step = self.stop_hold.observe(event);
        let refused = self.refused_by_stop(event).await;
        if matches!(step, StopStep::Reassert | StopStep::Interrupt)
            && let Err(error) = self.session.interrupt().await
        {
            tracing::warn!(session = %self.out.id, %error, "couldn't stop a run that started after a Stop");
            self.stop_hold.reset();
            return refused;
        }
        refused || matches!(step, StopStep::Interrupt | StopStep::Drop)
    }

    /// Answers `event` with a refusal when it is a call or a question of the
    /// agent's own while the Stop holds. Returns whether it did.
    async fn refused_by_stop(&mut self, event: &Event) -> bool {
        match event {
            Event::PermissionRequest(request) | Event::ToolGate(request)
                if self.stop_hold.refuses(request.agent_id.as_deref()) =>
            {
                let decision = PermissionDecision::deny(STOPPED);
                self.answer_gate(&request.id, decision).await;
                true
            }
            Event::Question(question) if self.stop_hold.refuses(None) => {
                self.answer_gate(&question.id, question.refuse(STOPPED))
                    .await;
                true
            }
            _ => false,
        }
    }
}
