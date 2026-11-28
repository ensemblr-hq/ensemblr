//! Reaps a Harness and settles its Session before another can resume it.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::failure::DetailSource;
use ensemblr_core::timeline::{EntryKind, TurnFailure};
use ensemblr_harness::{Exit, Session, SessionError, build};
use ensemblr_protocol::{Failure, Response, SessionActivity, SessionState};

use super::{Actor, Command, Ending, Position, Publisher};
use crate::control::ops::conversation;
use crate::sessions::{command, followup, harnesses, open_feed};
use crate::shared::Shared;

/// Ends the running Harness of `session`, if any, and returns its idle
/// summary. Holding the start lock keeps another start behind the restart.
pub(crate) async fn restart(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    let _one = shared.sessions.reopening(session).await;
    let feed = open_feed(shared, session)?;
    if let Some(commands) = shared.sessions.commands(session) {
        match command(session, &commands, |done| Command::Restart { done }).await {
            Ok(()) => {
                return Ok(Response::Session {
                    summary: feed.summary(),
                });
            }
            Err(Failure::SessionNotRunning { .. }) => {}
            Err(failure) => return Err(failure),
        }
    }
    super::continue_at::cancel_reset(shared, session);
    followup::set_parked(shared, Some(session), true)?;
    followup::publish(shared, &feed);
    feed.set_state(&shared.live.hub, SessionState::Idle);
    Ok(Response::Session {
        summary: feed.summary(),
    })
}

impl Actor {
    /// Completes `ending` and releases the process and actor's ownership.
    pub(super) async fn finish(mut self, ending: Ending) {
        self.fail_pending_clear();
        self.clear_status();
        match ending {
            Ending::Exited => self.lost_activity(),
            Ending::Restarted(_) => self.interrupted_by_restart().await,
            Ending::Finished(_) => self.out.disarm_reset(),
            Ending::Closed(_) | Ending::Dropped => {}
        }
        let Self {
            session,
            mut out,
            gate,
            ..
        } = self;
        let stopped = if matches!(ending, Ending::Restarted(_)) {
            session.terminate().await
        } else {
            session.stop().await
        };
        out.feed.update_detail(|detail| {
            detail.approvals.clear();
            detail.questions.clear();
        });
        out.feed
            .update_activity(&out.shared.live.hub, SessionActivity::default());
        out.finish(ending, stopped).await;
        drop(gate);
    }

    /// Parks follow-ups and seals the interrupted turn, preserving the
    /// partial answer in the timeline before Restart releases the process.
    async fn interrupted_by_restart(&mut self) {
        super::continue_at::cancel_reset(&self.out.shared, self.out.id);
        self.out.park();
        if self.turn_running() {
            self.out.normalizer.interrupting();
            let result = build::result(
                "",
                build::Ending {
                    completed: false,
                    error: None,
                    text: None,
                    duration_ms: 0,
                    model: "",
                    window: None,
                },
            );
            let mut changes = Vec::new();
            self.out.normalizer.normalize(result, &mut changes);
            for change in changes {
                if !matches!(change, crate::sessions::normalize::Change::State(_)) {
                    self.apply(change).await;
                }
            }
            self.out.turn_open = false;
            self.out.feed.end_turn();
            self.turn_over().await;
        }
    }
}

impl Publisher {
    /// Publishes the settled state for `ending` and reports any stop error.
    async fn finish(&mut self, ending: Ending, stopped: Result<Exit, SessionError>) {
        match ending {
            Ending::Exited => self.exited(stopped).await,
            Ending::Closed(done) => {
                self.ended();
                let _gone = done.send(());
            }
            Ending::Restarted(done) => {
                self.feed
                    .set_state(&self.shared.live.hub, SessionState::Idle);
                crate::workspaces::children::refresh_soon(&self.shared, self.workspace);
                self.ended();
                let result = stopped.map(|_| ()).map_err(|error| {
                    tracing::warn!(session = %self.id, %error, "couldn't terminate a Harness");
                    self.request_failed(&error)
                });
                let _gone = done.send(result);
            }
            Ending::Dropped => self.ended(),
            Ending::Finished(done) => {
                self.ended();
                crate::compute_queue::session_ended(&self.shared, self.id);
                self.feed
                    .set_state(&self.shared.live.hub, SessionState::Closed);
                if let Some(done) = done {
                    let _gone = done.send(true);
                }
            }
        }
    }

    /// Records an unexpected process exit and its stderr when available.
    async fn exited(&mut self, stopped: Result<Exit, SessionError>) {
        self.disarm_reset();
        self.turn_open = false;
        conversation::turn(&self.shared, self.id, false);
        let (exit, detail) = match stopped {
            Ok(exit) => {
                tracing::warn!(session = %self.id, code = ?exit.code, stderr = %exit.stderr, "a Harness exited");
                (
                    exit.code,
                    self.failure_detail(DetailSource::Stderr, &exit.stderr, None),
                )
            }
            Err(error) => {
                tracing::warn!(session = %self.id, %error, "a Harness exited, and stopping it failed");
                (None, None)
            }
        };
        let failure = TurnFailure::Crash { exit };
        self.record(EntryKind::Failure { failure, detail }, None)
            .await;
        self.feed.end_turn();
        self.feed
            .set_state(&self.shared.live.hub, SessionState::Failed { failure });
        self.park();
        self.ended();
        harnesses::reprobe(&self.shared, self.harness);
    }

    /// Saves the end of the timeline for the next start and unregisters
    /// this actor so the next message resumes with a new Harness.
    fn ended(&self) {
        let position = Position {
            seq: self.seq,
            turn: self.turn,
        };
        conversation::turn(&self.shared, self.id, false);
        self.feed.release_tail();
        self.shared.sessions.ended(self.id, position, &self.shared);
    }
}
