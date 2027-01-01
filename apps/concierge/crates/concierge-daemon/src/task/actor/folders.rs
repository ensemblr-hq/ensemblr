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
//! the Task's own or its Project's, stops Claude at once too when the running
//! one was given a place that a start now wouldn't give (ADR 0297).

use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::Arc;

use concierge_core::{
    AccessLevel, ConnectorChoices, Folder, FolderMode, Project, ProjectId, Task, detach_takes_away,
};
use concierge_event::{Event, Recorded, TaskEvent};
use concierge_protocol::{Failure, FailureKind, WaitingChange};
use concierge_store::Cursor;

use super::remote::read_task;
use super::{Actor, Command, Slot};
use crate::registry::internal;
use crate::task::launch::{Given, given_now};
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
    ///
    /// A Folder the Task keeps read only itself stays read only.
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
            self.project_folder_detached(folder).await;
            return;
        };
        if self.task.own_folder_mode(folder).is_read_only() {
            return;
        }
        let stopped = after > before && self.stop_for_narrowing().await;
        self.folder_mode_changed(folder, before, after, stopped)
            .await;
    }

    /// The Task's Project detached `folder`: Claude stops at once if a start
    /// now wouldn't give it all of what it was started with.
    async fn project_folder_detached(&mut self, folder: &Folder) {
        let task = self.task.clone();
        if let Some(lost) = self.lost(&task, folder).await {
            let stopped = self.stop_for_narrowing().await;
            self.narrowed(stopped, &detached_reason(&lost)).await;
        }
    }

    /// What [`lost`] finds of the Folders the running `claude` and its agents
    /// have in `now`, the Task as it is after the detach of `detached`. Places
    /// that can't be read count as gone, and `detached` is then the one to
    /// name. So it is while an agent starts, since what that one gets isn't
    /// known yet.
    async fn lost(&mut self, now: &Task, detached: &Folder) -> Option<Folder> {
        let (attached, left) = given_now(&self.shared, now)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(task = %now.id(), %error, "couldn't read the Task's Folders; counting them as detached");
                let held = self.folders.iter().map(|given| given.folder.clone()).collect();
                (held, Vec::new())
            });
        if self.agents.is_starting() {
            return Some(detached.clone());
        }
        let level = now.access().level();
        let held: Vec<Given> = self
            .folders
            .iter()
            .chain(self.agents.folders())
            .cloned()
            .collect();
        lost(&held, level, &left, &attached, detached).cloned()
    }
}

