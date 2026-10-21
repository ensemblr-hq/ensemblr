//! Attaching and detaching the Task's Folders, and making them read only.
//!
//! `claude` gets its Folders with `--add-dir` when it starts, and can't
//! take new ones while it runs. So a change marks the running `claude` as
//! stale, and it starts again, resuming the same session, before the next
//! message. A turn in progress keeps going with the Folders it had. A
//! change to what its system prompt says does the same (ADR 0036).
//!
//! A Folder that becomes read only narrows what the Task can do, so it
//! stops Claude at once; one that becomes read and write again waits for
//! the turn (ADR 0083, 0092). What counts is the Task's mode for the
//! Folder, the stricter of its Project's and its own.

use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::Arc;

use concierge_core::{Folder, FolderMode, Project, ProjectId};
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, FailureKind, WaitingChange};

use super::{Actor, Slot};
use crate::folder;
use crate::registry::internal;

/// What only the Account that started a shared Task does to it.
const CHANGE_FOLDERS: &str = "change its Folders";

impl Actor {
    /// Attaches `folder`, `mode`. A Folder the Task has already becomes
    /// `mode`.
    pub(super) async fn attach_folder(
        &mut self,
        folder: Folder,
        mode: FolderMode,
    ) -> Result<(), Failure> {
        self.refuse_not_owner(CHANGE_FOLDERS)?;
        if self.task.own_folders().contains(&folder) {
            let project = self.project().await?;
            return self
                .change_folder_mode(folder, mode, project.as_ref())
                .await;
        }
        let task = self.task.id();
        self.record(vec![
            TaskEvent::FolderAttached {
                task,
                folder: folder.clone(),
                mode,
            }
            .into(),
        ])
        .await?;
        self.task = self
            .task
            .clone()
            .with_folder(folder.clone())
            .with_folder_mode(folder, mode);
        self.folders_changed();
        Ok(())
    }

    /// Makes the Folder attached under one of `candidates`, the Task's own
    /// or its Project's, `mode` for the Task. A Folder its Project keeps
    /// read only can't become writable here.
    pub(super) async fn set_folder_mode(
        &mut self,
        candidates: &[PathBuf],
        mode: FolderMode,
    ) -> Result<(), Failure> {
        self.refuse_not_owner(CHANGE_FOLDERS)?;
        let project = self.project().await?;
        let path = candidates
            .first()
            .map_or_else(String::new, |path| path.display().to_string());
        let folder = folder::find(self.task.own_folders(), candidates)
            .or_else(|| {
                project
                    .as_ref()
                    .and_then(|project| folder::find(project.folders(), candidates))
            })
            .cloned()
            .ok_or_else(|| {
                Failure::new(
                    FailureKind::InvalidRequest,
                    format!("{path} isn't one of this Task's Folders, or its Project's."),
                )
            })?;
        if let Some(project) = &project
            && !mode.is_read_only()
            && project.folder_mode(&folder).is_read_only()
        {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "{path} is read only in the Project {}, so a Task in it can't write to it. \
                     Change it in the Project's settings.",
                    project.name()
                ),
            ));
        }
        self.change_folder_mode(folder, mode, project.as_ref())
            .await
    }

    /// Records that the Task says `folder` is `mode` from now on, and
    /// stops Claude or makes the change wait, as the Task's mode for it,
    /// with `project`'s, narrows or widens.
    async fn change_folder_mode(
        &mut self,
        folder: Folder,
        mode: FolderMode,
        project: Option<&Project>,
    ) -> Result<(), Failure> {
        if self.task.own_folder_mode(&folder) == mode {
            return Ok(());
        }
        let before = self.task.folder_mode(&folder, project);
        let changed = self.task.clone().with_folder_mode(folder.clone(), mode);
        let after = changed.folder_mode(&folder, project);
        let stopped = after > before && self.stop_for_narrowing().await;
        let task = self.task.id();
        self.record(vec![
            TaskEvent::FolderModeChanged {
                task,
                folder: folder.clone(),
                mode,
            }
            .into(),
        ])
        .await?;
        self.task = changed;
        self.folder_mode_changed(&folder, before, after, stopped)
            .await;
        self.changed();
        Ok(())
    }

    /// The Task's mode for `folder` went from `before` to `after`: Claude,
    /// `stopped` if that narrowing stopped it, starts again with it, or it
    /// waits for the turn.
    async fn folder_mode_changed(
        &mut self,
        folder: &Folder,
        before: FolderMode,
        after: FolderMode,
        stopped: bool,
    ) {
        match before.cmp(&after) {
            Ordering::Less => {
                let reason = format!("{} became read only", folder.path().display());
                self.narrowed(stopped, &reason).await;
            }
            Ordering::Greater => self.widened(WaitingChange::Writable).await,
            Ordering::Equal => {}
        }
    }

    /// `project` made its `folder` `mode`. For a Task in it that doesn't
    /// keep the Folder read only itself, that narrows or widens what it can
    /// do.
    pub(super) async fn project_folder_mode_changed(
        &mut self,
        project: ProjectId,
        folder: &Folder,
        mode: FolderMode,
    ) {
        // A Folder the Task keeps read only itself stays read only.
        if self.task.project() != Some(project) || self.task.own_folder_mode(folder).is_read_only()
        {
            return;
        }
        // The Project records a mode only when it changes.
        let before = FolderMode::read_only_if(!mode.is_read_only());
        let stopped = mode > before && self.stop_for_narrowing().await;
        self.folder_mode_changed(folder, before, mode, stopped)
            .await;
    }

    /// The Task's Project as the store has it now.
    // `&mut`: the actor isn't `Sync`, so a shared borrow can't cross the await.
    async fn project(&mut self) -> Result<Option<Project>, Failure> {
        let Some(project) = self.task.project() else {
            return Ok(None);
        };
        Arc::clone(&self.shared)
            .store
            .read(move |reader| reader.project(project))
            .await
            .map_err(|error| internal(&error))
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
