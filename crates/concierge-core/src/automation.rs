//! Automations, their Triggers and the Runs they start.

use std::error::Error;
use std::fmt;

use crate::access::Access;
use crate::approval::ApprovalMode;
use crate::folder::Folder;
use crate::id::{AutomationId, ClaudeSessionId, MachineId, ProjectId, RunId, TaskId};
use crate::name::Name;
use crate::task::Task;

/// What an Automation starts each Run from: the prompt, and everything the
/// Run's Task is set up with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDefinition {
    prompt: String,
    project: Option<ProjectId>,
    folders: Vec<Folder>,
    access: Access,
    approval_mode: ApprovalMode,
}

impl TaskDefinition {
    /// A definition in no Project, with no Folders.
    ///
    /// # Errors
    ///
    /// [`BlankPrompt`] when `prompt` is empty or only whitespace.
    pub fn new(
        prompt: impl Into<String>,
        access: Access,
        approval_mode: ApprovalMode,
    ) -> Result<Self, BlankPrompt> {
        let prompt = prompt.into();
        if prompt.trim().is_empty() {
            return Err(BlankPrompt);
        }
        Ok(Self {
            prompt,
            project: None,
            folders: Vec::new(),
            access,
            approval_mode,
        })
    }

    /// This definition in `project`.
    #[must_use]
    pub fn in_project(self, project: ProjectId) -> Self {
        Self {
            project: Some(project),
            ..self
        }
    }

    /// This definition with `folder` attached. Attaching a Folder twice
    /// changes nothing.
    #[must_use]
    pub fn with_folder(mut self, folder: Folder) -> Self {
        if !self.folders.contains(&folder) {
            self.folders.push(folder);
        }
        self
    }

    /// The prompt each Run starts with.
    #[must_use]
    pub fn prompt(&self) -> &str {
        &self.prompt
    }

    /// The Project each Run's Task belongs to, if any.
    #[must_use]
    pub const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    /// The Folders each Run's Task gets on top of its Project's.
    #[must_use]
    pub fn folders(&self) -> &[Folder] {
        &self.folders
    }

    /// The Access level and Grants each Run's Task gets.
    #[must_use]
    pub const fn access(&self) -> Access {
        self.access
    }

    /// The Approval mode each Run's Task gets.
    #[must_use]
    pub const fn approval_mode(&self) -> ApprovalMode {
        self.approval_mode
    }

    /// A Task set up from this definition.
    #[must_use]
    pub fn to_task(&self, id: TaskId, claude_session: ClaudeSessionId) -> Task {
        let task = Task::new(id, claude_session, self.access, self.approval_mode);
        let task = match self.project {
            Some(project) => task.in_project(project),
            None => task,
        };
        self.folders.iter().cloned().fold(task, Task::with_folder)
    }
}

/// A saved Task definition. Each time its Trigger fires, it starts a Run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Automation {
    id: AutomationId,
    name: Name,
    definition: TaskDefinition,
    trigger: Trigger,
    home_machine: MachineId,
}

/// What starts a Run of an Automation.
///
/// Starting a Run by hand with "Run now" isn't a Trigger; see
/// [`Automation::run_now`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Trigger {
    /// A schedule.
    Schedule(Schedule),
    /// A change in a watched Folder.
    WatchedFolder(Folder),
    /// A call to the Automation's webhook on localhost.
    LocalWebhook,
    /// The user logging in or the machine waking.
    LoginOrWake,
    /// A command from the terminal.
    TerminalCommand,
}

/// The kind of a [`Trigger`], without its settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TriggerKind {
    /// [`Trigger::Schedule`].
    Schedule,
    /// [`Trigger::WatchedFolder`].
    WatchedFolder,
    /// [`Trigger::LocalWebhook`].
    LocalWebhook,
    /// [`Trigger::LoginOrWake`].
    LoginOrWake,
    /// [`Trigger::TerminalCommand`].
    TerminalCommand,
}

impl Trigger {
    /// What kind of Trigger this is.
    #[must_use]
    pub const fn kind(&self) -> TriggerKind {
        match self {
            Self::Schedule(_) => TriggerKind::Schedule,
            Self::WatchedFolder(_) => TriggerKind::WatchedFolder,
            Self::LocalWebhook => TriggerKind::LocalWebhook,
            Self::LoginOrWake => TriggerKind::LoginOrWake,
            Self::TerminalCommand => TriggerKind::TerminalCommand,
        }
    }
}

/// When a [`Trigger::Schedule`] fires: a cron expression, kept as the user
/// wrote it. The daemon's scheduler parses it and refuses one it can't read.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Schedule(String);

