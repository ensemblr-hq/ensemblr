//! Reaps a Harness and settles its Session before another can resume it.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::failure::DetailSource;
use ensemblr_core::timeline::{EntryKind, TurnFailure};
use ensemblr_harness::{Exit, SessionError, build};
use ensemblr_protocol::{Failure, Response, SessionActivity, SessionState};

use super::{Actor, Command, Ending, Position, Publisher};
use crate::control::ops::conversation;
use crate::sessions::{at_rest_now, command, followup, harnesses, open_feed};
use crate::shared::Shared;

/// Ends the running Harness of `session`, if any, and returns its summary
/// at rest (its plan's review, if one waits). Holding the start lock keeps another start behind the restart.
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
    feed.set_state(&shared.live.hub, at_rest_now(shared, session));
    Ok(Response::Session {
        summary: feed.summary(),
    })
}

impl Actor {
    /// Applies an actor retirement or deferred close and replies to its caller.
    pub(super) async fn ending_command(&mut self, command: Command) {
        match command {
            Command::Retire { done } => {
                let stopped = self.interrupt().await;
                self.retiring = stopped.is_ok();
                let _gone = done.send(stopped);
            }
            Command::CloseWhenIdle { done } => {
                self.gate.closing = true;
                self.out.disarm_reset();
                self.publish_gate();
                let _gone = done.send(false);
            }
            _ => tracing::error!("unexpected command routed to Session teardown"),
        }
    }

