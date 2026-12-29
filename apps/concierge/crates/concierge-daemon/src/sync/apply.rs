//! Telling the UIs about what other Machines wrote, as if it had happened
//! here (ADR 0073).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use concierge_core::{Folder, FolderMode, MachineId, Project, ProjectId, TaskId};
use concierge_event::{AutomationEvent, Event, ProjectEvent, Recorded, TaskEvent};
use concierge_store::{Ingested, Reader};

use super::files;
use crate::registry::Registry;
use crate::storage;
use crate::task::record;

/// What a batch of events from other Machines changed, for the actors of
/// the Tasks it touched, the Task list's subscribers, the trigger engine and
/// the files that sync. `before` is every Project as it was before the
/// batch, or `None` if it wasn't read.
pub(super) async fn ingested(
    registry: &Arc<Registry>,
    ingested: Ingested,
    before: Option<Vec<Project>>,
) {
    let shared = &registry.shared;
    if ingested.added > 0 {
        tracing::info!(
            events = ingested.added,
            rebuilt = ingested.rebuilds,
            "took in events from other Machines"
        );
    }
    files::ingested(shared, &ingested.recorded);
    let connectors = ingested.recorded.iter().any(|recorded| {
        matches!(
            recorded.event,
            Event::Task(TaskEvent::ConnectorsChanged { .. } | TaskEvent::Moved { .. })
                | Event::Project(ProjectEvent::ConnectorsChanged { .. })
                | Event::Automation(AutomationEvent::ConnectorsChanged { .. })
        )
    });

    let sorted = Sorted::of(ingested.recorded, ingested.rebuilt_tasks);
    for (task, touch) in sorted.touched {
        registry
            .remote_events(task, touch.recorded, touch.rebuilt)
            .await;
    }

    if ingested.projects_changed {
        let after = projects_now(registry).await;
        for project in sorted.projects {
            registry.project_changed(project).await;
            if let (Some(after), Some(was)) = (
                after.as_ref(),
                before.as_ref().and_then(|projects| {
                    projects.iter().find(|candidate| candidate.id() == project)
                }),
            ) {
                let links = after
                    .iter()
                    .find(|candidate| candidate.id() == project)
                    .map_or(&[][..], Project::ensemblr_projects);
                if was.ensemblr_projects() != links {
                    registry
                        .project_ensemblr_projects_changed(project, was.ensemblr_projects(), links)
                        .await;
                }
            }
        }
        modes_changed(registry, before.as_deref(), sorted.moded, &sorted.detached).await;
        shared.publish_projects();
    }
    if ingested.automations_changed || ingested.runs_changed {
        if ingested.automations_changed {
            shared.triggers.reload(None).await;
        }
        shared.publish_automations();
    }
    // Open Connector reports ask again, as for a change made here.
    if connectors {
        shared.publish_connectors();
    }
    // Another Machine's Skills reach the next Task here (ADR 0090).
    if ingested.skills_changed {
        // Logged there; the next write or start tries again.
        let _ = crate::skills::write_out(shared).await;
    }
}

/// A batch sorted by what it touched.
#[derive(Default)]
struct Sorted {
    /// What it holds for each Task.
    touched: BTreeMap<TaskId, Touch>,
    /// The Projects it changed.
    projects: BTreeSet<ProjectId>,
    /// The Project Folders whose mode it may have changed, or that it may
    /// have detached, each once.
    moded: Vec<(ProjectId, Folder)>,
    /// Those among `moded` it detached, even if it attached them again.
    detached: Vec<(ProjectId, Folder)>,
}

impl Sorted {
    /// `recorded` sorted, with `rebuilt`, the Tasks whose rows were folded
    /// again.
    fn of(recorded: Vec<Recorded>, rebuilt: Vec<TaskId>) -> Self {
        let mut sorted = Self::default();
        for recorded in recorded {
            sorted.project_event(&recorded.event);
            // What `Files` events carry travels as files; the Task's actor
            // has nothing to fold from them.
            if matches!(recorded.event, Event::Files(_)) {
                continue;
            }
            if let Some(task) = recorded.event.task() {
                sorted
                    .touched
                    .entry(task)
                    .or_default()
                    .recorded
                    .push(recorded);
            }
        }
        for task in rebuilt {
            sorted.touched.entry(task).or_default().rebuilt = true;
        }
        sorted
    }

