//! Tasks: what they reach, where they run, and how their Access level
//! changes (ADR 0004, ADR 0006).

use std::error::Error;
use std::fmt;

use crate::access::{Access, AccessLevel, Grant, GrantNeedsHigherAccess, Grants};
use crate::approval::ApprovalMode;
use crate::folder::{self, Folder, FolderMode};
use crate::harness::Harness;
use crate::id::{ProjectId, SessionId, TaskId};
use crate::model::Model;
use crate::project::Project;
use crate::thinking::ThinkingLevel;

/// One piece of work given to Claude: a conversation and whatever it
/// produces.
///
/// Whether it's a Chat or a Cowork task isn't stored. It follows from the
/// Folders the Task reaches; see [`Task::kind`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    id: TaskId,
    session: SessionId,
    project: Option<ProjectId>,
    folders: Vec<Folder>,
    /// The Folders it made read only for itself, its own and its
    /// Project's, each once (ADR 0093). A mark outlives detaching, so
    /// taking a Folder away never makes one its Project shares writable.
    read_only: Vec<Folder>,
    access: Access,
    approval_mode: ApprovalMode,
    model: Option<Model>,
    thinking_level: Option<ThinkingLevel>,
    harness: Harness,
}

/// Whether a Task works with Folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskKind {
    /// A Task with no Folder attached.
    Chat,
    /// A Task with a Folder attached, so Claude can read and write the files
    /// in it.
    Cowork,
}

/// Where a Task's `claude` process runs. The daemon turns each of these into
/// a real path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkingDirectory {
    /// The Task's own Scratch.
    Scratch,
    /// The user's home directory.
    Home,
    /// The directory the daemon keeps for the Task's Project.
    Project(ProjectId),
}

impl WorkingDirectory {
    /// Where a Task outside any Project runs at `level`: the Chat rule from
    /// ADR 0004.
    ///
    /// Sandboxed and Folder access run in the Scratch. Home and Full access
    /// run in the home directory. A Cowork task follows the same rule,
    /// because its Folders are attached with `--add-dir` and are never the
    /// working directory, so attaching or detaching a Folder never moves a
    /// Task.
    #[must_use]
    pub const fn outside_project(level: AccessLevel) -> Self {
        match level {
            AccessLevel::Sandboxed | AccessLevel::FolderAccess => Self::Scratch,
            AccessLevel::HomeAccess | AccessLevel::FullAccess => Self::Home,
        }
    }
}

impl Task {
    /// A Task in no Project, with no Folders.
    #[must_use]
    pub const fn new(
        id: TaskId,
        session: SessionId,
        access: Access,
        approval_mode: ApprovalMode,
    ) -> Self {
        Self {
            id,
            session,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access,
            approval_mode,
            model: None,
            thinking_level: None,
            harness: Harness::ClaudeCode,
        }
    }

    /// This Task as a Collaborator's Machines start it, in a Task another
    /// Account invited theirs into (ADR 0066): Sandboxed with no Grants, in
    /// Ask, outside every Project, on its Harness's default model and
    /// thinking level. It keeps its id, its Harness and session and its
    /// Folders, which a Collaborator's turn reaches only where their own
    /// Machine maps them. What the inviter chose never applies here.
    #[must_use]
    pub fn for_collaborator(&self) -> Self {
        Self {
            id: self.id,
            session: self.session,
            project: None,
            folders: self.folders.clone(),
            read_only: self.read_only.clone(),
            access: Access::new(AccessLevel::Sandboxed),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            harness: self.harness,
        }
    }

    /// This Task in `project`. It now runs in the Project's directory.
    #[must_use]
    pub fn in_project(self, project: ProjectId) -> Self {
        self.moved_to(Some(project))
    }

    /// This Task moved into `project`, or out of every Project with `None`.
    /// Its own Folders stay attached. Like an Access level change, a move
    /// takes a restart, which the caller owns: the working directory is
    /// fixed when `claude` starts.
    #[must_use]
    pub fn moved_to(self, project: Option<ProjectId>) -> Self {
        Self { project, ..self }
    }

    /// This Task with `folder` attached. Attaching a Folder twice changes
    /// nothing.
    #[must_use]
    pub fn with_folder(mut self, folder: Folder) -> Self {
        if !self.folders.contains(&folder) {
            self.folders.push(folder);
        }
        self
    }