impl Schedule {
    /// The schedule written as `cron`.
    #[must_use]
    pub fn new(cron: impl Into<String>) -> Self {
        Self(cron.into())
    }

    /// The cron expression.
    #[must_use]
    pub fn cron(&self) -> &str {
        &self.0
    }
}

/// A Task that an Automation started: its Trigger fired, or someone chose
/// "Run now".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Run {
    id: RunId,
    automation: AutomationId,
    task: TaskId,
    cause: RunCause,
}

/// Why a Run started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RunCause {
    /// The Automation's Trigger fired.
    Trigger(TriggerKind),
    /// Someone started it by hand. This isn't a Trigger.
    RunNow,
}

impl Run {
    /// The Run's id.
    #[must_use]
    pub const fn id(self) -> RunId {
        self.id
    }

    /// The Automation that started it.
    #[must_use]
    pub const fn automation(self) -> AutomationId {
        self.automation
    }

    /// The Task the Run is.
    #[must_use]
    pub const fn task(self) -> TaskId {
        self.task
    }

    /// Why it started.
    #[must_use]
    pub const fn cause(self) -> RunCause {
        self.cause
    }
}

/// The ids a new Run needs. The daemon generates all three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunIds {
    /// The Run's id.
    pub run: RunId,
    /// The id of the Task the Run is.
    pub task: TaskId,
    /// The Claude Code session the Task starts.
    pub claude_session: ClaudeSessionId,
}

impl Automation {
    /// An Automation whose Runs happen on `home_machine`.
    #[must_use]
    pub const fn new(
        id: AutomationId,
        name: Name,
        definition: TaskDefinition,
        trigger: Trigger,
        home_machine: MachineId,
    ) -> Self {
        Self {
            id,
            name,
            definition,
            trigger,
            home_machine,
        }
    }

    /// The Automation's id.
    #[must_use]
    pub const fn id(&self) -> AutomationId {
        self.id
    }

    /// The Automation's name.
    #[must_use]
    pub const fn name(&self) -> &Name {
        &self.name
    }

    /// What each Run starts from.
    #[must_use]
    pub const fn definition(&self) -> &TaskDefinition {
        &self.definition
    }

    /// What starts a Run.
    #[must_use]
    pub const fn trigger(&self) -> &Trigger {
        &self.trigger
    }

    /// The one Machine where this Automation's Runs happen.
    #[must_use]
    pub const fn home_machine(&self) -> MachineId {
        self.home_machine
    }

    /// Whether Runs of this Automation happen on `machine`. Only the Home
    /// machine watches for the Trigger, so a schedule never fires twice.
    #[must_use]
    pub fn runs_on(&self, machine: MachineId) -> bool {
        machine == self.home_machine
    }

    /// Starts the Run that the Trigger firing on `machine` asks for.
    ///
    /// # Errors
    ///
    /// [`NotHomeMachine`] when `machine` isn't the Home machine.
    pub fn fire(&self, machine: MachineId, ids: RunIds) -> Result<(Run, Task), NotHomeMachine> {
        self.start(machine, RunCause::Trigger(self.trigger.kind()), ids)
    }

    /// Starts a Run by hand on `machine` with "Run now".
    ///
    /// # Errors
    ///
    /// [`NotHomeMachine`] when `machine` isn't the Home machine. Another
    /// Machine asks the Home machine to run it now instead.
    pub fn run_now(&self, machine: MachineId, ids: RunIds) -> Result<(Run, Task), NotHomeMachine> {
        self.start(machine, RunCause::RunNow, ids)
    }

    fn start(
        &self,
        machine: MachineId,
        cause: RunCause,
        ids: RunIds,
    ) -> Result<(Run, Task), NotHomeMachine> {
        if !self.runs_on(machine) {
            return Err(NotHomeMachine {
                home_machine: self.home_machine,
            });
        }
        let run = Run {
            id: ids.run,
            automation: self.id,
            task: ids.task,
            cause,
        };
        Ok((run, self.definition.to_task(ids.task, ids.claude_session)))
    }
}

/// A prompt that was empty or only whitespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlankPrompt;

impl fmt::Display for BlankPrompt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a prompt can't be blank")
    }
}

impl Error for BlankPrompt {}

/// A Run that was refused because it would have started away from the
/// Automation's Home machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotHomeMachine {
    /// The Machine where the Run has to happen.
    pub home_machine: MachineId,
}

impl fmt::Display for NotHomeMachine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "this Automation runs only on its Home machine, {}",
            self.home_machine
        )
    }
}

