//! Recording what happens and telling subscribers.

use std::mem;

use concierge_protocol::{
    Failure, FailureKind, Resolution, TaskInfo, TaskState, TaskStatus, TurnOutcome, Update,
};
use concierge_store::{Event, TaskActivity, TaskEvent};

use super::{Actor, Turn, describe};
use crate::task::record;

impl Actor {
    /// Appends `events` to the store and tells subscribers about them.
    pub(super) async fn record(&mut self, events: Vec<Event>) -> Result<(), Failure> {
        let recorded = self.shared.store.append(events).await.map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("Couldn't save to the history store: {}", describe(&error)),
            )
        })?;
        let mut renamed = false;
        for recorded in &recorded {
            self.last_activity = recorded.at.wall_millis();
            if let Event::Task(TaskEvent::Renamed { title, .. }) = &recorded.event {
                self.title = Some(title.to_string());
                renamed = true;
            }
            if let Some(entry) = record::entry(recorded) {
                self.last_entry = Some(entry.id);
                self.broadcast(&Update::Entry { entry });
            }
        }
        if renamed {
            self.changed();
        } else {
            self.shared.publish(&self.info());
        }
        Ok(())
    }

    /// Records what Claude did. A store that fails is logged; the Task goes
    /// on.
    pub(super) async fn record_activities(&mut self, activities: Vec<TaskActivity>) {
        if activities.is_empty() {
            return;
        }
        let events = activities.into_iter().map(Event::from).collect();
        if let Err(failure) = self.record(events).await {
            tracing::error!(task = %self.task.id(), %failure, "Claude's activity wasn't saved");
        }
    }

    pub(super) fn finish_turn(&mut self, outcome: TurnOutcome) {
        self.turn = Turn::default();
        self.partial.clear();
        self.broadcast(&Update::TurnFinished { outcome });
        if self.prompts.is_empty() {
            self.set_status(TaskStatus::Idle);
        }
    }

    pub(super) fn resolved(&mut self, request: String, resolution: Resolution) {
        self.broadcast(&Update::PermissionResolved {
            request,
            resolution,
        });
        if self.prompts.is_empty() && matches!(self.status, TaskStatus::AwaitingApproval) {
            self.set_status(if self.turn.running {
                TaskStatus::Working
            } else {
                TaskStatus::Idle
            });
        }
    }

    pub(super) fn withdraw_prompts(&mut self) {
        for waiting in mem::take(&mut self.prompts) {
            self.resolved(waiting.prompt.request, Resolution::Withdrawn);
        }
    }

    pub(super) fn set_status(&mut self, status: TaskStatus) {
        if self.status == status {
            return;
        }
        self.status = status.clone();
        self.broadcast(&Update::Status { status });
        self.shared.publish(&self.info());
    }

    /// The title, Approval mode or archive state changed.
    pub(super) fn changed(&mut self) {
        let task = self.info();
        self.broadcast(&Update::TaskChanged { task: task.clone() });
        self.shared.publish(&task);
    }

    pub(super) fn broadcast(&mut self, update: &Update) {
        self.subscribers
            .retain(|subscriber| subscriber.send(update.clone()));
    }

    pub(super) fn has_subscribers(&mut self) -> bool {
        self.subscribers
            .retain(|subscriber| !subscriber.is_closed());
        !self.subscribers.is_empty()
    }

    pub(super) fn info(&self) -> TaskInfo {
        TaskInfo {
            id: self.task.id(),
            title: self.title.clone(),
            archived: self.archived,
            access: self.task.access().level(),
            approval_mode: self.task.approval_mode(),
            status: self.status.clone(),
            created: self.created,
            last_activity: self.last_activity,
        }
    }

    pub(super) fn state(&self) -> TaskState {
        TaskState {
            task: self.info(),
            last_entry: self.last_entry,
            partial: (!self.partial.is_empty()).then(|| self.partial.clone()),
            prompts: self
                .prompts
                .iter()
                .map(|waiting| waiting.prompt.clone())
                .collect(),
        }
    }
}