    /// This Task with `folder` detached. A Folder that comes from the
    /// Project stays, and so does the Task's mark on it.
    #[must_use]
    pub fn without_folder(mut self, folder: &Folder) -> Self {
        self.folders.retain(|attached| attached != folder);
        self
    }

    /// This Task with `folder`, one of its own or of its Project's, set to
    /// `mode` for itself. A Project's read-only Folder stays read only
    /// whatever the Task says: see [`Task::folder_mode`].
    #[must_use]
    pub fn with_folder_mode(self, folder: Folder, mode: FolderMode) -> Self {
        Self {
            read_only: folder::marked(self.read_only, folder, mode),
            ..self
        }
    }

    /// The Folders the Task made read only for itself, its own and its
    /// Project's, in the order they became so. A Folder may be marked
    /// that the Task no longer has.
    #[must_use]
    pub fn read_only_marks(&self) -> &[Folder] {
        &self.read_only
    }

    /// What the Task says about `folder` itself, without its Project.
    #[must_use]
    pub fn own_folder_mode(&self, folder: &Folder) -> FolderMode {
        folder::mode_in(&self.read_only, folder)
    }

    /// How the Task reaches `folder`: the stricter of what `project`, its
    /// Project, says about it and what the Task says itself.
    #[must_use]
    pub fn folder_mode(&self, folder: &Folder, project: Option<&Project>) -> FolderMode {
        let shared = project.map_or(FolderMode::ReadAndWrite, |project| {
            project.folder_mode(folder)
        });
        shared.stricter(self.own_folder_mode(folder))
    }

    /// This Task in another Approval mode. Unlike the Access level, the mode
    /// changes without a restart.
    #[must_use]
    pub fn with_approval_mode(self, approval_mode: ApprovalMode) -> Self {
        Self {
            approval_mode,
            ..self
        }
    }

    /// This Task on `model`, or on Claude Code's default with `None`. Like
    /// the Approval mode, the model changes without a restart: it applies
    /// from the next turn.
    #[must_use]
    pub fn with_model(self, model: Option<Model>) -> Self {
        Self { model, ..self }
    }

    /// This Task at `thinking_level`, or at Claude Code's default with
    /// `None`. It reaches `claude` as `--effort` when `claude` starts.
    #[must_use]
    pub fn with_thinking_level(self, thinking_level: Option<ThinkingLevel>) -> Self {
        Self {
            thinking_level,
            ..self
        }
    }

    /// This Task on `harness`. A Task's Harness can change until its first
    /// message and never after: one harness can't resume another's session
    /// (ADR 0088).
    #[must_use]
    pub fn with_harness(self, harness: Harness) -> Self {
        Self { harness, ..self }
    }

    /// This Task with its harness session now `session`: the one Codex
    /// picked when it started the Task's thread. Claude Code takes the id
    /// the daemon chose, so its Tasks keep theirs.
    #[must_use]
    pub fn with_session(self, session: SessionId) -> Self {
        Self { session, ..self }
    }

    /// This Task with `grant` switched on. Like an Access level change, a
    /// Grant takes a restart, which the caller owns: it is fixed when
    /// `claude` starts.
    ///
    /// # Errors
    ///
    /// [`GrantNeedsHigherAccess`] when the Task's Access level doesn't permit
    /// `grant`.
    pub fn with_grant(&self, grant: Grant) -> Result<Self, GrantNeedsHigherAccess> {
        Ok(Self {
            access: self.access.with_grant(grant)?,
            ..self.clone()
        })
    }

    /// This Task with `grant` switched off.
    #[must_use]
    pub fn without_grant(&self, grant: Grant) -> Self {
        Self {
            access: self.access.without_grant(grant),
            ..self.clone()
        }
    }

    /// The Task's id.
    #[must_use]
    pub const fn id(&self) -> TaskId {
        self.id
    }

    /// The harness session behind the Task: Claude Code's session id, or
    /// Codex's thread id. A Claude Code Task's stays the same for its whole
    /// life, through every restart; a Codex Task's is replaced once, when
    /// Codex starts its thread.
    #[must_use]
    pub const fn session(&self) -> SessionId {
        self.session
    }