/// What another Machine, or the Task's Project, changes about the Folders.
impl Actor {
    /// Another Machine made a Folder read only or detached it, lowered the
    /// Access level, switched a Grant off, moved the Task out of its Project,
    /// changed its Connectors or removed an Ensemblr link in `recorded` (or a
    /// rebuild). That narrows what Claude can do, so it can't wait for the
    /// turn: Claude stops at once and the Task is read again now, as for a
    /// change made here (ADR 0083, 0093). Returns whether it was. One that
    /// doesn't narrow is taken now, so a later one is judged against it, and
    /// what it widens waits for the turn, with the messages written meanwhile,
    /// as for a change made here (ADR 0083).
    ///
    /// `claude` takes its Connectors only when it starts, and an idle one isn't
    /// read again for them, so they count even while nothing works. So does a
    /// move: it takes the Project's linked Ensemblr Projects with it, which the
    /// token of an idle `claude` still reaches. A Task out of a Project whose
    /// reread fails stops its Harness and leaves the Project at once. A Project
    /// that can't be read keeps nothing read only here; the Task's own marks
    /// still count.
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
            && !moved
            && ((folders.is_empty() && !access) || !self.is_working())
        {
            return false;
        }
        let Some(fresh) = read_task(&self.shared, self.task.id()).await else {
            self.moved_unread(recorded).await;
            return false;
        };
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
        } else if let Some(reason) = narrowing(&self.task, &fresh.task, &folders, project.as_ref())
        {
            Some(reason)
        } else if let Some(detached) = first_detached(recorded) {
            self.lost(&fresh.task, detached)
                .await
                .map(|folder| detached_reason(&folder))
        } else {
            None
        };
        let Some(reason) = reason else {
            let widened = widenings(&self.task, &fresh.task, project.as_ref());
            let reload = self.reload_due.take().unwrap_or_default();
            self.take_fresh(fresh, reload).await;
            for change in widened {
                self.widened(change).await;
            }
            return false;
        };
        let stopped = self.stop_for_narrowing().await;
        let reload = self.reload_due.take().unwrap_or_default();
        self.take_fresh(fresh, reload).await;
        self.narrowed(stopped, &reason).await;
        true
    }

    /// Takes a move out of a Project in `recorded` when the Task can't be
    /// read: its Harness stops and the Task in memory leaves the Project, so
    /// none starts with that Project's links before the Task is read again.
    async fn moved_unread(&mut self, recorded: &[Recorded]) {
        let to = recorded
            .iter()
            .rev()
            .find_map(|recorded| match &recorded.event {
                Event::Task(TaskEvent::Moved { project, .. }) => Some(*project),
                _ => None,
            });
        let Some(to) = to.filter(|to| self.task.project().is_some_and(|was| Some(was) != *to))
        else {
            return;
        };
        self.stop_for_narrowing().await;
        self.task = self.task.clone().moved_to(to);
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
    /// stops at once if the detach leaves it with something [`lost`], before
    /// the detach is recorded, as for a Folder made read only.
    ///
    /// # Errors
    ///
    /// Fails for someone else's Task, a Folder the Task doesn't have itself,
    /// or an event that can't be saved.
    pub(super) async fn detach_folder(&mut self, candidates: &[PathBuf]) -> Result<(), Failure> {
        self.refuse_not_owner(CHANGE_FOLDERS)?;
        let folder = self.own_folder(candidates, "detached from")?;
        let task = self.task.id();
        let event = TaskEvent::FolderDetached {
            task,
            folder: folder.clone(),
        };
        let detached = self.task.clone().without_folder(&folder);
        let lost = self.lost(&detached, &folder).await;
        let stopped = lost.is_some() && self.stop_for_narrowing().await;
        self.record(vec![event.into()]).await?;
        self.task = detached;
        self.folders_changed();
        if let Some(lost) = lost {
            self.narrowed(stopped, &detached_reason(&lost)).await;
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

/// The first Folder of the Task that `recorded` detaches. Only a batch with a
/// detach is judged by what `claude` was given, so that a mapping change
/// alone still waits for the next message (ADR 0297).
fn first_detached(recorded: &[Recorded]) -> Option<&Folder> {
    recorded.iter().find_map(|recorded| match &recorded.event {
        Event::Task(TaskEvent::FolderDetached { folder, .. }) => Some(folder),
        _ => None,
    })
}

/// The Folder the Notice names when the detach of `detached` stops Claude,
/// or `None` when it doesn't stop.
///
/// Claude stops when a start now, which gives `left`, holds some place of
/// `given`, what a `claude` at `level` was started with, with less than it
/// had ([`detach_takes_away`]). The places alone decide, whichever Folder
/// they came from (ADR 0297).
///
/// The Notice names the Folder of such a place that isn't `attached` any
/// more, since an earlier detach can be what is felt now. Otherwise it names
/// `detached`: a Folder the Task still has wasn't detached, though this
/// Machine may have moved it.
fn lost<'a>(
    given: &'a [Given],
    level: AccessLevel,
    left: &[Given],
    attached: &[Folder],
    detached: &'a Folder,
) -> Option<&'a Folder> {
    let mut taken = given
        .iter()
        .filter(|held| {
            let left = left.iter().map(|kept| (kept.here.as_path(), kept.mode));
            detach_takes_away(&held.here, held.mode, level, left)
        })
        .peekable();
    taken.peek()?;
    let gone = taken.find(|held| !attached.contains(&held.folder));
    Some(gone.map_or(detached, |held| &held.folder))
}

/// What narrowed from `was`, the Task the actor holds, to `now`, the Task
/// the store holds now. Every change since `was` counts, the batch's own
/// and any still queued behind it, so a widening taken early can't hide a
/// later narrowing (ADR 0083). `folders` are the batch's Folders; the
/// read-only marks of `now` are checked too. A detach is judged by what
/// `claude` was given instead ([`Actor::lost`]).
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
        Grant, ProjectId, SessionId, Task, TaskId,
    };
    use concierge_protocol::WaitingChange;
    use uuid::Uuid;

    use super::{Given, lost, narrowing, widenings};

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

    /// The Folder attached as `attached`, which this Machine has at `here`.
    fn given(attached: &str, here: &str, mode: FolderMode) -> Given {
        Given {
            folder: Folder::new(attached).unwrap(),
            here: here.into(),
            mode,
        }
    }

    /// What `claude` was started with, the Folders still attached, what a
    /// start would give now, and the Folder the Notice names, if Claude
    /// stops.
    type Case<'a> = (&'a [Given], &'a [&'a str], &'a [Given], Option<&'a str>);

    /// Each case is a [`Case`], judged as `/gone` is detached. The attached
    /// paths nest where the places here don't, and the other way round.
    #[test]
    fn a_detach_is_judged_by_the_places_claude_was_given() {
        use FolderMode::{ReadAndWrite as Rw, ReadOnly as Ro};
        let outer = || given("/a/shop", "/here/one", Rw);
        let inner = || given("/a/shop/stock", "/here/two", Rw);
        let cases: [Case<'_>; 9] = [
            (
                &[outer(), inner()],
                &["/a/shop"],
                &[outer()],
                Some("/a/shop/stock"),
            ),
            (
                &[outer(), given("/b", "/here/one/b", Rw)],
                &["/a/shop"],
                &[outer()],
                None,
            ),
            (&[inner()], &["/a/shop/stock"], &[inner()], None),
            (
                &[inner()],
                &["/c"],
                &[given("/c", "/here", Ro)],
                Some("/a/shop/stock"),
            ),
            (
                &[given("/a", "/here/two", Ro)],
                &["/c"],
                &[given("/c", "/here", Ro)],
                None,
            ),
            (&[inner()], &[], &[], Some("/a/shop/stock")),
            (&[inner()], &["/a/shop/stock"], &[], Some("/gone")),
            (
                &[inner(), outer()],
                &["/a/shop/stock"],
                &[],
                Some("/a/shop"),
            ),
            (&[], &[], &[], None),
        ];
        let gone = Folder::new("/gone").unwrap();
        for (running, attached, left, named) in cases {
            let attached: Vec<Folder> = attached
                .iter()
                .map(|path| Folder::new(path).unwrap())
                .collect();
            let level = AccessLevel::HomeAccess;
            assert_eq!(
                lost(running, level, left, &attached, &gone),
                named.map(|path| Folder::new(path).unwrap()).as_ref(),
                "{running:?} with {attached:?} attached leaves {left:?}"
            );
        }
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
