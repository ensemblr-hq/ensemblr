//! Telling the UIs about what other Machines wrote, as if it had happened
//! here (ADR 0073).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use concierge_core::{MachineId, ProjectId, TaskId};
use concierge_event::{Event, ProjectEvent, Recorded, TaskEvent};
use concierge_store::{Ingested, Reader};

use super::files;
use crate::registry::Registry;
use crate::storage;
use crate::task::record;

/// What a batch of events from other Machines changed, for the actors of
/// the Tasks it touched, the Task list's subscribers, the trigger engine and
/// the files that sync.
pub(super) async fn ingested(registry: &Arc<Registry>, ingested: Ingested) {
    let shared = &registry.shared;
    if ingested.added > 0 {
        tracing::info!(
            events = ingested.added,
            rebuilt = ingested.rebuilds,
            "took in events from other Machines"
        );
    }
    files::ingested(shared, &ingested.recorded);

    let mut touched: BTreeMap<TaskId, Touch> = BTreeMap::new();
    let mut projects: BTreeSet<ProjectId> = BTreeSet::new();
    let mut modes = Vec::new();
    for recorded in ingested.recorded {
        if let Event::Project(event) = &recorded.event
            && let Some(project) = project_of(event)
        {
            projects.insert(project);
        }
        if let Event::Project(ProjectEvent::FolderModeChanged {
            project,
            folder,
            mode,
        }) = &recorded.event
        {
            modes.push((*project, folder.clone(), *mode));
        }
        // What `Files` events carry travels as files; the Task's actor
        // has nothing to fold from them.
        if matches!(recorded.event, Event::Files(_)) {
            continue;
        }
        if let Some(task) = recorded.event.task() {
            touched.entry(task).or_default().recorded.push(recorded);
        }
    }
    for task in ingested.rebuilt_tasks {
        touched.entry(task).or_default().rebuilt = true;
    }
    for (task, touch) in touched {
        registry
            .remote_events(task, touch.recorded, touch.rebuilt)
            .await;
    }

    if ingested.projects_changed {
        for project in projects {
            registry.project_changed(project).await;
        }
        // Another Machine made a Project's Folder read only, or read and
        // write again: its Tasks here stop or wait as for a change here.
        for (project, folder, mode) in modes {
            registry
                .project_folder_mode_changed(project, &folder, mode)
                .await;
        }
        shared.publish_projects();
    }
    if ingested.automations_changed || ingested.runs_changed {
        if ingested.automations_changed {
            shared.triggers.reload(None).await;
        }
        shared.publish_automations();
    }
    // Another Machine's Skills reach the next Task here (ADR 0090).
    if ingested.skills_changed {
        // Logged there; the next write or start tries again.
        let _ = crate::skills::write_out(shared).await;
    }
}

/// What a batch holds for one Task.
#[derive(Default)]
struct Touch {
    recorded: Vec<Recorded>,
    /// The Task's rows were emptied and folded again.
    rebuilt: bool,
}

/// The Project `event` is about, if this version knows how to say.
fn project_of(event: &ProjectEvent) -> Option<ProjectId> {
    match event {
        ProjectEvent::Created(project) => Some(project.id()),
        ProjectEvent::Renamed { project, .. }
        | ProjectEvent::FolderAttached { project, .. }
        | ProjectEvent::FolderModeChanged { project, .. }
        | ProjectEvent::FolderDetached { project, .. }
        | ProjectEvent::Placed { project, .. }
        | ProjectEvent::Deleted { project }
        | ProjectEvent::ConnectorsChanged { project, .. }
        | ProjectEvent::FolderMapped { project, .. } => Some(*project),
        _ => None,
    }
}

impl Registry {
    /// Tells `task` what other Machines wrote in it: its actor if it has
    /// one, otherwise the Task list. A Task another Machine deleted is
    /// cleaned up as one deleted here: its Scratch and its Claude Code
    /// session go to the trash.
    pub(crate) async fn remote_events(&self, task: TaskId, recorded: Vec<Recorded>, rebuilt: bool) {
        let deleted = recorded
            .iter()
            .any(|recorded| matches!(recorded.event, Event::Task(TaskEvent::Deleted { .. })));
        if let Some(handle) = self.running(task).await {
            handle.remote(recorded, rebuilt);
            if deleted {
                // Returns once the actor ended, so nothing is still working
                // in what goes to the trash.
                handle.stop().await;
            }
        } else {
            self.publish_stored(task).await;
        }
        if deleted {
            self.forget_deleted(task).await;
        }
    }

    /// Cleans up after a Task another Machine deleted, as [`Registry::delete_task`]
    /// does for one deleted here.
    async fn forget_deleted(&self, task: TaskId) {
        storage::trash_deleted_task(self, task, Vec::new()).await;
        files::forget_task(&self.shared, task).await;
    }

    /// Tells `task`'s actor that someone in another Account, at `email` on
    /// `machine`, types in it, or stopped. A Task without an actor has
    /// nobody watching it, and nothing keeps it.
    pub(crate) async fn typing(
        &self,
        task: TaskId,
        email: String,
        machine: MachineId,
        typing: bool,
    ) {
        if let Some(handle) = self.running(task).await {
            handle.typing(email, machine, typing);
        }
    }

    /// Tells `task`'s actor, or the Task list when it has none, that the
    /// turns other Machines run changed.
    pub(crate) async fn turns_changed(&self, task: TaskId) {
        if let Some(handle) = self.running(task).await {
            handle.turns_changed();
        } else {
            self.publish_stored(task).await;
        }
    }

    /// Tells the Task list how the store has `task` now: changed, or deleted
    /// when it is gone.
    async fn publish_stored(&self, task: TaskId) {
        let shared = &self.shared;
        match shared
            .store
            .read(move |reader: &Reader| reader.task(task))
            .await
        {
            Ok(Some(summary)) => {
                shared.publish(&record::task_info(
                    &summary,
                    shared.status(task),
                    shared.lacks_harness(summary.task.harness()),
                ));
            }
            Ok(None) => shared.publish_deleted(task),
            Err(error) => {
                tracing::warn!(%task, %error, "couldn't read a Task other Machines changed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{Name, ProjectId};
    use concierge_event::ProjectEvent;
    use uuid::Uuid;

    use super::project_of;

    #[test]
    fn a_project_event_names_its_project() {
        let project = ProjectId::from_uuid(Uuid::from_u128(7));
        let event = ProjectEvent::Renamed {
            project,
            name: Name::new("Taxes").unwrap(),
        };

        assert_eq!(project_of(&event), Some(project));
    }
}
