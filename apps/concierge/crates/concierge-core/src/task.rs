//! Tasks: what they reach, where they run, and how their Access level
//! changes (ADR 0004, ADR 0006).

use std::error::Error;
use std::fmt;

use crate::Harness;
use crate::Model;
use crate::ThinkingLevel;
use crate::approval::ApprovalMode;
use crate::ensemblr::{self, EnsemblrProject};
use crate::folder::{self, Folder, FolderMode};
use crate::project::Project;
use crate::{Access, AccessLevel, Grant, GrantNeedsHigherAccess, Grants};
use crate::{ProjectId, SessionId, TaskId};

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
    /// The Ensemblr Projects it linked itself, each once, without its
    /// Project's.
    ensemblr_projects: Vec<EnsemblrProject>,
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
            ensemblr_projects: Vec::new(),
        }
    }

    /// This Task as a Collaborator's Machines start it, in a Task another
    /// Account invited theirs into (ADR 0066): Sandboxed with no Grants, in
    /// Ask, outside every Project, on its Harness's default model and
    /// thinking level. It keeps its id, its Harness and session and its
    /// Folders, which a Collaborator's turn reaches only where their own
    /// Machine maps them. What the inviter chose never applies here, its
    /// linked Ensemblr Projects included.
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
            ensemblr_projects: Vec::new(),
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
        self.check_project(project)?;
        let shared = project.map_or(&[][..], Project::folders);
        let own = self
            .folders
            .iter()
            .filter(|folder| !shared.contains(folder));
        Ok(shared.iter().chain(own).collect())
    }

    /// This Task linked itself to `projects` instead of what it linked
    /// before, each id once, where it first appears. Its Project's links
    /// stay whatever this says.
    #[must_use]
    pub fn with_ensemblr_projects(self, projects: Vec<EnsemblrProject>) -> Self {
        Self {
            ensemblr_projects: ensemblr::each_once(projects),
            ..self
        }
    }

    /// The Ensemblr Projects the Task linked itself, without its Project's.
    #[must_use]
    pub fn own_ensemblr_projects(&self) -> &[EnsemblrProject] {
        &self.ensemblr_projects
    }

    /// Every Ensemblr Project the Task reaches: its Project's first, then
    /// its own, each id once.
    ///
    /// # Errors
    ///
    /// [`WrongProject`] when `project` isn't the Task's Project.
    pub fn ensemblr_projects<'a>(
        &'a self,
        project: Option<&'a Project>,
    ) -> Result<Vec<&'a EnsemblrProject>, WrongProject> {
        self.check_project(project)?;
        let shared = project.map_or(&[][..], Project::ensemblr_projects);
        Ok(ensemblr::union(shared, &self.ensemblr_projects))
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

    fn check_project(&self, project: Option<&Project>) -> Result<(), WrongProject> {
        let given = project.map(Project::id);
        if given == self.project {
            return Ok(());
        }
        Err(WrongProject {
            task: self.id,
            expected: self.project,
            given,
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
mod tests;