    /// The agent program the Task's turns run on.
    #[must_use]
    pub const fn harness(&self) -> Harness {
        self.harness
    }

    /// The Project the Task belongs to, if any.
    #[must_use]
    pub const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    /// The Folders attached to this Task itself, without its Project's.
    #[must_use]
    pub fn own_folders(&self) -> &[Folder] {
        &self.folders
    }

    /// The Task's Access level and Grants.
    #[must_use]
    pub const fn access(&self) -> Access {
        self.access
    }

    /// The Task's Approval mode.
    #[must_use]
    pub const fn approval_mode(&self) -> ApprovalMode {
        self.approval_mode
    }

    /// The model the user picked for the Task, or `None` for Claude Code's
    /// default.
    #[must_use]
    pub const fn model(&self) -> Option<&Model> {
        self.model.as_ref()
    }

    /// How long Claude thinks in the Task, or `None` for Claude Code's
    /// default.
    #[must_use]
    pub const fn thinking_level(&self) -> Option<ThinkingLevel> {
        self.thinking_level
    }

    /// Every Folder the Task reaches: its Project's first, then its own, each
    /// once.
    ///
    /// `project` must be the Task's Project, or `None` for a Task in no
    /// Project.
    ///
    /// # Errors
    ///
    /// [`WrongProject`] when `project` isn't the Task's Project.
    pub fn folders<'a>(
        &'a self,
        project: Option<&'a Project>,
    ) -> Result<Vec<&'a Folder>, WrongProject> {
        let given = project.map(Project::id);
        if given != self.project {
            return Err(WrongProject {
                task: self.id,
                expected: self.project,
                given,
            });
        }
        let shared = project.map_or(&[][..], Project::folders);
        let own = self
            .folders
            .iter()
            .filter(|folder| !shared.contains(folder));
        Ok(shared.iter().chain(own).collect())
    }

    /// Whether the Task is a Chat or a Cowork task.
    ///
    /// A Task in a Project gets the Project's Folders, so it's a Cowork task
    /// when either the Project or the Task has a Folder. The answer depends
    /// on what's attached, not on the Access level: a Cowork task at
    /// Sandboxed keeps its Folders but can't reach them until its level goes
    /// up again (see [`AccessLevel::reaches_folders`]).
    ///
    /// # Errors
    ///
    /// [`WrongProject`] when `project` isn't the Task's Project.
    pub fn kind(&self, project: Option<&Project>) -> Result<TaskKind, WrongProject> {
        Ok(if self.folders(project)?.is_empty() {
            TaskKind::Chat
        } else {
            TaskKind::Cowork
        })
    }

    /// Where the Task's `claude` process runs.
    ///
    /// - A Task in a Project runs in the Project's directory, whatever its
    ///   Access level (ADR 0006). That's how it gets the Instructions and
    ///   Memory.
    /// - Any other Task follows [`WorkingDirectory::outside_project`]
    ///   (ADR 0004).
    #[must_use]
    pub fn working_directory(&self) -> WorkingDirectory {
        match self.project {
            Some(project) => WorkingDirectory::Project(project),
            None => WorkingDirectory::outside_project(self.access.level()),
        }
    }

    /// What changing the Task's Access level to `level` takes.
    ///
    /// Any change restarts `claude` and resumes the same Claude Code session
    /// (ADR 0004). The OS sandbox and Claude Code's settings are both fixed
    /// when `claude` starts, so a running sandbox can't be widened or
    /// narrowed in place. Lowering the level switches off the Grants it no
    /// longer permits.
    #[must_use]
    pub fn change_access_level(&self, level: AccessLevel) -> AccessLevelChange {
        if level == self.access.level() {
            return AccessLevelChange::Unchanged;
        }
        let task = Self {
            access: self.access.at_level(level),
            ..self.clone()
        };
        let working_directory = self.working_directory();
        AccessLevelChange::Restart(Restart {
            switched_off: self.access.grants_lost_at(level),
            moved_from: (task.working_directory() != working_directory)
                .then_some(working_directory),
            task,
        })
    }
}

