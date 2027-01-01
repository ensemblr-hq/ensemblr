//! Stopping the Task's `claude`, and the turn it was on.

use std::mem;
use std::time::Duration;

use concierge_protocol::TurnOutcome;
use ensemblr_harness::Event as ClaudeEvent;
use tokio::time::{Instant, timeout, timeout_at};

use super::gate::CLOSING;
use super::{Actor, Slot, Turn, describe};

/// How long a turn gets to take an interrupt, and then to end, before its
/// `claude` is stopped anyway.
pub(super) const WIND_DOWN: Duration = Duration::from_secs(5);

impl Actor {
    /// Stops `claude` because the Task was archived, the daemon stops, or a
    /// change narrowed what the Task can do. A turn in progress is
    /// interrupted first, and what Claude says until it ends is recorded
    /// like anything else. The agents the Task's agent started stop too, and
    /// no process of one is left once this returns. An answer of theirs that
    /// it never got isn't handed to a `claude` on its way out.
    pub(super) async fn stop_session(&mut self) {
        self.turn.held.clear();
        self.agents.forget_endings();
        if self.turn.is_running() {
            self.wind_down().await;
        }
        self.refuse_held(CLOSING, |_| true).await;
        let cut_off = self.agents.is_running();
        self.close_agents().await;
        self.agents.forget_endings();
        self.stop_running().await;
        self.session_stopped(cut_off).await;
    }

    /// Takes in what `claude` has already said, without waiting for more,
    /// for as long as `pending` holds. A zero timeout polls the next event
    /// once, and reading events is cancel safe.
    pub(super) async fn read_what_was_said(&mut self, pending: fn(&Self) -> bool) {
        while pending(self) {
            let Slot::Running(session) = &mut self.session else {
                break;
            };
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
        if let Slot::Running(mut session) = mem::replace(&mut self.session, Slot::Stopped) {
            match session.terminate().await {
                Ok(exit) => {
                    tracing::info!(task = %self.task.id(), code = ?exit.code, "claude stopped");
                }
                Err(error) => {
                    tracing::warn!(task = %self.task.id(), error = %describe(&error), "couldn't stop claude cleanly");
                }
            }
        }
        self.session_stopped(false).await;
        let held = mem::take(&mut self.turn.held);
        self.deliver_held(held).await;
    }

    /// What follows stopping the Task's `claude`: the turn it was on ends
    /// as interrupted, with the messages waiting for it, and what that
    /// `claude` ran in goes. Messages held after an interrupt stay, so the
    /// Task keeps working for them. The calls it left open read as stopped,
    /// as their turn does, and a process that is gone has no Stop to hold.
    /// `cut_off` says that agents were stopped at work, which ends the Task's
    /// work as interrupted too.
    async fn session_stopped(&mut self, cut_off: bool) {
        let working = cut_off || self.is_working();
        self.queued.clear();
        self.turn = Turn {
            held: mem::take(&mut self.turn.held),
            ..Turn::default()
        };
        self.withdraw_prompts().await;
        self.forget_subagents();
        self.agents.handed_over();
        self.open_calls.clear();
        self.refused.clear();
        self.allowances.clear();
        if working {
            self.settle_outputs().await;
            self.finish_turn(TurnOutcome::Interrupted).await;
        }
        self.unused_until = None;
        self.release_places();
        self.stale.widened.clear();
        self.stop_hold.reset();
        self.settle_status();
    }

    /// Interrupts the running turn and follows `claude` until the turn
    /// ends, each step for at most [`WIND_DOWN`]. A `claude` that doesn't
    /// take the interrupt won't end the turn either, so it is stopped
    /// straight away. Nobody is asked about a tool, or asked Questions, on
    /// the way out, and every call the hook holds is refused.
    async fn wind_down(&mut self) {
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        self.turn.interrupting = true;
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
        self.refuse_held(CLOSING, |_| true).await;
        let deadline = Instant::now() + WIND_DOWN;
        loop {
            let Slot::Running(session) = &mut self.session else {
                return;
            };
            let Ok(Some(event)) = timeout_at(deadline, session.next_event()).await else {
                return;
            };
            match event {
                ClaudeEvent::PermissionRequest(_) | ClaudeEvent::Question(_) => continue,
                ClaudeEvent::ToolGate(request) => {
                    self.refuse_unasked(&request, CLOSING).await;
                    continue;
                }
                _ => {}
            }
            let ends_turn = matches!(event, ClaudeEvent::Result(_));
            self.on_event(event).await;
            if ends_turn {
                return;
            }
        }
    }
}
