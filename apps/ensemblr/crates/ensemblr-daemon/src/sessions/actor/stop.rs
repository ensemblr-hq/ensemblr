//! The user's Stop, and what it keeps refusing until the next message
//! (ADR 0247).

use ensemblr_core::failure::ContinueBy;
use ensemblr_core::followup::Disposition;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_harness::{Event, StopStep};
use ensemblr_protocol::Failure;

use super::Actor;

impl Actor {
    /// The user's Stop: stops the turn that runs, holds the queue, withdraws
    /// what the turn waits on the user for and keeps the Stop in force until
    /// the next message. A message that waited for an earlier stopped run
    /// stays in the queue, held with the rest.
    ///
    /// # Errors
    ///
    /// Returns what the Harness refuses the interrupt with.
    pub(super) async fn stop(&mut self) -> Result<(), Failure> {
        let running = self.turn_running();
        self.after_stop.clear();
        self.interrupt().await?;
        if running {
            self.stop_hold.arm(true);
            self.refuse_waiting().await;
        }
        Ok(())
    }

    /// Applies the Stop to `event`, interrupting a run nobody asked for.
    /// Returns whether that used the event up. A call or a question never is:
    /// the gate still answers it.
    pub(super) async fn held_by_stop(&mut self, event: &Event) -> bool {
        let step = self.stop_hold.observe(event);
        if matches!(step, StopStep::Interrupt)
            && let Err(error) = self.session.interrupt().await
        {
            tracing::warn!(session = %self.out.id, %error, "couldn't stop a run that started after a Stop");
            self.stop_hold.reset();
            return false;
        }
        let asks = matches!(
            event,
            Event::PermissionRequest(_) | Event::ToolGate(_) | Event::Question(_)
        );
        !asks && matches!(step, StopStep::Interrupt | StopStep::Drop)
    }

    /// Queues `message` under `prompt_id`, or a new id, to be sent once the
    /// run the Stop is ending has ended, as the automatic continue
    /// `continued_by` armed when it is one.
    ///
    /// # Errors
    ///
    /// Returns what saving it fails with.
    pub(super) fn send_after_run(
        &mut self,
        message: &Message,
        prompt_id: Option<PromptId>,
        continued_by: Option<ContinueBy>,
    ) -> Result<Disposition, Failure> {
        let id = prompt_id.unwrap_or_else(|| PromptId::from_uuid(uuid::Uuid::now_v7()));
        self.out.enqueue(message, Some(id))?;
        self.send_queued_after_run(id, continued_by);
        Ok(Disposition::Queue)
    }

    /// Remembers to send the queued `prompt_id` once the run the Stop is
    /// ending has ended, wherever it stands in the queue. `continued_by`
    /// says who armed it, for an automatic continue.
    pub(super) fn send_queued_after_run(
        &mut self,
        prompt_id: PromptId,
        continued_by: Option<ContinueBy>,
    ) {
        if !self.after_stop.iter().any(|(id, _)| *id == prompt_id) {
            self.after_stop.push_back((prompt_id, continued_by));
        }
    }

    /// Holds the queue, in its order, until the user resumes it: what waited
    /// for a run to end stays in it with the rest.
    pub(super) fn hold_queue(&mut self) {
        self.after_stop.clear();
        self.out.park();
    }

    /// Sends what waited for the stopped run to end, oldest first, until one
    /// starts a turn; the rest wait for that one. If one fails, the queue is
    /// held in its order and nothing more is sent until the user resumes it.
    /// An outdated process sends none: the oldest starts the new one.
    pub(super) async fn send_deferred(&mut self) {
        if self.outdated {
            self.handing_over = self.after_stop.pop_front().map(|(id, _)| id);
            return;
        }
        while let Some((id, continued_by)) = self.after_stop.pop_front() {
            let admitted = self.out.shared.updates.admit();
            let result = match &admitted {
                Some(admitted) => self.send_claimed(id, continued_by, admitted).await,
                None => Err(Failure::UpdateInProgress),
            };
            self.say_undelivered(&result).await;
            if let Err(failure) = result {
                tracing::warn!(session = %self.out.id, ?failure, "couldn't send a message that waited for a stopped run");
                self.hold_queue();
            }
            if self.out.turn_open {
                return;
            }
        }
    }
}