/// What changing a Task's Access level takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessLevelChange {
    /// The Task already has that Access level. Nothing restarts.
    Unchanged,
    /// Stop the Task's `claude` and start it again at the new level,
    /// resuming the same Claude Code session.
    Restart(Restart),
}

/// A restart of a Task's `claude` at a new Access level.
///
/// When the Task isn't running, the daemon only keeps the new Task, and it
/// starts at the new level the next time it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restart {
    task: Task,
    switched_off: Grants,
    moved_from: Option<WorkingDirectory>,
}

impl Restart {
    /// The Task at its new Access level.
    #[must_use]
    pub const fn task(&self) -> &Task {
        &self.task
    }

    /// The Task at its new Access level, taken out of the restart.
    #[must_use]
    pub fn into_task(self) -> Task {
        self.task
    }

    /// The Claude Code session to resume. It's the one the Task already had.
    #[must_use]
    pub const fn resume(&self) -> SessionId {
        self.task.session
    }

    /// The Grants the new level switched off, so the UI can say so.
    #[must_use]
    pub const fn switched_off(&self) -> Grants {
        self.switched_off
    }

    /// Where the Task ran before, when the new level runs it somewhere else.
    ///
    /// This happens to a Task outside any Project that crosses between
    /// Folder access and Home access, which moves it between its Scratch and
    /// the home directory. Claude Code files a session under its working
    /// directory, so resuming it from the new one needs care.
    #[must_use]
    pub const fn moved_from(&self) -> Option<WorkingDirectory> {
        self.moved_from
    }
}

/// A Project passed in for a Task that belongs to a different one, or to
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrongProject {
    /// The Task.
    pub task: TaskId,
    /// The Project the Task belongs to.
    pub expected: Option<ProjectId>,
    /// The Project that was passed in.
    pub given: Option<ProjectId>,
}

impl fmt::Display for WrongProject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "task {} belongs to ", self.task)?;
        match self.expected {
            Some(project) => write!(f, "project {project}")?,
            None => f.write_str("no project")?,
        }
        match self.given {
            Some(project) => write!(f, ", not project {project}"),
            None => f.write_str(", but no project was given"),
        }
    }
}

