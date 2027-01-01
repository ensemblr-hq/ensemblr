//! The start of an agent on any Harness, as the log writes it down
//! (ADR 0325).

use concierge_core::{Harness, TaskId};
use uuid::Uuid;

use super::StoredActivity;
use crate::event::TaskActivity;

impl StoredActivity {
    /// How the log keeps that the call `call` in the Task `task` started an
    /// agent on `harness`, with `model` and `description`.
    pub(super) fn from_agent_started(
        task: Uuid,
        call: &str,
        harness: Harness,
        model: Option<&str>,
        description: &str,
    ) -> Self {
        Self::AgentStarted {
            task,
            call: call.to_owned(),
            harness: harness.word().to_owned(),
            model: model.map(str::to_owned),
            description: description.to_owned(),
        }
    }

    /// A recorded start of an agent read back, or `None` for anything else
    /// and for one on a Harness only a newer Concierge knows: its call then
    /// shows as any other tool call does.
    pub(super) fn to_agent_started(&self) -> Option<TaskActivity> {
        let Self::AgentStarted {
            task,
            call,
            harness,
            model,
            description,
        } = self
        else {
            return None;
        };
        Some(TaskActivity::AgentStarted {
            task: TaskId::from_uuid(*task),
            call: call.clone(),
            harness: Harness::from_word(harness)?,
            model: model.clone(),
            description: description.clone(),
        })
    }
}
