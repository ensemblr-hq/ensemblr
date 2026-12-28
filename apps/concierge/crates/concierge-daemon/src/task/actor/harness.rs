//! Moving a Task to another Harness until its conversation starts
//! (ADR 0088).

use concierge_core::Harness;
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, FailureKind, TaskStatus, Update};

use super::remote::read_task;
use super::{Actor, Conversation, McpStatus, Stale};
use crate::connectors::Launched;
use crate::remembered;
use crate::task::record;

impl Actor {
    /// Moves the Task to `harness`, on the model and thinking level a new
    /// Task on it starts with. Refused in a Task another Account started,
    /// once the conversation has started or a message is on its way, and
    /// for a Harness this Machine doesn't have. The Grants `harness` can't
    /// use are switched off.
    pub(super) async fn set_harness(&mut self, harness: Harness) -> Result<(), Failure> {
        self.refuse_not_owner("choose the program it runs on")?;
        if self.harness_fixed() {
            return Err(self.fixed_harness());
        }
        if harness == self.task.harness() {
            return Ok(());
        }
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
        // Another Machine's first message may be in the store already and
        // still on its way to this actor. The fold then kept the Harness,
        // and so does the Task here.
        if let Some(fresh) = read_task(&self.shared, task).await
            && fresh.task.harness() != harness
        {
            tracing::info!(%task, "the Task's conversation started elsewhere; its Harness stays");
            self.conversation_reached(fresh.conversation);
            return Err(self.fixed_harness());
        }
        tracing::info!(%task, %harness, "the Task moved to another Harness before its first message");
        self.task = self
            .task
            .clone()
            .with_harness(harness)
            .with_model(model)
            .with_thinking_level(level);
        let dropped = self.drop_idle_grants().await;
        self.harness_switched().await;
        dropped
    }

    /// Switches off the Grants the Task's Harness can't use, after a change
    /// of Harness. Switching back doesn't switch them on again.
    async fn drop_idle_grants(&mut self) -> Result<(), Failure> {
        let working = self.task.access().working_on(self.task.harness()).grants();
        let task = self
            .task
            .access()
            .grants()
            .iter()
            .filter(|grant| !working.contains(*grant))
            .fold(self.task.clone(), |task, grant| task.without_grant(grant));
        if task == self.task {
            return Ok(());
        }
        self.record_access(&task).await?;
        self.task = task;
        Ok(())
    }

    /// Whether the Task can still move to another Harness, as clients are
    /// told: the same test [`Actor::set_harness`] makes.
    pub(super) fn can_change_harness(&self) -> bool {
        record::can_change_harness(self.harness_fixed(), self.is_anothers())
    }

    /// Whether the Task's Harness is fixed, or about to be: its
    /// conversation has started, or a message to start it is on its way
    /// here, or another Machine runs a turn in it.
    pub(super) fn harness_fixed(&self) -> bool {
        self.conversation != Conversation::NotStarted
            || self.preparing.is_some()
            || !self.held_remote.is_empty()
            || self.has_turn()
            || matches!(self.status, TaskStatus::Elsewhere { .. })
    }

    /// The refusal of a change of Harness once it is fixed.
    fn fixed_harness(&self) -> Failure {
        let harness = self.task.harness();
        Failure::new(
            FailureKind::InvalidRequest,
            format!(
                "This Task has started on {harness}, so it stays on {harness}. Start a new Task \
                 to use another."
            ),
        )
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