    /// Takes note of the Project `event` is about, and of a Folder whose
    /// mode it may have changed or that it detached.
    fn project_event(&mut self, event: &Event) {
        let Event::Project(event) = event else {
            return;
        };
        if let Some(project) = project_of(event) {
            self.projects.insert(project);
        }
        if let ProjectEvent::FolderDetached { project, folder } = event {
            self.detached.push((*project, folder.clone()));
        }
        if let ProjectEvent::FolderModeChanged {
            project, folder, ..
        }
        | ProjectEvent::FolderAttached {
            project, folder, ..
        }
        | ProjectEvent::FolderDetached { project, folder } = event
        {
            let touched = (*project, folder.clone());
            if !self.moded.contains(&touched) {
                self.moded.push(touched);
            }
        }
    }
}

/// Another Machine made a Project's Folder read only or read and write again,
/// or detached it: its Tasks here stop or wait as for a change here. Where the
/// batch leaves each of `moded` counts, against where it was `before`, and each
/// of `detached` counts whatever the batch leaves.
async fn modes_changed(
    registry: &Registry,
    before: Option<&[Project]>,
    moded: Vec<(ProjectId, Folder)>,
    detached: &[(ProjectId, Folder)],
) {
    if moded.is_empty() {
        return;
    }
    let after = projects_now(registry).await;
    let changes = mode_changes(before, after.as_deref(), moded, detached);
    for (project, folder, before, after) in changes {
        registry
            .project_folder_mode_changed(project, &folder, before, after)
            .await;
    }
}

/// Every Project as the store has it now, or `None`, logged, if it can't
/// be read.
pub(super) async fn projects_now(registry: &Registry) -> Option<Vec<Project>> {
    match registry
        .shared
        .store
        .read(|reader: &Reader| reader.projects())
        .await
    {
        Ok(projects) => Some(projects),
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Projects");
            None
        }
    }
}

/// A Project's Folder a batch changed: the Project, the Folder,
/// its mode before and its mode after.
type ModeChange = (ProjectId, Folder, FolderMode, Option<FolderMode>);

/// The Folders among `touched` whose mode differs between `before` and `after`,
/// the Projects before and after a batch. One its Project didn't have `before`
/// was attached, which changes nothing; one it no longer has `after` was
/// detached, and gets no mode there. Without `before`, a Folder counts as
/// having been read and write, so a read-only one still stops a turn. An
/// unreadable `after` narrows every touched Folder to read only.
///
/// One in `detached` that is there again `after` is detached first all the
/// same: the detach forgot every Machine's place for it (ADR 0076).
fn mode_changes(
    before: Option<&[Project]>,
    after: Option<&[Project]>,
    touched: Vec<(ProjectId, Folder)>,
    detached: &[(ProjectId, Folder)],
) -> Vec<ModeChange> {
    touched
        .into_iter()
        .filter_map(|(project, folder)| {
            let was = match before {
                Some(before) => match after {
                    Some(_) => mode_in(before, project, &folder)?,
                    None => mode_in(before, project, &folder).unwrap_or(FolderMode::ReadAndWrite),
                },
                None => FolderMode::ReadAndWrite,
            };
            let is = match after {
                Some(after) => mode_in(after, project, &folder),
                None => Some(FolderMode::ReadOnly),
            };
            Some((project, folder, was, is))
        })
        .flat_map(|(project, folder, was, is)| {
            let again = is.is_some() && detached.contains(&(project, folder.clone()));
            let gone = again.then(|| (project, folder.clone(), was, None));
            let changed = (is != Some(was)).then_some((project, folder, was, is));
            gone.into_iter().chain(changed)
        })
        .collect()
}

