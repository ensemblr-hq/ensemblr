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
//! the turn (ADR 0083, 0093). What counts is the Task's mode for the
//! Folder, the stricter of its Project's and its own. Detaching a Folder,
//! the Task's own or its Project's, stops Claude at once too, unless the
//! Task still has it another way (ADR 0297).

use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::Arc;

use concierge_core::{ConnectorChoices, Folder, FolderMode, Project, ProjectId, Task};
use concierge_event::{Event, Recorded, TaskEvent};
use concierge_protocol::{Failure, FailureKind, WaitingChange};
use concierge_store::Cursor;

use super::remote::read_task;
use super::{Actor, Command, Slot};
use crate::registry::internal;
use crate::{connectors, folder};

/// What only the Account that started a shared Task does to it.
const CHANGE_FOLDERS: &str = "change its Folders";

impl Actor {
    /// Attaches `folder`, `mode`. A Folder the Task has already becomes
    /// `mode`. One it reaches through its Project changes its mode for the
    /// Task as [`Actor::set_folder_mode`] would, and one it doesn't reach
    /// at all simply starts `mode`.
    pub(super) async fn attach_folder(
        &mut self,
        folder: Folder,
        mode: FolderMode,
    ) -> Result<(), Failure> {
        self.refuse_not_owner(CHANGE_FOLDERS)?;
        let project = self.project().await?;
        if self.task.own_folders().contains(&folder) {
            let path = folder.path().display().to_string();
            refuse_writing(project.as_ref(), &folder, mode, &path)?;
            return self
                .change_folder_mode(folder, mode, project.as_ref())
                .await;
        }
        let reached = project
            .as_ref()
            .is_some_and(|project| project.folders().contains(&folder));
        if reached {
            refuse_writing(
                project.as_ref(),
                &folder,
                mode,
                &folder.path().display().to_string(),
            )?;
        }
        let task = self.task.id();
        let event = TaskEvent::FolderAttached {
            task,
            folder: folder.clone(),
            mode,
        };
        let changed = self
            .task
            .clone()
            .with_folder(folder.clone())
            .with_folder_mode(folder.clone(), mode);
        if reached {
            self.record_mode_change(folder, event, changed, project.as_ref())
                .await?;
        } else {
            // A Folder the Task didn't reach has no mode to narrow or widen,
            // whatever a mark left from an earlier detach says.
            self.record(vec![event.into()]).await?;
            self.task = changed;
        }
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
        refuse_writing(project.as_ref(), &folder, mode, &path)?;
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
        let task = self.task.id();
        let event = TaskEvent::FolderModeChanged {
            task,
            folder: folder.clone(),
            mode,
        };
        let changed = self.task.clone().with_folder_mode(folder.clone(), mode);
        self.record_mode_change(folder, event, changed, project)
            .await?;
        self.changed();
        Ok(())
    }

