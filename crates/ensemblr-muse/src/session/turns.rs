//! Model-turn starts and retirement of unresponsive processes.

use super::{MuseSession, REQUEST_TIMEOUT, compact::is_compact, fresh_id};
use ensemblr_harness::SessionError;
use serde_json::{Value, json};
use std::time::Duration;

impl MuseSession {
    /// Applies an accepted start `reply` only while its `command` still owns the active turn.
    pub(super) fn accepted_turn(&mut self, command: &str, reply: &Value) {
        if self.turn.as_deref() == Some(command)
            && let Some(id) = reply["turnId"].as_str()
        {
            self.start_deadline = None;
            self.turn = Some(id.to_owned());
            self.gate.turn_started(id);
        }
    }

    /// Settles outstanding work with `why` once after EOF or retiring an unresponsive process,
    /// a compaction's Result last: the owner may stop reading there.
    pub(super) fn retire(&mut self, why: &str) {
        if self.ended {
            return;
        }
        self.ended = true;
        self.start_deadline = None;
        self.turn = None;
        self.turn_reply = None;
        self.turn_command = None;
        self.return_queued();
        self.ready.extend(self.translator.exited(why));
        self.ready.extend(self.gate.closed());
        self.settle_compact(false, Some(why.to_owned()));
    }

    /// Replays every queued message as one Muse never took.
    pub(super) fn return_queued(&mut self) {
        let session = self.id.to_string();
        for text in std::mem::take(&mut self.queued) {
            self.ready
                .push_back(ensemblr_harness::build::untaken_replay(&session, &text));
        }
    }

    /// Starts what waits in the queue once Muse is free: a compaction, or one turn of the messages
    /// up to the next one. Returns whether anything waited.
    pub(super) fn begin_queued(&mut self) -> bool {
        if self.turn.is_some() || self.turn_reply.is_some() || self.compact.is_some() {
            return false;
        }
        let Some(mut text) = self.queued.pop_front() else {
            return false;
        };
        if is_compact(&text) {
            if let Err(error) = self.begin_compact(&text) {
                self.ready.extend(self.translator.manual_ended(
                    Some((&text, false)),
                    false,
                    Some(error.to_string()),
                ));
            }
            return true;
        }
        while let Some(next) = self.queued.pop_front_if(|next| !is_compact(next)) {
            text.push('\n');
            text.push_str(&next);
        }
        self.begin_queued_turn(&text);
        true
    }

    /// Applies Muse's `answer` to the queued turn it belongs to.
    pub(super) fn turn_answered(&mut self, answer: Result<Value, SessionError>) {
        self.turn_reply = None;
        let Some(command) = self.turn_command.take() else {
            return;
        };
        let current = self.turn.as_ref() == Some(&command);
        match answer {
            Ok(reply) => self.accepted_turn(&command, &reply),
            Err(SessionError::Timeout(_)) if current && self.translator.turn_id().is_none() => {
                self.start_deadline = Some(tokio::time::Instant::now() + Duration::from_secs(1));
            }
            Err(SessionError::Refused(error)) => {
                self.ready
                    .extend(self.translator.turn_rejected(&command, &error));
                if current {
                    self.turn = None;
                }
            }
            Err(_) => {}
        }
    }

    /// Starts queued `text` without an await, preserving its reply across cancelled polls.
    pub(super) fn begin_queued_turn(&mut self, text: &str) {
        let command = crate::wire::command_id();
        self.translator.turn_sent(command.clone(), text.to_owned());
        self.turn = Some(command.clone());
        self.turn_command = Some(command.clone());
        let params = json!({"sessionId":self.id.to_string(),"commandId":command,"input":crate::skills::input_parts(text, &self.options.commands)});
        match self.request("turn/start", params, REQUEST_TIMEOUT) {
            Ok(reply) => self.turn_reply = Some(Box::pin(reply)),
            Err(error) => {
                self.turn = None;
                self.ready
                    .extend(self.translator.turn_rejected(&command, &error.to_string()));
            }
        }
    }

    /// Starts a turn on `text`, reserving its command id before awaiting acceptance.
    pub(super) async fn start_turn(&mut self, text: &str) -> Result<(), SessionError> {
        let command = fresh_id().to_string();
        self.turn = Some(command.clone());
        self.translator.turn_sent(command.clone(), text.to_owned());
        let result = self.call("turn/start", json!({"sessionId":self.id.to_string(),"commandId":command,"input":crate::skills::input_parts(text, &self.options.commands)}), REQUEST_TIMEOUT).await;
        if let Ok(reply) = &result {
            self.accepted_turn(&command, reply);
        }
        if matches!(result, Err(SessionError::Timeout(_)))
            && self.turn.as_ref() == Some(&command)
            && self.translator.turn_id().is_none()
        {
            self.start_deadline = Some(tokio::time::Instant::now() + Duration::from_secs(1));
        }
        if let Err(SessionError::Refused(error)) = &result {
            self.turn = None;
            self.ready
                .extend(self.translator.turn_rejected(&command, error));
        }
        result.map(|_| ()).map_err(SessionError::after_write)
    }
}