/// `folder`'s mode in `project` among `projects`, if that Project has it.
fn mode_in(projects: &[Project], project: ProjectId, folder: &Folder) -> Option<FolderMode> {
    projects
        .iter()
        .find(|candidate| candidate.id() == project)
        .filter(|found| found.folders().contains(folder))
        .map(|found| found.folder_mode(folder))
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
        | ProjectEvent::FolderMapped { project, .. }
        | ProjectEvent::EnsemblrProjectsSet { project, .. } => Some(*project),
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
            .read(move |reader: &Reader| {
                let Some(summary) = reader.task(task)? else {
                    return Ok(None);
                };
                let account = record::account::task_account(
                    reader,
                    task,
                    summary.task.project(),
                    summary.conversation_started,
                )?;
                Ok(Some((summary, account)))
            })
            .await
        {
            Ok(Some((summary, account))) => {
                let info = record::task_info(
                    &summary,
                    shared.status(task),
                    shared.lacks_harness(summary.task.harness()),
                    account,
                );
                for info in files::with_task_places(shared, vec![info]).await {
                    shared.publish(&info);
                }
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
    use concierge_core::{Folder, FolderMode, Name, Project, ProjectId};
    use concierge_event::ProjectEvent;
    use uuid::Uuid;

    use super::{mode_changes, project_of};

    fn album(folders: &[(&Folder, FolderMode)]) -> Project {
        let id = ProjectId::from_uuid(Uuid::from_u128(7));
        folders.iter().fold(
            Project::new(id, Name::new("Album").unwrap()),
            |project, (folder, mode)| {
                project
                    .with_folder((*folder).clone())
                    .with_folder_mode((*folder).clone(), *mode)
            },
        )
    }

    /// Photos went read only and back; Notes was attached again read only by
    /// another Machine; Taxes is new.
    #[test]
    fn a_batch_changes_a_folders_mode_only_where_it_leaves_it_against_where_it_was() {
        let photos = Folder::new("/home/me/Photos").unwrap();
        let notes = Folder::new("/home/me/Notes").unwrap();
        let id = ProjectId::from_uuid(Uuid::from_u128(7));
        let before = [album(&[
            (&photos, FolderMode::ReadAndWrite),
            (&notes, FolderMode::ReadAndWrite),
        ])];
        let taxes = Folder::new("/home/me/Taxes").unwrap();
        let after = [album(&[
            (&photos, FolderMode::ReadAndWrite),
            (&notes, FolderMode::ReadOnly),
            (&taxes, FolderMode::ReadOnly),
        ])];
        let touched = vec![(id, photos), (id, notes.clone()), (id, taxes)];

        let changes = mode_changes(Some(&before), Some(&after), touched.clone(), &[]);
        let unknown = mode_changes(None, Some(&after), touched, &[]);

        assert_eq!(
            changes,
            [(
                id,
                notes,
                FolderMode::ReadAndWrite,
                Some(FolderMode::ReadOnly)
            )]
        );
        assert_eq!(unknown.len(), 2, "{unknown:?}");
    }

    #[test]
    fn a_folder_a_project_no_longer_has_was_detached() {
        let photos = Folder::new("/home/me/Photos").unwrap();
        let before = [album(&[(&photos, FolderMode::ReadOnly)])];
        let after = [album(&[])];
        let id = before[0].id();

        assert_eq!(
            mode_changes(Some(&before), Some(&after), vec![(id, photos.clone())], &[]),
            [(id, photos, FolderMode::ReadOnly, None)]
        );
    }

    #[test]
    fn unreadable_projects_narrow_touched_folders() {
        let folder = Folder::new("/home/me/Photos").unwrap();
        let project = album(&[(&folder, FolderMode::ReadAndWrite)]);
        let id = project.id();
        assert_eq!(
            mode_changes(Some(&[project]), None, vec![(id, folder.clone())], &[]),
            [(
                id,
                folder,
                FolderMode::ReadAndWrite,
                Some(FolderMode::ReadOnly)
            )]
        );
    }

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
