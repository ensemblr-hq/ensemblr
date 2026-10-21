//! Attaching and detaching the Task's Folders.
//!
//! `claude` gets its Folders with `--add-dir` when it starts, and can't
//! take new ones while it runs. So a change marks the running `claude` as
//! stale, and it starts again, resuming the same session, before the next
//! message. A turn in progress keeps going with the Folders it had. A
//! change to what its system prompt says does the same (ADR 0036).

use std::path::PathBuf;

use concierge_core::{Folder, ProjectId};
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, FailureKind};

use super::{Actor, Slot};
use crate::folder;

/// What only the Account that started a shared Task does to it.
const CHANGE_FOLDERS: &str = "change its Folders";

impl Actor {
    pub(super) async fn attach_folder(&mut self, folder: Folder) -> Result<(), Failure> {
        self.refuse_not_owner(CHANGE_FOLDERS)?;
        if self.task.own_folders().contains(&folder) {
            return Ok(());
        }
        let task = self.task.id();
        self.record(vec![
            TaskEvent::FolderAttached {
                task,
                folder: folder.clone(),
            }
            .into(),
        ])
        .await?;
        self.task = self.task.clone().with_folder(folder);
        self.folders_changed();
        Ok(())
    }

    pub(super) async fn detach_folder(&mut self, candidates: &[PathBuf]) -> Result<(), Failure> {
        self.refuse_not_owner(CHANGE_FOLDERS)?;
        let folder = folder::find(self.task.own_folders(), candidates)
            .cloned()
            .ok_or_else(|| {
                let path = candidates
                    .first()
                    .map_or_else(String::new, |path| path.display().to_string());
                Failure::new(
                    FailureKind::InvalidRequest,
                    format!(
                        "{path} isn't attached to this Task itself. A Folder that comes from its \
                         Project is detached from the Project."
                    ),
                )
            })?;
        let task = self.task.id();
        self.record(vec![
            TaskEvent::FolderDetached {
                task,
                folder: folder.clone(),
            }
            .into(),
        ])
        .await?;
        self.task = self.task.clone().without_folder(&folder);
        self.folders_changed();
        Ok(())
    }

    /// Records where this Machine has the Task's own Folder attached under
    /// one of `candidates`, or with `None` that it has it nowhere, and
    /// tells the Task's clients (ADR 0076). A Folder of its Project is
    /// mapped through the Project.
    pub(super) async fn map_folder(
        &mut self,
        candidates: &[PathBuf],
        path: Option<Folder>,
    ) -> Result<(), Failure> {
        let folder = folder::find(self.task.own_folders(), candidates)
            .cloned()
            .ok_or_else(|| {
                let path = candidates
                    .first()
                    .map_or_else(String::new, |path| path.display().to_string());
                Failure::new(
                    FailureKind::InvalidRequest,
                    format!(
                        "{path} isn't attached to this Task itself. A Folder that comes from its \
                         Project is mapped on the Project."
                    ),
                )
            })?;
        let task = self.task.id();
        self.record(vec![TaskEvent::FolderMapped { task, folder, path }.into()])
            .await?;
        self.folders_changed();
        Ok(())
    }

    /// `project` changed its Folders or its name, which a `claude` in it
    /// starts with.
    pub(super) fn project_changed(&mut self, project: ProjectId) {
        if self.task.project() == Some(project) {
            self.mark_stale();
        }
    }

    fn folders_changed(&mut self) {
        self.mark_stale();
        self.changed();
    }

    /// A running or starting `claude` has the old Folders or system prompt.
    pub(super) fn mark_stale(&mut self) {
        if !matches!(self.session, Slot::Stopped) {
            self.stale.settings = true;
        }
    }
}
