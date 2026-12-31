//! Model-turn starts and retirement of unresponsive processes.

use super::{MuseSession, REQUEST_TIMEOUT, fresh_id};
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

    /// Settles outstanding work with `why` once after EOF or retiring an unresponsive process.
    pub(super) fn retire(&mut self, why: &str) {
        if self.ended {
            return;
        }
        self.ended = true;
        self.start_deadline = None;
        self.turn = None;
        self.turn_reply = None;
        self.turn_command = None;
        self.fail_compact(why);
        for text in std::mem::take(&mut self.queued) {
            self.ready
                .push_back(ensemblr_harness::build::untaken_replay(
                    &self.id.to_string(),
                    &text,
                ));
        }
        self.ready.extend(self.translator.exited(why));
        self.ready.extend(self.gate.closed());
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