impl Error for WrongProject {}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{AccessLevelChange, Task, TaskKind, WorkingDirectory, WrongProject};
    use crate::access::{Access, AccessLevel, Grant};
    use crate::approval::ApprovalMode;
    use crate::folder::{Folder, FolderMode};
    use crate::harness::Harness;
    use crate::id::{ProjectId, SessionId, TaskId};
    use crate::name::Name;
    use crate::project::Project;

    const ALL_LEVELS: [AccessLevel; 4] = [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ];

    fn task_at(level: AccessLevel) -> Task {
        Task::new(
            TaskId::from_uuid(Uuid::from_u128(1)),
            SessionId::from_uuid(Uuid::from_u128(2)),
            Access::new(level),
            ApprovalMode::Ask,
        )
    }

    fn project(n: u128) -> Project {
        Project::new(
            ProjectId::from_uuid(Uuid::from_u128(n)),
            Name::new("Taxes").unwrap(),
        )
    }

    fn folder(path: &str) -> Folder {
        Folder::new(path).unwrap()
    }

    fn restart(change: AccessLevelChange) -> super::Restart {
        match change {
            AccessLevelChange::Restart(restart) => restart,
            AccessLevelChange::Unchanged => panic!("expected a restart"),
        }
    }

    #[test]
    fn a_task_with_no_folder_is_a_chat() {
        assert_eq!(
            task_at(AccessLevel::Sandboxed).kind(None),
            Ok(TaskKind::Chat)
        );
    }

    #[test]
    fn a_task_with_a_folder_is_a_cowork_task() {
        let task = task_at(AccessLevel::FolderAccess).with_folder(folder("/home/ada/Taxes"));

        assert_eq!(task.kind(None), Ok(TaskKind::Cowork));
    }

    #[test]
    fn a_task_gets_the_folders_of_its_project_and_becomes_a_cowork_task() {
        let project = project(9).with_folder(folder("/home/ada/Taxes"));
        let task = task_at(AccessLevel::FolderAccess).in_project(project.id());

        assert_eq!(task.kind(Some(&project)), Ok(TaskKind::Cowork));
    }

    #[test]
    fn a_task_in_a_project_without_folders_is_still_a_chat() {
        let project = project(9);
        let task = task_at(AccessLevel::FolderAccess).in_project(project.id());

        assert_eq!(task.kind(Some(&project)), Ok(TaskKind::Chat));
    }

    #[test]
    fn a_task_that_moves_runs_in_its_new_place_and_keeps_its_own_folders() {
        let task = task_at(AccessLevel::FolderAccess)
            .with_folder(folder("/home/ada/Taxes"))
            .moved_to(Some(project(9).id()));

        assert_eq!(
            task.working_directory(),
            WorkingDirectory::Project(project(9).id())
        );
        assert_eq!(task.own_folders(), [folder("/home/ada/Taxes")]);

        let left = task.moved_to(None);
        assert_eq!(left.project(), None);
        assert_eq!(left.working_directory(), WorkingDirectory::Scratch);
    }

    #[test]
    fn detaching_the_last_folder_turns_a_cowork_task_back_into_a_chat() {
        let task = task_at(AccessLevel::FolderAccess)
            .with_folder(folder("/home/ada/Taxes"))
            .without_folder(&folder("/home/ada/Taxes"));

        assert_eq!(task.kind(None), Ok(TaskKind::Chat));
    }

    #[test]
    fn a_task_reaches_its_projects_folders_then_its_own_each_once() {
        let project = project(9)
            .with_folder(folder("/home/ada/Taxes"))
            .with_folder(folder("/home/ada/Receipts"));
        let task = task_at(AccessLevel::FolderAccess)
            .in_project(project.id())
            .with_folder(folder("/home/ada/Bank"))
            .with_folder(folder("/home/ada/Taxes"));

        let folders = task.folders(Some(&project)).unwrap();

        assert_eq!(
            folders,
            [
                &folder("/home/ada/Taxes"),
                &folder("/home/ada/Receipts"),
                &folder("/home/ada/Bank"),
            ]
        );
    }

    #[test]
    fn asking_about_a_task_with_someone_elses_project_is_refused() {
        let task = task_at(AccessLevel::FolderAccess).in_project(project(9).id());

        assert_eq!(
            task.kind(Some(&project(8))),
            Err(WrongProject {
                task: task.id(),
                expected: Some(project(9).id()),
                given: Some(project(8).id()),
            })
        );
        assert!(task.kind(None).is_err());
        assert!(
            task_at(AccessLevel::Sandboxed)
                .kind(Some(&project(9)))
                .is_err()
        );
    }

    #[test]
    fn a_chat_at_sandboxed_or_folder_access_runs_in_its_scratch() {
        for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
            assert_eq!(
                task_at(level).working_directory(),
                WorkingDirectory::Scratch
            );
        }
    }

    #[test]
    fn a_chat_at_home_or_full_access_runs_in_the_home_directory() {
        for level in [AccessLevel::HomeAccess, AccessLevel::FullAccess] {
            assert_eq!(task_at(level).working_directory(), WorkingDirectory::Home);
        }
    }

    #[test]
    fn a_task_in_a_project_runs_in_the_project_directory_at_every_level() {
        let project = project(9).id();
        for level in ALL_LEVELS {
            assert_eq!(
                task_at(level).in_project(project).working_directory(),
                WorkingDirectory::Project(project),
            );
        }
    }

    #[test]
    fn attaching_a_folder_never_moves_a_task() {
        for level in ALL_LEVELS {
            let chat = task_at(level);
            let cowork = chat.clone().with_folder(folder("/home/ada/Taxes"));

            assert_eq!(
                cowork.working_directory(),
                chat.working_directory(),
                "{level}"
            );
        }
    }

    #[test]
    fn a_task_can_make_a_project_folder_read_only_for_itself() {
        let project = project(9).with_folder(folder("/home/ada/Taxes"));
        let task = task_at(AccessLevel::FolderAccess)
            .in_project(project.id())
            .with_folder_mode(folder("/home/ada/Taxes"), FolderMode::ReadOnly);

        assert_eq!(
            task.folder_mode(&folder("/home/ada/Taxes"), Some(&project)),
            FolderMode::ReadOnly
        );
        assert_eq!(
            project.folder_mode(&folder("/home/ada/Taxes")),
            FolderMode::ReadAndWrite
        );
    }

    #[test]
    fn a_task_cant_make_a_read_only_project_folder_writable() {
        let project = project(9)
            .with_folder(folder("/home/ada/Taxes"))
            .with_folder_mode(folder("/home/ada/Taxes"), FolderMode::ReadOnly);
        let task = task_at(AccessLevel::FolderAccess)
            .in_project(project.id())
            .with_folder_mode(folder("/home/ada/Taxes"), FolderMode::ReadAndWrite);

        assert_eq!(
            task.folder_mode(&folder("/home/ada/Taxes"), Some(&project)),
            FolderMode::ReadOnly
        );
    }

    #[test]
    fn detaching_a_folder_keeps_the_tasks_mark_on_it() {
        let project = project(9).with_folder(folder("/home/ada/Taxes"));
        let task = task_at(AccessLevel::FolderAccess)
            .in_project(project.id())
            .with_folder(folder("/home/ada/Taxes"))
            .with_folder_mode(folder("/home/ada/Taxes"), FolderMode::ReadOnly)
            .without_folder(&folder("/home/ada/Taxes"));

        assert_eq!(
            task.folder_mode(&folder("/home/ada/Taxes"), Some(&project)),
            FolderMode::ReadOnly
        );
    }

    #[test]
    fn detaching_a_folder_the_project_shares_leaves_it_in_reach() {
        let project = project(9).with_folder(folder("/home/ada/Taxes"));
        let task = task_at(AccessLevel::FolderAccess)
            .in_project(project.id())
            .with_folder(folder("/home/ada/Bank"))
            .without_folder(&folder("/home/ada/Taxes"));

        assert_eq!(
            task.folders(Some(&project)).unwrap(),
            [&folder("/home/ada/Taxes"), &folder("/home/ada/Bank")]
        );
    }

    #[test]
    fn keeping_the_same_access_level_restarts_nothing() {
        let task = task_at(AccessLevel::FolderAccess);

        assert_eq!(
            task.change_access_level(AccessLevel::FolderAccess),
            AccessLevelChange::Unchanged
        );
    }

    #[test]
    fn every_access_level_change_is_a_restart_that_resumes_the_same_session() {
        for from in ALL_LEVELS {
            for to in ALL_LEVELS.into_iter().filter(|to| *to != from) {
                let task = task_at(from);
                let restart = restart(task.change_access_level(to));

                assert_eq!(restart.resume(), task.session(), "{from} to {to}");
                assert_eq!(restart.task().access().level(), to);
                assert_eq!(restart.task().id(), task.id());
            }
        }
    }

    #[test]
    fn lowering_the_access_level_reports_the_grants_it_switched_off() {
        let access = Access::new(AccessLevel::FullAccess)
            .with_grant(Grant::ComputerUse)
            .unwrap();
        let task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(1)),
            SessionId::from_uuid(Uuid::from_u128(2)),
            access,
            ApprovalMode::Auto,
        );

        let restart = restart(task.change_access_level(AccessLevel::HomeAccess));

        assert!(restart.switched_off().contains(Grant::ComputerUse));
        assert!(restart.task().access().grants().is_empty());
    }

    #[test]
    fn raising_a_chat_from_folder_to_home_access_moves_it_out_of_its_scratch() {
        let task = task_at(AccessLevel::FolderAccess);

        let restart = restart(task.change_access_level(AccessLevel::HomeAccess));

        assert_eq!(restart.moved_from(), Some(WorkingDirectory::Scratch));
        assert_eq!(restart.task().working_directory(), WorkingDirectory::Home);
    }

    #[test]
    fn raising_a_task_in_a_project_keeps_its_working_directory() {
        let task = task_at(AccessLevel::FolderAccess).in_project(project(9).id());

        let restart = restart(task.change_access_level(AccessLevel::FullAccess));

        assert_eq!(restart.moved_from(), None);
    }

    #[test]
    fn a_grant_switches_on_and_off_on_a_task_that_permits_it() {
        let task = task_at(AccessLevel::FolderAccess);

        let with = task.with_grant(Grant::BrowserControl).unwrap();
        assert!(with.access().grants().contains(Grant::BrowserControl));
        assert_eq!(with.id(), task.id());
        assert_eq!(with.access().level(), AccessLevel::FolderAccess);

        let without = with.without_grant(Grant::BrowserControl);
        assert!(without.access().grants().is_empty());
        assert!(
            task.access().grants().is_empty(),
            "the original is untouched"
        );
    }

    #[test]
    fn a_grant_below_its_floor_is_refused_and_names_the_floor() {
        let task = task_at(AccessLevel::HomeAccess);

        let refused = task.with_grant(Grant::ComputerUse).unwrap_err();

        assert_eq!(refused.grant, Grant::ComputerUse);
        assert_eq!(refused.level, AccessLevel::HomeAccess);
        assert!(refused.to_string().contains("Full access"));
    }

    #[test]
    fn the_approval_mode_changes_without_touching_the_access_level() {
        let task = task_at(AccessLevel::HomeAccess).with_approval_mode(ApprovalMode::Auto);

        assert_eq!(task.approval_mode(), ApprovalMode::Auto);
        assert_eq!(task.access().level(), AccessLevel::HomeAccess);
    }

    #[test]
    fn a_new_task_runs_on_the_default_model_until_one_is_picked() {
        let task = task_at(AccessLevel::FolderAccess);
        let opus = crate::Model::new("opus").unwrap();

        let picked = task.clone().with_model(Some(opus.clone()));

        assert_eq!(task.model(), None);
        assert_eq!(picked.model(), Some(&opus));
        assert_eq!(picked.clone().with_model(None).model(), None);
        assert_eq!(picked.access(), task.access());
    }

    #[test]
    fn a_new_task_thinks_at_claude_codes_default_until_it_has_a_level() {
        let task = task_at(AccessLevel::FullAccess);
        let thorough = task
            .clone()
            .with_thinking_level(Some(crate::ThinkingLevel::Max));

        assert_eq!(task.thinking_level(), None);
        assert_eq!(thorough.thinking_level(), Some(crate::ThinkingLevel::Max));
        assert_eq!(thorough.with_thinking_level(None).thinking_level(), None);
    }

    #[test]
    fn a_collaborator_starts_sandboxed_in_ask_outside_every_project_with_the_same_session() {
        let full = Access::new(AccessLevel::FullAccess)
            .with_grant(Grant::ComputerUse)
            .unwrap();
        let task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(1)),
            SessionId::from_uuid(Uuid::from_u128(2)),
            full,
            ApprovalMode::Auto,
        )
        .in_project(ProjectId::from_uuid(Uuid::from_u128(3)))
        .with_folder(Folder::new("/home/ada/notes").unwrap())
        .with_model(Some(crate::Model::new("opus").unwrap()))
        .with_thinking_level(Some(crate::ThinkingLevel::High))
        .with_harness(Harness::Codex);

        let theirs = task.for_collaborator();

        assert_eq!(theirs.id(), task.id());
        assert_eq!(theirs.session(), task.session());
        assert_eq!(theirs.harness(), Harness::Codex);
        assert_eq!(theirs.own_folders(), task.own_folders());
        assert_eq!(theirs.access(), Access::new(AccessLevel::Sandboxed));
        assert_eq!(theirs.approval_mode(), ApprovalMode::Ask);
        assert_eq!(theirs.project(), None);
        assert_eq!(theirs.model(), None);
        assert_eq!(theirs.thinking_level(), None);
    }

    #[test]
    fn a_task_runs_on_claude_code_until_it_is_given_a_harness() {
        let task = task_at(AccessLevel::Sandboxed);
        let codex = task.clone().with_harness(Harness::Codex);

        assert_eq!(task.harness(), Harness::ClaudeCode);
        assert_eq!(codex.harness(), Harness::Codex);
        assert_eq!(codex.session(), task.session());
    }

    #[test]
    fn a_codex_task_takes_the_thread_codex_started() {
        let task = task_at(AccessLevel::Sandboxed).with_harness(Harness::Codex);
        let thread = SessionId::from_uuid(Uuid::from_u128(77));

        let started = task.clone().with_session(thread);

        assert_eq!(started.session(), thread);
        assert_eq!(started.id(), task.id());
        assert_eq!(started.harness(), Harness::Codex);
    }
}