    /// Records `event`, which makes the Task `changed`, and stops Claude or
    /// makes the change wait, as that narrows or widens the Task's mode for
    /// `folder` with `project`'s.
    async fn record_mode_change(
        &mut self,
        folder: Folder,
        event: TaskEvent,
        changed: Task,
        project: Option<&Project>,
    ) -> Result<(), Failure> {
        let before = self.task.folder_mode(&folder, project);
        let after = changed.folder_mode(&folder, project);
        // Claude stops before the change is recorded. That fails safe: if
        // recording fails, Claude stopped for nothing, but it never kept
        // writing to a Folder the user had just made read only.
        let stopped = after > before && self.stop_for_narrowing().await;
        self.record(vec![event.into()]).await?;
        self.task = changed;
        self.folder_mode_changed(&folder, before, after, stopped)
            .await;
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

    /// A [`Command::ProjectFolderModeChanged`]: `project`'s `folder` went
    /// from `before` to `after`, or was detached with no `after`. For a Task
    /// in it that doesn't keep the Folder read only itself, a mode change
    /// narrows or widens what it can do.
    pub(super) async fn project_mode(&mut self, command: Command) {
        let (project, folder, before, after) = match command {
            Command::ProjectFolderModeChanged {
                project,
                folder,
                before,
                after,
            } => (project, folder, before, after),
            other => {
                tracing::error!(task = %self.task.id(), command = ?other, "not a change of a Project Folder's mode; ignored");
                return;
            }
        };
        let folder = &folder;
        if self.task.project() != Some(project) {
            return;
        }
        let Some(after) = after else {
            self.project_folder_detached(folder, before).await;
            return;
        };
        // A Folder the Task keeps read only itself stays read only.
        if self.task.own_folder_mode(folder).is_read_only() {
            return;
        }
        let stopped = after > before && self.stop_for_narrowing().await;
        self.folder_mode_changed(folder, before, after, stopped)
            .await;
    }

    /// The Task's Project detached `folder`, which it had as `shared`: Claude
    /// stops at once if that takes anything from the Task. A Project that
    /// can't be read holds nothing for it here.
    async fn project_folder_detached(&mut self, folder: &Folder, shared: FolderMode) {
        let project = self.project().await.ok().flatten();
        let before = shared.stricter(self.task.own_folder_mode(folder));
        if takes_away(folder, before, &self.task, project.as_ref()) {
            let stopped = self.stop_for_narrowing().await;
            self.narrowed(stopped, &detached_reason(folder)).await;
        }
    }

    /// Another Machine made a Folder read only or detached it, lowered the
    /// Access level, switched a Grant off, moved the Task out of its Project,
    /// changed its Connectors or removed an Ensemblr link in `recorded` (or a
    /// rebuild).
    /// That narrows what Claude can do, so it can't wait for the turn: Claude stops at once and the Task is
    /// read again now, as for a change made here (ADR 0083, 0093). Returns
    /// whether it was. One that widens waits for the turn like any other
    /// change from elsewhere.
    pub(super) async fn narrowed_elsewhere(
        &mut self,
        recorded: &[Recorded],
        rebuilt: bool,
    ) -> bool {
        let folders: Vec<&Folder> = recorded
            .iter()
            .filter_map(|recorded| match &recorded.event {
                Event::Task(
                    TaskEvent::FolderModeChanged { folder, .. }
                    | TaskEvent::FolderAttached { folder, .. }
                    | TaskEvent::FolderDetached { folder, .. },
                ) => Some(folder),
                _ => None,
            })
            .collect();
        let links = rebuilt
            || recorded.iter().any(|recorded| {
                matches!(
                    recorded.event,
                    Event::Task(TaskEvent::EnsemblrProjectsSet { .. })
                )
            });
        let recorded_any = |wanted: fn(&TaskEvent) -> bool| {
            recorded
                .iter()
                .any(|recorded| matches!(&recorded.event, Event::Task(event) if wanted(event)))
        };
        let access = recorded_any(|event| matches!(event, TaskEvent::AccessChanged { .. }));
        let moved = recorded_any(|event| matches!(event, TaskEvent::Moved { .. }));
        // `claude` takes its Connectors only when it starts, and an idle one
        // isn't read again for them, so they count even while nothing works.
        let connectors = match self.connectors_narrowed(recorded).await {
            Some(true) => true,
            Some(false) => {
                self.widened(WaitingChange::Connectors).await;
                false
            }
            None => false,
        };
        if !links
            && !connectors
            && ((folders.is_empty() && !access && !moved) || !self.is_working())
        {
            return false;
        }
        let Some(fresh) = read_task(&self.shared, self.task.id()).await else {
            return false;
        };
        // A Project that can't be read keeps nothing read only here; the
        // Task's own marks still count.
        let project = self.project().await.ok().flatten();
        let shared = project.as_ref().map_or(&[][..], Project::ensemblr_projects);
        let links_narrowed = links
            && self.task.own_ensemblr_projects().iter().any(|old| {
                !fresh
                    .task
                    .own_ensemblr_projects()
                    .iter()
                    .chain(shared)
                    .any(|now| now.id() == old.id())
            });
        let reason = if links_narrowed {
            Some("the Task's linked Ensemblr Projects changed".to_owned())
        } else if connectors {
            Some("the Task's Connectors changed".to_owned())
        } else {
            narrowing(&self.task, &fresh.task, &folders, project.as_ref())
        };
        let Some(reason) = reason else {
            // A widening one waits for the turn, and the messages written
            // meanwhile wait for the `claude` that has it, as for a change
            // made here (ADR 0083).
            let widened = widenings(&self.task, &fresh.task, project.as_ref());
            if !widened.is_empty() {
                let reload = self.reload_due.take().unwrap_or_default();
                self.take_fresh(fresh, reload).await;
                for change in widened {
                    self.widened(change).await;
                }
            }
            return false;
        };
        let stopped = self.stop_for_narrowing().await;
        let reload = self.reload_due.take().unwrap_or_default();
        self.take_fresh(fresh, reload).await;
        self.narrowed(stopped, &reason).await;
        true
    }

    /// Whether another Machine's Connector change in `recorded` narrows
    /// what the Task can do, as [`Actor::set_connectors`] decides for one
    /// made here, from what the Task said before the first of them; `None`
    /// when `recorded` changes none. A store that can't be read counts as
    /// narrowing.
    async fn connectors_narrowed(&mut self, recorded: &[Recorded]) -> Option<bool> {
        let first = recorded.iter().find(|recorded| {
            matches!(
                recorded.event,
                Event::Task(TaskEvent::ConnectorsChanged { .. })
            )
        })?;
        let cursor = Cursor {
            at: first.at,
            id: first.id,
        };
        let task = self.task.clone();
        let read = self
            .shared
            .store
            .read(move |reader| {
                let before = reader.connectors_before(task.id(), cursor)?;
                Ok((before, connectors::task_layers(reader, &task)?))
            })
            .await;
        let (before, layers) = match read {
            Ok(read) => read,
            Err(error) => {
                tracing::warn!(task = %self.task.id(), %error, "couldn't read the Task's Connectors before another Machine changed them");
                return Some(true);
            }
        };
        let mut layers = layers.into_iter();
        let after = layers.next().unwrap_or_default();
        let below: Vec<ConnectorChoices> = layers.collect();
        let below: Vec<&ConnectorChoices> = below.iter().collect();
        Some(!ConnectorChoices::widens(
            &before.unwrap_or_default(),
            &after,
            &below,
        ))
    }

    /// The Task's Project as the store has it now.
    // `&mut`: the actor isn't `Sync`, so a shared borrow can't cross the await.
    pub(super) async fn project(&mut self) -> Result<Option<Project>, Failure> {
        let Some(project) = self.task.project() else {
            return Ok(None);
        };
        Arc::clone(&self.shared)
            .store
            .read(move |reader| reader.project(project))
            .await
            .map_err(|error| internal(&error))
    }

    /// The Folder attached to this Task itself under one of `candidates`.
    ///
    /// # Errors
    ///
    /// An invalid request that names the first candidate when the Task has
    /// none of them itself. `change` says what happens on the Project to a
    /// Folder that comes from it, as in "detached from".
    fn own_folder(&self, candidates: &[PathBuf], change: &str) -> Result<Folder, Failure> {
        folder::find(self.task.own_folders(), candidates)
            .cloned()
            .ok_or_else(|| {
                let path = candidates
                    .first()
                    .map_or_else(String::new, |path| path.display().to_string());
                Failure::new(
                    FailureKind::InvalidRequest,
                    format!(
                        "{path} isn't attached to this Task itself. A Folder that comes from its \
                         Project is {change} the Project."
                    ),
                )
            })
    }

    /// Detaches the Task's own Folder attached under one of `candidates`,
    /// which only its owner may do, and tells the Task's clients. Claude
    /// stops at once if the Task has the Folder no other way.
    ///
    /// # Errors
    ///
    /// Fails for someone else's Task, a Folder the Task doesn't have itself,
    /// or an event that can't be saved.
    pub(super) async fn detach_folder(&mut self, candidates: &[PathBuf]) -> Result<(), Failure> {
        self.refuse_not_owner(CHANGE_FOLDERS)?;
        let folder = self.own_folder(candidates, "detached from")?;
        let project = self.project().await?;
        let task = self.task.id();
        let event = TaskEvent::FolderDetached {
            task,
            folder: folder.clone(),
        };
        let detached = self.task.clone().without_folder(&folder);
        let before = self.task.folder_mode(&folder, project.as_ref());
        let lost = takes_away(&folder, before, &detached, project.as_ref());
        // Claude stops first, as for a Folder made read only.
        let stopped = lost && self.stop_for_narrowing().await;
        self.record(vec![event.into()]).await?;
        self.task = detached;
        self.folders_changed();
        if lost {
            self.narrowed(stopped, &detached_reason(&folder)).await;
        }
        Ok(())
    }

    /// Records where this Machine has the Task's own Folder attached under
    /// one of `candidates`, `path`, or with `None` that it has it nowhere,
    /// and tells the Task's clients (ADR 0076). A Folder of its Project is
    /// mapped through the Project.
    ///
    /// # Errors
    ///
    /// Fails for a Folder the Task doesn't have itself, or an event that
    /// can't be saved.
    pub(super) async fn map_folder(
        &mut self,
        candidates: &[PathBuf],
        path: Option<Folder>,
    ) -> Result<(), Failure> {
        let folder = self.own_folder(candidates, "mapped on")?;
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

/// Why the history says Claude stopped once `folder` is detached.
fn detached_reason(folder: &Folder) -> String {
    format!("{} was detached", folder.path().display())
}

/// Whether detaching `folder`, which the Task reached as `before`, takes
/// anything from it as it is `now`: its level reaches Folders, and no Folder
/// it still has, its own or `project`'s, holds `folder` with as much. The
/// deepest of those that hold it decides, as in the sandbox.
fn takes_away(folder: &Folder, before: FolderMode, now: &Task, project: Option<&Project>) -> bool {
    now.access().level().reaches_folders()
        && now
            .own_folders()
            .iter()
            .chain(project.map_or(&[][..], Project::folders))
            .filter(|held| folder.path().starts_with(held.path()))
            .max_by_key(|held| held.path().components().count())
            .is_none_or(|held| now.folder_mode(held, project) > before)
}

/// What narrowed from `was`, the Task the actor holds, to `now`, the Task
/// the store holds now. Every change since `was` counts, the batch's own
/// and any still queued behind it, so a widening taken early can't hide a
/// later narrowing (ADR 0083). `folders` are the batch's Folders; the
/// read-only marks of `now` are checked too, and the Folders `was` had that
/// `now` doesn't.
fn narrowing(
    was: &Task,
    now: &Task,
    folders: &[&Folder],
    project: Option<&Project>,
) -> Option<String> {
    let (before, after) = (was.access(), now.access());
    if after.level() < before.level()
        || before
            .grants()
            .iter()
            .any(|grant| !after.grants().contains(grant))
    {
        return Some("the Task's Access level or Grants went down".to_owned());
    }
    if was.project().is_some() && now.project() != was.project() {
        return Some("the Task moved out of its Project".to_owned());
    }
    folders
        .iter()
        .copied()
        .chain(now.read_only_marks())
        .find(|folder| now.folder_mode(folder, project) > was.folder_mode(folder, project))
        .map(|folder| format!("{} became read only", folder.path().display()))
        .or_else(|| {
            was.own_folders()
                .iter()
                .filter(|folder| !now.own_folders().contains(folder))
                .find(|folder| takes_away(folder, was.folder_mode(folder, project), now, project))
                .map(detached_reason)
        })
}

/// What another Machine's change from `was` to `now` widened, given that it
/// narrowed nothing: a higher Access level, Grants switched on, a Folder
/// made read and write, a move into a Project from none, and a linked
/// Ensemblr Project the Task didn't reach before, which a Harness started
/// earlier can't steer (ADR 0083).
fn widenings(was: &Task, now: &Task, project: Option<&Project>) -> Vec<WaitingChange> {
    let mut widened = Vec::new();
    let (before, after) = (was.access(), now.access());
    if after.level() > before.level() {
        widened.push(WaitingChange::AccessLevel {
            level: after.level(),
        });
    }
    widened.extend(
        after
            .grants()
            .iter()
            .filter(|grant| !before.grants().contains(*grant))
            .map(|grant| WaitingChange::Grant { grant }),
    );
    // Only a read-only mark `was` had can go.
    if was
        .read_only_marks()
        .iter()
        .any(|folder| now.folder_mode(folder, project) < was.folder_mode(folder, project))
    {
        widened.push(WaitingChange::Writable);
    }
    if was.project().is_none()
        && let Some(project) = now.project()
    {
        widened.push(WaitingChange::Project { project });
    }
    let shared = project.map_or(&[][..], Project::ensemblr_projects);
    if now.own_ensemblr_projects().iter().any(|added| {
        !was.own_ensemblr_projects()
            .iter()
            .chain(shared)
            .any(|reached| reached.id() == added.id())
    }) {
        widened.push(WaitingChange::Connectors);
    }
    widened
}

/// Refuses to make `folder`, written `path`, read and write for a Task when
/// its `project` keeps it read only: the stricter setting wins (ADR 0093).
fn refuse_writing(
    project: Option<&Project>,
    folder: &Folder,
    mode: FolderMode,
    path: &str,
) -> Result<(), Failure> {
    match project {
        Some(project) if !mode.is_read_only() && project.folder_mode(folder).is_read_only() => {
            Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "{path} is read only in the Project {}, so a Task in it can't write to it. \
                     Change it in the Project's settings.",
                    project.name()
                ),
            ))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{
        Access, AccessLevel, AccessLevelChange, ApprovalMode, EnsemblrProject, Folder, FolderMode,
        Grant, Name, Project, ProjectId, SessionId, Task, TaskId,
    };
    use concierge_protocol::WaitingChange;
    use uuid::Uuid;

    use super::{narrowing, takes_away, widenings};

    fn task(level: AccessLevel) -> Task {
        Task::new(
            TaskId::from_uuid(Uuid::now_v7()),
            SessionId::from_uuid(Uuid::new_v4()),
            Access::new(level),
            ApprovalMode::Auto,
        )
    }

    /// An Ensemblr Project link whose id and name are both `id`.
    fn linked(id: &str) -> EnsemblrProject {
        EnsemblrProject::new(id, id).unwrap()
    }

    #[test]
    fn a_link_added_elsewhere_waits_for_the_turn_like_one_added_here() {
        let was = task(AccessLevel::HomeAccess).with_ensemblr_projects(vec![linked("web")]);
        let now = was
            .clone()
            .with_ensemblr_projects(vec![linked("web"), linked("api")]);

        assert_eq!(widenings(&was, &now, None), vec![WaitingChange::Connectors]);
    }

    #[test]
    fn a_link_the_task_already_reached_widens_nothing() {
        let was = task(AccessLevel::HomeAccess).with_ensemblr_projects(vec![linked("web")]);
        let reordered = was.clone().with_ensemblr_projects(vec![linked("web")]);
        let narrower = was.clone().with_ensemblr_projects(Vec::new());

        assert_eq!(widenings(&was, &reordered, None), Vec::new());
        assert_eq!(widenings(&was, &narrower, None), Vec::new());
    }

    #[test]
    fn a_remote_raise_a_grant_and_a_move_into_a_project_each_wait_for_the_turn() {
        let was = task(AccessLevel::HomeAccess);
        let project = ProjectId::from_uuid(Uuid::now_v7());
        let AccessLevelChange::Restart(raised) = was.change_access_level(AccessLevel::FullAccess)
        else {
            panic!("raising the level restarts claude");
        };
        let now = raised
            .into_task()
            .with_grant(Grant::BrowserControl)
            .unwrap()
            .in_project(project);

        assert_eq!(
            widenings(&was, &now, None),
            vec![
                WaitingChange::AccessLevel {
                    level: AccessLevel::FullAccess
                },
                WaitingChange::Grant {
                    grant: Grant::BrowserControl
                },
                WaitingChange::Project { project },
            ]
        );
        assert_eq!(narrowing(&was, &now, &[], None), None);
        assert_eq!(widenings(&was, &was, None), Vec::new());
    }

    #[test]
    fn a_detach_takes_away_what_no_folder_left_holds_with_as_much() {
        let folder = |path| Folder::new(path).unwrap();
        let (shop, stock) = (folder("/home/ada/shop"), folder("/home/ada/shop/stock"));
        let rw = FolderMode::ReadAndWrite;
        let project = Project::new(
            ProjectId::from_uuid(Uuid::now_v7()),
            Name::new("Shop").unwrap(),
        )
        .with_folder(shop.clone());
        let was = task(AccessLevel::HomeAccess);

        assert!(takes_away(&stock, rw, &was, None));
        assert!(!takes_away(
            &shop,
            rw,
            &was.clone().with_folder(shop.clone()),
            None
        ));
        assert!(!takes_away(&shop, rw, &was, Some(&project)));
        assert!(!takes_away(&stock, rw, &was, Some(&project)));
        // The one left is read only, so writing goes.
        let marked = was
            .clone()
            .with_folder_mode(shop.clone(), FolderMode::ReadOnly);
        assert!(takes_away(&stock, rw, &marked, Some(&project)));
        assert!(!takes_away(
            &stock,
            FolderMode::ReadOnly,
            &marked,
            Some(&project)
        ));
        assert!(!takes_away(&stock, rw, &task(AccessLevel::Sandboxed), None));
    }

    #[test]
    fn a_folder_detached_elsewhere_stops_the_turn() {
        let shop = Folder::new("/home/ada/shop").unwrap();
        let was = task(AccessLevel::HomeAccess).with_folder(shop.clone());
        let now = was.clone().without_folder(&shop);

        assert_eq!(
            narrowing(&was, &now, &[&shop], None).as_deref(),
            Some("/home/ada/shop was detached")
        );
    }

    #[test]
    fn a_remote_folder_made_read_and_write_waits_for_the_turn() {
        let shop = Folder::new("/home/ada/shop").unwrap();
        let was = task(AccessLevel::HomeAccess)
            .with_folder(shop.clone())
            .with_folder_mode(shop.clone(), FolderMode::ReadOnly);
        let now = was
            .clone()
            .with_folder_mode(shop.clone(), FolderMode::ReadAndWrite);

        assert_eq!(widenings(&was, &now, None), vec![WaitingChange::Writable]);
        assert_eq!(narrowing(&was, &now, &[&shop], None), None);
    }

    #[test]
    fn a_narrowing_queued_behind_a_widening_still_stops_the_turn() {
        let project = ProjectId::from_uuid(Uuid::now_v7());
        let was = task(AccessLevel::HomeAccess).in_project(project);
        let AccessLevelChange::Restart(raised) = was.change_access_level(AccessLevel::FullAccess)
        else {
            panic!("raising the level restarts claude");
        };
        // One batch raised the level, a later one moved the Task out; the
        // store holds both when the first is handled.
        let now = raised.into_task().moved_to(None);
        assert_eq!(
            narrowing(&was, &now, &[], None).as_deref(),
            Some("the Task moved out of its Project")
        );

        // A Folder made read only in a later batch counts though this one
        // named no Folder.
        let shop = Folder::new("/home/ada/shop").unwrap();
        let was = task(AccessLevel::HomeAccess).with_folder(shop.clone());
        let now = was.clone().with_folder_mode(shop, FolderMode::ReadOnly);
        assert_eq!(
            narrowing(&was, &now, &[], None).as_deref(),
            Some("/home/ada/shop became read only")
        );
    }
}