    /// Completes `ending` and releases the process and actor's ownership.
    pub(super) async fn finish(mut self, ending: Ending) {
        self.fail_pending_clear();
        self.clear_status();
        match ending {
            Ending::Exited { .. } => self.lost_activity(),
            Ending::Restarted(_) => self.interrupted_by_restart().await,
            Ending::Finished(_) => self.out.disarm_reset(),
            Ending::Closed(_) | Ending::Dropped => {}
        }
        let Self {
            mut session,
            mut out,
            gate,
            ..
        } = self;
        let stopped = if matches!(ending, Ending::Restarted(_)) {
            session.terminate().await
        } else {
            session.stop().await
        };
        drop(session);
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
            Ending::Exited { after_grace } => self.exited(stopped, after_grace).await,
            Ending::Closed(done) => {
                self.ended();
                let _gone = done.send(());
            }
            Ending::Restarted(done) => {
                let state = at_rest_now(&self.shared, self.id);
                self.feed.set_state(&self.shared.live.hub, state);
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

    /// Publishes the Session after EOF using the exit information in
    /// `stopped`. A grace retirement (`after_grace`) keeps the outcome already
    /// published. A settled failure also keeps its reset eligibility. A plan
    /// that waits wins over the crash, which stays in the timeline: a
    /// message is refused until the plan is answered.
    async fn exited(&mut self, stopped: Result<Exit, SessionError>, after_grace: bool) {
        let settled_failure = self.failed_turn == Some(self.turn)
            && matches!(self.state, SessionState::Failed { .. });
        if !settled_failure {
            self.disarm_reset();
        }
        self.turn_open = false;
        conversation::turn(&self.shared, self.id, false);
        let (exit, detail) = match stopped {
            Ok(exit) => {
                let detail = self.failure_detail(DetailSource::Stderr, &exit.stderr, None);
                let stderr = detail.as_ref().map_or("", |detail| detail.text.as_str());
                tracing::warn!(session = %self.id, code = ?exit.code, %stderr, "a Harness exited");
                (exit.code, detail)
            }
            Err(error) => {
                tracing::warn!(session = %self.id, %error, "a Harness exited, and stopping it failed");
                (None, None)
            }
        };
        if after_grace || settled_failure {
            self.feed.end_turn();
        } else {
            let failure = TurnFailure::Crash { exit };
            self.record(EntryKind::Failure { failure, detail }, None)
                .await;
            self.feed.end_turn();
            let state = match at_rest_now(&self.shared, self.id) {
                SessionState::AwaitingPlanReview => SessionState::AwaitingPlanReview,
                _ => SessionState::Failed { failure },
            };
            self.feed.set_state(&self.shared.live.hub, state);
        }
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

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::control::Lineage;
    use ensemblr_core::failure::{DETAIL_MAX, FailureDetail};
    use ensemblr_core::modes::SessionModes;
    use ensemblr_secrets::Secret;

    use super::*;
    use crate::control::ops::workspace::tests::fixture::Fixture;
    use crate::hub::sessions::SessionFeed;
    use crate::sessions::{normalize::Normalizer, recorded, timeline};

    /// EOF keeps the settled failure only while it still describes the current turn.
    #[tokio::test]
    async fn eof_preserves_a_settled_failure_and_reports_a_mid_turn_crash() {
        let fixture = Fixture::new().await;
        let settled = TurnFailure::NotSignedIn;
        let failed = SessionState::Failed { failure: settled };
        let crash = TurnFailure::Crash { exit: Some(17) };
        for (state, turn, failed_turn, open, expected) in [
            (failed, 1, Some(1), false, settled),
            (SessionState::Running, 1, None, true, crash),
            (SessionState::Running, 1, Some(1), false, crash),
            (failed, 2, Some(1), false, crash),
        ] {
            let mut out = publisher(&fixture, state);
            let mut expected_failures = Vec::new();
            if let Some(failed_turn) = failed_turn {
                out.turn = failed_turn;
                out.record(
                    EntryKind::Failure {
                        failure: settled,
                        detail: None,
                    },
                    None,
                )
                .await;
                expected_failures.push(settled);
            }
            out.turn = turn;
            out.turn_open = open;
            out.failed_turn = failed_turn;
            out.exited(
                Ok(Exit {
                    code: Some(17),
                    stderr: "process exited".to_owned(),
                }),
                false,
            )
            .await;

            assert_eq!(
                out.feed.summary().state,
                SessionState::Failed { failure: expected }
            );
            if expected == crash {
                expected_failures.push(crash);
            }
            let codes: Vec<_> = failures(&out)
                .await
                .into_iter()
                .map(|(failure, _)| failure)
                .collect();
            assert_eq!(codes, expected_failures);
        }
    }

    /// Retiring after grace preserves an answered turn whose late limit left it Idle.
    #[tokio::test]
    async fn grace_retirement_preserves_an_answered_turn() {
        let fixture = Fixture::new().await;
        let mut out = publisher(&fixture, SessionState::Idle);
        out.exited(
            Ok(Exit {
                code: None,
                stderr: String::new(),
            }),
            true,
        )
        .await;
        assert_eq!(out.feed.summary().state, SessionState::Idle);
        assert_eq!(
            failures(&out).await,
            [] as [(TurnFailure, Option<FailureDetail>); 0]
        );
    }

    /// A crash masks a split secret even when its first half lies outside the raw stderr tail.
    #[tokio::test]
    async fn a_crash_detail_masks_a_split_secret_before_capping_stderr() {
        let fixture = Fixture::new().await;
        let mut out = publisher(&fixture, SessionState::Running);
        out.turn_open = true;
        let prefix = "fixture-token-";
        let suffix = "private-suffix-that-crosses-the-cap-window";
        let secret = Secret::from(format!("{prefix}{suffix}"));
        fixture
            .shared
            .integrations
            .secrets
            .redaction
            .remember(fixture.workspace, &[("API_KEY".to_owned(), secret)]);
        let filler = "x".repeat(DETAIL_MAX - suffix.len());
        out.exited(
            Ok(Exit {
                code: Some(17),
                stderr: format!("exit: {prefix}\x1b[31m{suffix}{filler}"),
            }),
            false,
        )
        .await;

        let rows = failures(&out).await;
        let [(TurnFailure::Crash { exit: Some(17) }, Some(detail))] = rows.as_slice() else {
            panic!("expected one crash with a stderr detail");
        };
        assert_eq!(detail.source, DetailSource::Stderr);
        assert_eq!(detail.text, format!("exit: [redacted:API_KEY]{filler}"));
        assert!(!detail.cut);
    }

    /// Reads the failure codes and details recorded by `out` in timeline order.
    async fn failures(out: &Publisher) -> Vec<(TurnFailure, Option<FailureDetail>)> {
        let Response::Timeline { page } =
            timeline::read(&out.shared, out.id, timeline::Page::Latest, 10)
                .await
                .unwrap()
        else {
            panic!("expected a timeline");
        };
        page.entries
            .into_iter()
            .filter_map(|entry| match entry.kind {
                EntryKind::Failure { failure, detail } => Some((failure, detail)),
                _ => None,
            })
            .collect()
    }

    /// Creates a publisher for a Session in `fixture` with the supplied `state`.
    fn publisher(fixture: &Fixture, state: SessionState) -> Publisher {
        let id = fixture.session(Lineage::ROOT, SessionModes::OFF);
        let shared = Arc::clone(&fixture.shared);
        let workspace = fixture.workspace;
        let (_, record) = recorded(&shared, id).unwrap();
        let feed = Arc::new(SessionFeed::new(id, workspace, record, state, false));
        shared.live.hub.put_session(Arc::clone(&feed));
        Publisher {
            shared,
            id,
            workspace,
            harness: HarnessId::Fake,
            feed,
            normalizer: Normalizer::default(),
            changes: Vec::new(),
            seq: 0,
            turn: 1,
            turn_open: false,
            failed_turn: None,
            state,
            resumable: false,
            unkept: Vec::new(),
        }
    }
}
