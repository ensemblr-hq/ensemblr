//! Live retry, compaction and silence state for the running turn.

use std::collections::HashSet;
use std::time::Duration;

use ensemblr_core::failure::DetailSource;
use ensemblr_harness::{CompactionPhase, ContentBlock, Delta, Event, StreamEvent};
use ensemblr_protocol::{LiveStatus, SessionState};
use tokio::time::Instant;

use super::Actor;

/// How long an unblocked turn can run without a Harness event.
pub(crate) const SILENCE_LIMIT: Duration = Duration::from_mins(3);

/// Tracks silence using monotonic time, with a wall time for the activity view.
#[derive(Debug, Default)]
pub(super) struct Silence {
    since: i64,
    remaining: Duration,
    deadline: Option<Instant>,
    reported: bool,
}

impl Silence {
    /// Starts a full interval at `now`, when the Harness last spoke at `at`.
    fn heard(&mut self, now: Instant, at: i64, limit: Duration) {
        *self = Self {
            since: at,
            remaining: limit,
            deadline: Some(now + limit),
            reported: false,
        };
    }

    /// Stops counting while `paused`, preserving the time left at `now`.
    fn pause(&mut self, now: Instant, paused: bool) {
        if paused {
            if let Some(deadline) = self.deadline.take() {
                self.remaining = deadline.saturating_duration_since(now);
            }
        } else if !self.reported && self.deadline.is_none() {
            self.deadline = Some(now + self.remaining);
        }
    }

    /// Consumes the expired deadline and returns when the Harness last spoke.
    fn expired(&mut self) -> LiveStatus {
        self.deadline = None;
        self.reported = true;
        LiveStatus::Unresponsive { since: self.since }
    }
}

/// Activity that can run without model output or keep the silence clock paused.
#[derive(Debug, Default)]
pub(super) struct Status {
    silence: Option<Silence>,
    calls: HashSet<String>,
    compacting: bool,
    retrying: Option<LiveStatus>,
}

impl Status {
    /// When the unblocked turn will be considered silent, if the clock is running.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.silence.as_ref().and_then(|silence| silence.deadline)
    }

    /// Tracks tool lifetimes described by `event` until a result or turn end.
    fn tools(&mut self, event: &Event) {
        match event {
            Event::Partial(partial) => {
                if let StreamEvent::ContentBlockStart {
                    content_block: ContentBlock::ToolUse { id, .. },
                    ..
                } = &partial.event
                {
                    self.calls.insert(id.clone());
                }
            }
            Event::Assistant(message) => {
                self.calls.extend(message.message.content.iter().filter_map(
                    |content| match content {
                        ContentBlock::ToolUse { id, .. } => Some(id.clone()),
                        _ => None,
                    },
                ));
            }
            Event::User(message) => {
                for content in &message.message.content {
                    if let ContentBlock::ToolResult { tool_use_id, .. } = content {
                        self.calls.remove(tool_use_id);
                    }
                }
            }
            _ => {}
        }
    }

    /// Applies the clock pause at `now` when a tool or user request is open.
    fn pause(&mut self, now: Instant, waiting: bool) {
        if let Some(silence) = &mut self.silence {
            silence.pause(now, waiting || !self.calls.is_empty());
        }
    }

    /// The Harness-supplied status shown while it remains responsive.
    fn live(&self) -> Option<LiveStatus> {
        self.retrying
            .clone()
            .or(self.compacting.then_some(LiveStatus::Compacting))
    }
}

impl Actor {
    /// Starts the silence clock when a turn is sent or first answers.
    pub(super) fn start_silence(&mut self) {
        self.status
            .silence
            .get_or_insert_with(Silence::default)
            .heard(
                Instant::now(),
                chrono::Utc::now().timestamp_millis(),
                SILENCE_LIMIT,
            );
    }

    /// Folds `event` into the live status. The next Harness event always clears
    /// Not responding, while only model output or a tool call clears Retrying.
    pub(super) fn observe_status(&mut self, event: &Event) {
        if matches!(event, Event::Result(_)) {
            self.clear_status();
            return;
        }
        if self.turn_running() || matches!(event, Event::Init(_)) {
            self.start_silence();
            self.status.tools(event);
        }
        self.harness_status(event);
        self.show_status(self.status.live());
    }

