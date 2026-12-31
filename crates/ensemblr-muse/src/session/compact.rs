//! One pending manual compaction, separate from model turns.

use std::time::Duration;

use super::{MuseSession, OPEN_TIMEOUT, Reply};
use ensemblr_harness::{CompactionPhase, Event, SessionError};
use serde_json::{Value, json};

/// Recognizes the leading slash word in `text` before daemon context is appended.
pub(super) fn is_compact(text: &str) -> bool {
    text.split_whitespace().next() == Some("/compact")
}

/// One manual compaction, which holds back the next message until Muse is done with it.
pub(super) struct ManualCompact {
    /// The command's text, or `None` once a Stop has given the user its Result.
    text: Option<String>,
    /// Whether Muse has shown that it took the command.
    taken: bool,
    /// The reply to `session/compact`, until it comes.
    pub(super) reply: Option<Reply>,
}

impl MuseSession {
    /// Requests manual compaction of `text` with a detached reply, so a cancelled poll can't lose it.
    ///
    /// # Errors
    /// Returns why the request couldn't be written; nothing is pending then.
    pub(super) fn begin_compact(&mut self, text: &str) -> Result<(), SessionError> {
        let reply = self.request(
            "session/compact",
            json!({"sessionId": self.id.to_string()}),
            OPEN_TIMEOUT,
        )?;
        self.compact = Some(ManualCompact {
            text: Some(text.to_owned()),
            taken: false,
            reply: Some(Box::pin(reply)),
        });
        Ok(())
    }

    /// Applies Muse's `answer` to the pending command. A `noop` has no item to follow, and an
    /// unanswered command gets one second for its item to show before the process is retired.
    pub(super) fn compact_answered(&mut self, answer: Result<Value, SessionError>) {
        let Some(compact) = &mut self.compact else {
            return;
        };
        compact.reply = None;
        match answer {
            Ok(reply) if reply.get("status").is_some_and(|status| status == "noop") => {
                self.ready
                    .push_back(Event::Compaction(CompactionPhase::Cancelled));
                self.settle_compact(true, None);
            }
            Ok(_) => compact.taken = true,
            Err(SessionError::Refused(error)) => self.settle_compact(false, Some(error)),
            Err(SessionError::Timeout(_)) if !compact.taken => {
                self.start_deadline = Some(tokio::time::Instant::now() + Duration::from_secs(1));
            }
            Err(_) => {}
        }
    }

    /// Settles the pending command when its manual `item` completes by `method`, ignoring
    /// automatic and repeated items. An item that only started proves that Muse took it.
    pub(super) fn compact_item(&mut self, method: &str, item: &Value) {
        if item["kind"] != "compaction" || item["trigger"] != "manual" {
            return;
        }
        let Some(id) = item["itemId"].as_str() else {
            return;
        };
        if self.compacted.contains(id) {
            return;
        }
        if let Some(compact) = &mut self.compact {
            compact.taken = true;
            self.start_deadline = None;
        }
        if method == "item/completed" {
            self.compacted.insert(id.to_owned());
            let failed = item["outcome"] == "failed";
            let error = item["reason"].as_str().filter(|_| failed);
            self.settle_compact(!failed, error.map(str::to_owned));
        }
    }

    /// Ends the pending command with one Result, as a `success` or with `error`, unless a Stop
    /// already did. The next message may go out then.
    pub(super) fn settle_compact(&mut self, success: bool, error: Option<String>) {
        let Some(compact) = self.compact.take() else {
            return;
        };
        if let Some(text) = compact.text {
            let kept = compact.taken || success;
            self.ready.extend(
                self.translator
                    .manual_ended(Some((&text, kept)), success, error),
            );
        }
    }

    /// Ends the pending command for the user and returns waiting messages as untaken,
    /// even when the command has already settled.
    /// Muse can't cancel a compaction, so the next message still waits until it is done.
    pub(super) fn stop_compact(&mut self) {
        let text = self
            .compact
            .as_mut()
            .and_then(|compact| compact.text.take());
        if text.is_none() && self.queued.is_empty() {
            return;
        }
        self.return_queued();
        let replay = text.as_deref().map(|text| (text, true));
        self.ready
            .extend(self.translator.manual_ended(replay, false, None));
    }
}
