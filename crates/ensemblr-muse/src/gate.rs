//! Both hooks: the command hook holds a call for the caller, and the wire
//! hook has the last word.

mod last_word;
mod project_hooks;
mod shell_env;

use ensemblr_harness::{Event, PermissionDecision, PermissionRequestId};
use serde_json::{Value, json};

/// The tool calls of one process that wait for a verdict.
#[derive(Debug, Default)]
pub(crate) struct Gate {}

impl Gate {
    /// The next event the hooks make, such as a permission request. Never
    /// returns until the relay is built. Cancel safe.
    pub(crate) async fn next_event(&mut self) -> Event {
        std::future::pending().await
    }

    /// The `result` answering the wire hook's request with `params`. Denies
    /// every call until the last word is built: Muse runs a call whose
    /// answer it can't read, so the shape is `answer` and `reason` only.
    pub(crate) fn wire_request(&mut self, params: &Value) -> Value {
        let _ = params;
        json!({"answer": "deny", "reason": "Muse Code support isn't built yet."})
    }

    /// Answers the held call `id` with `decision`, and returns whether this
    /// gate held it.
    pub(crate) fn answer(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
    ) -> bool {
        let _ = (id, decision);
        false
    }

    /// Denies every call still held, as the process is gone, and returns
    /// their cancellation events.
    pub(crate) fn closed(&mut self) -> Vec<Event> {
        Vec::new()
    }
}