    /// Updates retry and compaction status from events that start or end them.
    fn harness_status(&mut self, event: &Event) {
        match event {
            Event::Retry(retry) => {
                let now = chrono::Utc::now().timestamp_millis();
                self.status.retrying = Some(LiveStatus::Retrying {
                    attempt: retry.attempt,
                    max_attempts: retry.max_attempts,
                    next_at: retry
                        .delay_ms
                        .map(|ms| now.saturating_add(i64::try_from(ms).unwrap_or(i64::MAX))),
                    detail: retry.text.as_deref().and_then(|text| {
                        self.out
                            .failure_detail(DetailSource::Provider, text, retry.http_status)
                    }),
                });
            }
            Event::Compaction(phase) => {
                self.status.compacting = matches!(phase, CompactionPhase::Started);
            }
            Event::System(system) if system.subtype == "compact_boundary" => {
                self.status.compacting = false;
                self.memory = self.memory.forgotten();
            }
            event if output_resumed(event) => self.status.retrying = None,
            _ => {}
        }
    }

    /// Pauses the clock after a tool, approval or question changes liveness.
    pub(super) fn sync_silence(&mut self) {
        if self.status.silence.is_none() {
            return;
        }
        let waiting = matches!(
            self.gate.state(self.out.state),
            SessionState::AwaitingApproval | SessionState::AwaitingAnswer
        );
        self.status.pause(Instant::now(), waiting);
    }

    /// Publishes Not responding once when the unblocked turn's clock expires.
    pub(super) fn silence_expired(&mut self) {
        self.sync_silence();
        if let Some(silence) = &mut self.status.silence
            && silence
                .deadline
                .is_some_and(|deadline| deadline <= Instant::now())
        {
            let status = silence.expired();
            self.show_status(Some(status));
        }
    }

    /// Drops the status and outstanding tools at the end of a turn.
    pub(super) fn clear_status(&mut self) {
        self.status = Status::default();
        self.show_status(None);
    }

    /// Publishes `status` with the Session's activity if it changed.
    fn show_status(&mut self, status: Option<LiveStatus>) {
        if self.activity.view.status != status {
            self.activity.view.status = status;
            self.publish_activity();
        }
    }
}

/// Whether `event` is model output or a tool call that ends a retry.
fn output_resumed(event: &Event) -> bool {
    match event {
        Event::ToolGate(_) | Event::PermissionRequest(_) => true,
        Event::Assistant(message) => {
            message.error.is_none()
                && message.message.content.iter().any(|block| {
                    matches!(
                        block,
                        ContentBlock::Text { .. }
                            | ContentBlock::Thinking { .. }
                            | ContentBlock::ToolUse { .. }
                    )
                })
        }
        Event::Partial(partial) => matches!(
            partial.event,
            StreamEvent::ContentBlockStart {
                content_block: ContentBlock::ToolUse { .. },
                ..
            } | StreamEvent::ContentBlockDelta {
                delta: Delta::Text { .. } | Delta::Thinking { .. },
                ..
            }
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_tool_wait_does_not_consume_the_silence_interval() {
        let now = Instant::now();
        let mut status = Status::default();
        let mut silence = Silence::default();
        silence.heard(now, 1_000, SILENCE_LIMIT);
        status.silence = Some(silence);
        status.calls.insert("call".to_owned());
        status.pause(now + Duration::from_secs(10), false);
        assert_eq!(status.deadline(), None);

        let finished = now + Duration::from_mins(30);
        status.calls.clear();
        status.pause(finished, false);
        assert_eq!(
            status.deadline(),
            Some(finished + SILENCE_LIMIT - Duration::from_secs(10))
        );
    }

    #[test]
    fn a_silent_turn_reports_once_until_the_harness_speaks_again() {
        let now = Instant::now();
        let mut silence = Silence::default();
        silence.heard(now, 1_000, SILENCE_LIMIT);
        assert_eq!(silence.expired(), LiveStatus::Unresponsive { since: 1_000 });
        silence.pause(now + SILENCE_LIMIT, false);
        assert_eq!(silence.deadline, None);
        silence.heard(now + SILENCE_LIMIT, 181_000, SILENCE_LIMIT);
        assert_eq!(silence.deadline, Some(now + SILENCE_LIMIT * 2));
    }
}
