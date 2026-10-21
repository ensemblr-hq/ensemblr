//! Moving a Task to another Harness until its conversation starts
//! (ADR 0088).

use concierge_core::Harness;
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, FailureKind, TaskStatus, Update};

use super::{Actor, Conversation, McpStatus, Stale};
use crate::connectors::Launched;
use crate::remembered;
use crate::task::record;

impl Actor {
    /// Moves the Task to `harness`, on the model and thinking level a new
    /// Task on it starts with. Refused in a Task another Account started,
    /// once the conversation has started or a message is on its way, and
    /// for a Harness this Machine doesn't have.
    pub(super) async fn set_harness(&mut self, harness: Harness) -> Result<(), Failure> {
        if harness == self.task.harness() {
            return Ok(());
        }
        self.refuse_not_owner("choose the program it runs on")?;
        self.refuse_started_conversation()?;
        if !self.shared.installed_harnesses().contains(&harness) {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                format!("{harness} isn't installed on this computer."),
            ));
        }
        let (model, level) =
            remembered::model::for_new_task_on(&self.shared.store, &self.shared.offered, harness)
                .await?;
        let task = self.task.id();
        self.record(vec![
            TaskEvent::HarnessChanged {
                task,
                harness,
                model: model.clone(),
                level,
            }
            .into(),
        ])
        .await?;
        tracing::info!(%task, %harness, "the Task moved to another Harness before its first message");
        self.task = self
            .task
            .clone()
            .with_harness(harness)
            .with_model(model)
            .with_thinking_level(level);
        self.harness_switched().await;
        Ok(())
    }

    /// Whether the Task can still move to another Harness, as clients are
    /// told.
    pub(super) const fn can_change_harness(&self) -> bool {
        record::can_change_harness(
            !matches!(self.conversation, Conversation::NotStarted),
            self.is_anothers(),
        )
    }

    /// Refuses a change of Harness once the conversation has started, or
    /// while a message to start it is on its way here or another Machine
    /// runs a turn in the Task.
    fn refuse_started_conversation(&self) -> Result<(), Failure> {
        let on_its_way = self.preparing.is_some()
            || !self.held_remote.is_empty()
            || self.has_turn()
            || matches!(self.status, TaskStatus::Elsewhere { .. });
        if self.conversation != Conversation::NotStarted || on_its_way {
            let harness = self.task.harness();
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "This Task has started on {harness}, so it stays on {harness}. Start a new \
                     Task to use another."
                ),
            ));
        }
        Ok(())
    }

    /// The conversation got as far as `stage`, unless it is further on
    /// already. Once it has started, clients stop offering another
    /// Harness.
    pub(super) fn conversation_reached(&mut self, stage: Conversation) {
        let was = self.conversation;
        self.conversation = was.max(stage);
        if was == Conversation::NotStarted && self.conversation != was {
            self.changed();
        }
    }

    /// The Task runs on another Harness now. What the old one started for
    /// it stops, such as the warm `claude` a plain Chat took (ADR 0023),
    /// and the composer is offered what the new one offers.
    pub(super) async fn harness_switched(&mut self) {
        self.stop_session().await;
        self.launched_model = None;
        self.effort = None;
        self.connectors = Launched::default();
        self.failed_servers.clear();
        self.mcp_status = McpStatus::default();
        self.stale = Stale::default();
        self.options = None;
        self.offered = self.shared.offered_by(self.task.harness()).watch();
        let options = self.offered.borrow_and_update().clone();
        self.broadcast(&Update::OptionsChanged { options });
        self.changed();
    }
}