impl Error for NotHomeMachine {}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{
        Automation, BlankPrompt, NotHomeMachine, RunCause, RunIds, Schedule, TaskDefinition,
        Trigger, TriggerKind,
    };
    use crate::access::{Access, AccessLevel, Grant};
    use crate::approval::ApprovalMode;
    use crate::folder::Folder;
    use crate::id::{AutomationId, ClaudeSessionId, MachineId, ProjectId, RunId, TaskId};
    use crate::name::Name;

    const HOME: MachineId = MachineId::from_uuid(Uuid::from_u128(100));
    const LAPTOP: MachineId = MachineId::from_uuid(Uuid::from_u128(101));

    fn ids() -> RunIds {
        RunIds {
            run: RunId::from_uuid(Uuid::from_u128(1)),
            task: TaskId::from_uuid(Uuid::from_u128(2)),
            claude_session: ClaudeSessionId::from_uuid(Uuid::from_u128(3)),
        }
    }

    fn definition() -> TaskDefinition {
        let access = Access::new(AccessLevel::FolderAccess)
            .with_grant(Grant::BrowserControl)
            .unwrap();
        TaskDefinition::new("Sort the new receipts", access, ApprovalMode::Auto)
            .unwrap()
            .in_project(ProjectId::from_uuid(Uuid::from_u128(9)))
            .with_folder(Folder::new("/home/ada/Receipts").unwrap())
    }

    fn automation(trigger: Trigger) -> Automation {
        Automation::new(
            AutomationId::from_uuid(Uuid::from_u128(50)),
            Name::new("Receipts").unwrap(),
            definition(),
            trigger,
            HOME,
        )
    }

    #[test]
    fn a_definition_needs_a_prompt() {
        let access = Access::new(AccessLevel::Sandboxed);

        assert_eq!(
            TaskDefinition::new("  ", access, ApprovalMode::Ask),
            Err(BlankPrompt)
        );
    }

    #[test]
    fn a_trigger_firing_starts_a_run_that_records_its_trigger() {
        let automation = automation(Trigger::Schedule(Schedule::new("0 9 * * MON")));

        let (run, _) = automation.fire(HOME, ids()).unwrap();

        assert_eq!(run.id(), ids().run);
        assert_eq!(run.automation(), automation.id());
        assert_eq!(run.cause(), RunCause::Trigger(TriggerKind::Schedule));
    }

    #[test]
    fn run_now_starts_a_run_without_a_trigger() {
        let automation = automation(Trigger::LocalWebhook);

        let (run, _) = automation.run_now(HOME, ids()).unwrap();

        assert_eq!(run.cause(), RunCause::RunNow);
    }

    #[test]
    fn a_run_is_a_task_set_up_from_the_automations_definition() {
        let automation = automation(Trigger::LoginOrWake);

        let (run, task) = automation.fire(HOME, ids()).unwrap();

        assert_eq!(run.task(), task.id());
        assert_eq!(task.claude_session(), ids().claude_session);
        assert_eq!(task.project(), automation.definition().project());
        assert_eq!(task.own_folders(), automation.definition().folders());
        assert_eq!(task.access(), automation.definition().access());
        assert_eq!(task.approval_mode(), ApprovalMode::Auto);
    }

    #[test]
    fn runs_happen_only_on_the_home_machine() {
        let automation = automation(Trigger::TerminalCommand);

        assert!(automation.runs_on(HOME));
        assert!(!automation.runs_on(LAPTOP));
        assert_eq!(
            automation.fire(LAPTOP, ids()),
            Err(NotHomeMachine { home_machine: HOME })
        );
    }

    #[test]
    fn run_now_on_another_machine_points_at_the_home_machine() {
        let automation = automation(Trigger::TerminalCommand);

        let refused = automation.run_now(LAPTOP, ids()).unwrap_err();

        assert_eq!(refused.home_machine, HOME);
    }

    #[test]
    fn a_trigger_knows_its_kind() {
        let watched = Trigger::WatchedFolder(Folder::new("/home/ada/Inbox").unwrap());

        assert_eq!(watched.kind(), TriggerKind::WatchedFolder);
        assert_eq!(Trigger::LoginOrWake.kind(), TriggerKind::LoginOrWake);
    }

    #[test]
    fn the_trigger_kinds_are_the_five_in_the_glossary() {
        // Adding a kind breaks this match on purpose: "Run now" is a
        // RunCause, never a Trigger.
        let name = |kind: TriggerKind| match kind {
            TriggerKind::Schedule => "schedule",
            TriggerKind::WatchedFolder => "watched Folder",
            TriggerKind::LocalWebhook => "local webhook",
            TriggerKind::LoginOrWake => "login or wake",
            TriggerKind::TerminalCommand => "terminal command",
        };

        assert_eq!(name(TriggerKind::LocalWebhook), "local webhook");
    }
}
