//! One pending manual compaction, separate from model turns.

use super::{MuseSession, OPEN_TIMEOUT, Reply};
use ensemblr_harness::SessionError;
use serde_json::{Value, json};

/// Recognizes the leading slash word in `text` before daemon context is appended.
pub(super) fn is_compact(text: &str) -> bool {
    text.split_whitespace().next() == Some("/compact")
}

/// One manual compaction reserved before its RPC can deliver notifications.
pub(super) struct ManualCompact {
    pub(super) text: String,
    pub(super) accepted: bool,
    pub(super) item: Option<String>,
    pub(super) completion: Option<Value>,
    pub(super) reply: Option<Reply>,
    queued: bool,
}

impl MuseSession {
    /// Reserves manual compaction of `text` before writing, settling early completion after acceptance.
    pub(super) async fn start_compact(&mut self, text: &str) -> Result<(), SessionError> {
        self.compact = Some(ManualCompact {
            text: text.to_owned(),
            accepted: false,
            item: None,
            completion: None,
            reply: None,
            queued: false,
        });
        let result = self
            .call(
                "session/compact",
                json!({"sessionId": self.id.to_string()}),
                OPEN_TIMEOUT,
            )
            .await;
        match result {
            Ok(_) => {
                if let Some(compact) = &mut self.compact {
                    compact.accepted = true;
                }
                self.start_deadline = None;
                self.finish_compact();
                Ok(())
            }
            Err(SessionError::Timeout(timeout)) => {
                self.compact_timed_out();
                Err(SessionError::Timeout(timeout))
            }
            Err(SessionError::Refused(error)) => {
                self.compact = None;
                Err(SessionError::Refused(error))
            }
            Err(error) => {
                if let Some(compact) = &mut self.compact {
                    compact.accepted = compact.item.is_some();
                }
                self.finish_compact();
                Err(error.after_write())
            }
        }
    }

    /// Starts queued `text` with a detached reply so cancelled event polls cannot lose acceptance.
    pub(super) fn begin_queued_compact(&mut self, text: &str) {
        self.compact = Some(ManualCompact {
            text: text.to_owned(),
            accepted: false,
            item: None,
            completion: None,
            reply: None,
            queued: true,
        });
        match self.request(
            "session/compact",
            json!({"sessionId": self.id.to_string()}),
            OPEN_TIMEOUT,
        ) {
            Ok(reply) => {
                if let Some(compact) = &mut self.compact {
                    compact.reply = Some(Box::pin(reply));
                }
            }
            Err(error) => self.reject_compact(error.to_string()),
        }
    }

    /// Gives an unanswered compaction one second for completion evidence before retiring it.
    pub(super) fn compact_timed_out(&mut self) {
        if let Some(compact) = &mut self.compact {
            compact.accepted = compact.item.is_some();
        }
        self.start_deadline = self
            .compact
            .as_ref()
            .filter(|compact| !compact.accepted)
            .map(|_| tokio::time::Instant::now() + std::time::Duration::from_secs(1));
        self.finish_compact();
    }

    /// Rejects the already queued manual operation with `error`, without claiming Muse kept it.
    pub(super) fn reject_compact(&mut self, error: String) {
        self.start_deadline = None;
        if let Some(compact) = self.compact.take() {
            self.ready
                .extend(self.translator.manual_refused(&compact.text, error));
        }
    }

    /// Records a matching manual `item` from `method`, ignoring automatic and repeated items.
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
        let Some(compact) = &mut self.compact else {
            return;
        };
        if compact.item.as_deref().is_some_and(|known| known != id) {
            return;
        }
        compact.item = Some(id.to_owned());
        if self.start_deadline.is_some() && compact.reply.is_none() {
            compact.accepted = true;
            self.start_deadline = None;
        }
        if method == "item/completed" {
            compact.completion = Some(item.clone());
            self.compacted.insert(id.to_owned());
        }
    }

    /// Settles an accepted completed manual operation once without changing the model turn.
    pub(super) fn finish_compact(&mut self) {
        if !self
            .compact
            .as_ref()
            .is_some_and(|compact| compact.accepted && compact.completion.is_some())
        {
            return;
        }
        let Some(compact) = self.compact.take() else {
            return;
        };
        let Some(item) = compact.completion else {
            return;
        };
        self.start_deadline = None;
        let success = item["outcome"] != "failed";
        let error = item["failureReason"].as_str().map(str::to_owned);
        self.ready.extend(
            self.translator
                .manual_compacted(&compact.text, success, error),
        );
    }

    /// Settles outstanding manual work with `why` when its process ends.
    pub(super) fn fail_compact(&mut self, why: &str) {
        if let Some(compact) = &mut self.compact
            && compact.completion.is_some()
        {
            compact.accepted = true;
            self.finish_compact();
            return;
        }
        if let Some(compact) = self.compact.take() {
            if compact.accepted || compact.item.is_some() {
                self.ready.extend(self.translator.manual_compacted(
                    &compact.text,
                    false,
                    Some(why.to_owned()),
                ));
            } else if compact.queued {
                self.ready.extend(
                    self.translator
                        .manual_refused(&compact.text, why.to_owned()),
                );
            }
        }
    }
}
