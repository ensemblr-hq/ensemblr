//! Automations, their Triggers and the Runs they start.

use std::error::Error;
use std::fmt;

use crate::approval::ApprovalMode;
use crate::folder::{self, Folder, FolderMode};
use crate::name::Name;
use crate::slug::Slug;
use crate::task::Task;
use crate::{Access, AccessLevel, Harness};
use crate::{AutomationId, MachineId, ProjectId, RunId, SessionId, TaskId};

/// The Access level a new Automation starts with, in every front end. Runs
/// happen with nobody watching, so it reaches the Automation's Folders and no
/// further.
pub const NEW_AUTOMATION_ACCESS_LEVEL: AccessLevel = AccessLevel::FolderAccess;

/// What an Automation starts each Run from: the prompt, and everything the
/// Run's Task is set up with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDefinition {
    prompt: String,
    project: Option<ProjectId>,
    folders: Vec<Folder>,
    /// The Folders each Run's Task gets read only, its own and its
    /// Project's, each once (ADR 0093).
    read_only: Vec<Folder>,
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
            read_only: Vec::new(),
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

    /// This definition with `folder`, one of its own or of its Project's,
    /// set to `mode` for each Run. As for a Task, a Project's read-only
    /// Folder stays read only whatever the definition says.
    #[must_use]
    pub fn with_folder_mode(self, folder: Folder, mode: FolderMode) -> Self {
        Self {
            read_only: folder::marked(self.read_only, folder, mode),
            ..self
        }
    }

    /// The Folders each Run's Task gets read only, in the order they became
    /// so.
    #[must_use]
    pub fn read_only_marks(&self) -> &[Folder] {
        &self.read_only
    }

    /// A Task on `harness` set up from this definition, its Folders' modes
    /// included.
    #[must_use]
    pub fn to_task(&self, id: TaskId, session: SessionId, harness: Harness) -> Task {
        let task = Task::new(id, session, self.access, self.approval_mode).with_harness(harness);
        let task = match self.project {
            Some(project) => task.in_project(project),
            None => task,
        };
        let task = self.folders.iter().cloned().fold(task, Task::with_folder);
        self.read_only.iter().cloned().fold(task, |task, folder| {
            task.with_folder_mode(folder, FolderMode::ReadOnly)
        })
    }
}

/// A saved Task definition. Each time its Trigger fires, it starts a Run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Automation {
    id: AutomationId,
    name: Name,
    slug: Slug,
    definition: TaskDefinition,
    trigger: Trigger,
    machines: RunMachines,
    enabled: bool,
}

/// An Automation's Run machines: the Machines where its Runs happen. Each
/// one fires the Trigger on its own, so a schedule on two Machines starts
/// two Runs (ADR 0092).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RunMachines {
    /// The Machines picked, in the order they were picked, never empty; or
    /// `None` for every Machine of the Account.
    only: Option<Vec<MachineId>>,
}

impl RunMachines {
    /// Every Machine of the Account, those that sign in later too.
    pub const EVERY: Self = Self { only: None };

    /// Just `machine`.
    #[must_use]
    pub fn one(machine: MachineId) -> Self {
        Self {
            only: Some(vec![machine]),
        }
    }

    /// Only `machines`, each once, in the order given.
    ///
    /// # Errors
    ///
    /// [`NoRunMachines`] when there are none.
    pub fn only(machines: impl IntoIterator<Item = MachineId>) -> Result<Self, NoRunMachines> {
        let picked = machines
            .into_iter()
            .fold(Vec::new(), |mut picked, machine| {
                if !picked.contains(&machine) {
                    picked.push(machine);
                }
                picked
            });
        if picked.is_empty() {
            return Err(NoRunMachines);
        }
        Ok(Self { only: Some(picked) })
    }

    /// The Machines picked, or `None` for every Machine.
    #[must_use]
    pub fn chosen(&self) -> Option<&[MachineId]> {
        self.only.as_deref()
    }

    /// Whether `machine` is one of them.
    #[must_use]
    pub fn includes(&self, machine: MachineId) -> bool {
        self.only
            .as_ref()
            .is_none_or(|picked| picked.contains(&machine))
    }
}

/// A pick of Run machines with no Machine in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoRunMachines;

impl fmt::Display for NoRunMachines {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an Automation runs on at least one Machine")
    }
}

impl Error for NoRunMachines {}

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
    /// A call to the Automation's webhook on localhost, made with the
    /// secret that only this Automation's callers know.
    LocalWebhook(WebhookSecret),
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
            Self::LocalWebhook(_) => TriggerKind::LocalWebhook,
            Self::LoginOrWake => TriggerKind::LoginOrWake,
            Self::TerminalCommand => TriggerKind::TerminalCommand,
        }
    }
}

/// When a [`Trigger::Schedule`] fires: a cron expression, kept as the user
/// wrote it. [`Schedule::parse`] reads it: the daemon refuses one it can't
/// read, and the editors say so as it is typed.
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

/// The secret in a [`Trigger::LocalWebhook`]'s URL. A call that doesn't
/// present it doesn't start a Run, so any program on the machine can't.
///
/// Core only checks the shape: at least [`WebhookSecret::MIN_LEN`]
/// characters, each a letter, digit, `-` or `_`, which fit in a URL path
/// as they are. The daemon makes up the secret, from a source of
/// randomness.
///
/// `Debug` hides the value, so logs and test failures don't leak it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct WebhookSecret(String);

impl WebhookSecret {
    /// The fewest characters a secret has.
    pub const MIN_LEN: usize = 32;

    /// The secret written as `secret`.
    ///
    /// # Errors
    ///
    /// [`InvalidWebhookSecret`] when it is shorter than
    /// [`WebhookSecret::MIN_LEN`] or holds a character that isn't a letter,
    /// a digit, `-` or `_`.
    pub fn new(secret: impl Into<String>) -> Result<Self, InvalidWebhookSecret> {
        let secret = secret.into();
        let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if secret.len() < Self::MIN_LEN || !secret.chars().all(allowed) {
            return Err(InvalidWebhookSecret);
        }
        Ok(Self(secret))
    }

    /// The secret itself, for putting in the webhook's URL.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for WebhookSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WebhookSecret(<redacted>)")
    }
}

/// A webhook secret that was too short or held a character a URL path
/// can't carry as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidWebhookSecret;

impl fmt::Display for InvalidWebhookSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a webhook secret has at least {} letters, digits, '-' or '_'",
            WebhookSecret::MIN_LEN
        )
    }
}

impl Error for InvalidWebhookSecret {}

/// How a Run ended. A Run that hasn't ended has no outcome yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RunOutcome {
    /// Claude finished the Task's first turn.
    Completed,
    /// The turn ended in an error.
    Failed,
    /// The turn was cut short: the user stopped it, or the daemon went down
    /// while it ran.
    Interrupted,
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
    /// A Run as it was recorded, for rebuilding one from history or from
    /// another Machine. A new Run starts with [`Automation::fire`] or
    /// [`Automation::run_now`], which check the Run machines.
    #[must_use]
    pub const fn new(id: RunId, automation: AutomationId, task: TaskId, cause: RunCause) -> Self {
        Self {
            id,
            automation,
            task,
            cause,
        }
    }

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

/// What a new Run needs from the Machine it starts on: three ids the daemon
/// generates, and the Harness its Task runs on. A definition holds no
/// Harness of its own, so each Machine chooses (ADR 0197).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunIds {
    /// The Run's id.
    pub run: RunId,
    /// The id of the Task the Run is.
    pub task: TaskId,
    /// The harness session the Task starts.
    pub session: SessionId,
    /// The Harness the Task runs on: the default from Settings when it is
    /// ready, else the first ready one.
    pub harness: Harness,
}

impl Automation {
    /// An Automation whose Runs happen on `machines`. It starts turned on,
    /// with the slug its name makes.
    #[must_use]
    pub fn new(
        id: AutomationId,
        name: Name,
        definition: TaskDefinition,
        trigger: Trigger,
        machines: RunMachines,
    ) -> Self {
        Self {
            id,
            slug: Slug::of(name.as_str()),
            name,
            definition,
            trigger,
            machines,
            enabled: true,
        }
    }

    /// This Automation turned on or off. A turned-off Automation keeps its
    /// definition and Trigger, but the Trigger doesn't start Runs; "Run now"
    /// still does.
    #[must_use]
    pub fn with_enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }

    /// Whether the Automation is turned on, so its Trigger starts Runs.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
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

    /// This Automation known by `slug` instead of the one its name makes.
    /// The daemon saves it with one no other Automation has, picked by
    /// [`Slug::for_name`].
    #[must_use]
    pub fn with_slug(self, slug: Slug) -> Self {
        Self { slug, ..self }
    }

    /// The one word the command line knows the Automation by.
    #[must_use]
    pub const fn slug(&self) -> &Slug {
        &self.slug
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

    /// The Machines where this Automation's Runs happen.
    #[must_use]
    pub const fn machines(&self) -> &RunMachines {
        &self.machines
    }

    /// This Automation with its Runs happening on `machines` instead.
    #[must_use]
    pub fn with_machines(self, machines: RunMachines) -> Self {
        Self { machines, ..self }
    }

    /// Whether Runs of this Automation happen on `machine`. Only its Run
    /// machines watch for the Trigger.
    #[must_use]
    pub fn runs_on(&self, machine: MachineId) -> bool {
        self.machines.includes(machine)
    }

    /// Starts the Run that the Trigger firing on `machine` asks for.
    ///
    /// # Errors
    ///
    /// [`NotARunMachine`] when `machine` isn't one of its Run machines.
    pub fn fire(&self, machine: MachineId, ids: RunIds) -> Result<(Run, Task), NotARunMachine> {
        self.start(machine, RunCause::Trigger(self.trigger.kind()), ids)
    }

    /// Starts a Run by hand on `machine` with "Run now".
    ///
    /// # Errors
    ///
    /// [`NotARunMachine`] when `machine` isn't one of its Run machines.
    /// Another Machine asks the Run machines to run it now instead.
    pub fn run_now(&self, machine: MachineId, ids: RunIds) -> Result<(Run, Task), NotARunMachine> {
        self.start(machine, RunCause::RunNow, ids)
    }

    fn start(
        &self,
        machine: MachineId,
        cause: RunCause,
        ids: RunIds,
    ) -> Result<(Run, Task), NotARunMachine> {
        if !self.runs_on(machine) {
            return Err(NotARunMachine {
                machines: self.machines.clone(),
            });
        }
        let run = Run::new(ids.run, self.id, ids.task, cause);
        Ok((
            run,
            self.definition.to_task(ids.task, ids.session, ids.harness),
        ))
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

/// A Run that was refused because it would have started on a Machine that
/// isn't one of the Automation's Run machines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotARunMachine {
    /// The Machines where the Run can happen.
    pub machines: RunMachines,
}

impl fmt::Display for NotARunMachine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("this Automation doesn't run on this Machine")
    }
}

impl Error for NotARunMachine {}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{
        Automation, BlankPrompt, InvalidWebhookSecret, NoRunMachines, NotARunMachine, RunCause,
        RunIds, RunMachines, Schedule, TaskDefinition, Trigger, TriggerKind, WebhookSecret,
    };
    use crate::approval::ApprovalMode;
    use crate::folder::{Folder, FolderMode};
    use crate::name::Name;
    use crate::{Access, AccessLevel, Grant, Harness};
    use crate::{AutomationId, MachineId, ProjectId, RunId, SessionId, TaskId};

    const HOME: MachineId = MachineId::from_uuid(Uuid::from_u128(100));
    const LAPTOP: MachineId = MachineId::from_uuid(Uuid::from_u128(101));
    const STUDIO: MachineId = MachineId::from_uuid(Uuid::from_u128(102));

    fn ids() -> RunIds {
        RunIds {
            run: RunId::from_uuid(Uuid::from_u128(1)),
            task: TaskId::from_uuid(Uuid::from_u128(2)),
            session: SessionId::from_uuid(Uuid::from_u128(3)),
            harness: Harness::Codex,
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

    fn secret() -> WebhookSecret {
        WebhookSecret::new("k3Yq-9ZpL_x0AbCdEfGhIjKlMnOpQrSt").unwrap()
    }

    fn automation(trigger: Trigger) -> Automation {
        Automation::new(
            AutomationId::from_uuid(Uuid::from_u128(50)),
            Name::new("Receipts").unwrap(),
            definition(),
            trigger,
            RunMachines::one(HOME),
        )
    }

    #[test]
    fn a_runs_task_gets_the_definitions_read_only_folders() {
        let receipts = Folder::new("/home/ada/Receipts").unwrap();
        let definition = TaskDefinition::new(
            "File the receipts",
            Access::new(AccessLevel::FolderAccess),
            ApprovalMode::Ask,
        )
        .unwrap()
        .with_folder(receipts.clone())
        .with_folder_mode(receipts.clone(), FolderMode::ReadOnly);

        let task = definition.to_task(ids().task, ids().session, ids().harness);

        assert_eq!(task.own_folder_mode(&receipts), FolderMode::ReadOnly);
        assert_eq!(definition.read_only_marks(), [receipts]);
    }

    #[test]
    fn a_runs_task_starts_on_the_harness_the_machine_chose() {
        let (_run, task) = automation(Trigger::LoginOrWake)
            .run_now(HOME, ids())
            .unwrap();

        assert_eq!(task.harness(), Harness::Codex);
    }

    #[test]
    fn a_runs_task_reaches_its_projects_linked_ensemblr_projects() {
        let web = crate::EnsemblrProject::new("web", "Website").unwrap();
        let project = crate::Project::new(
            ProjectId::from_uuid(Uuid::from_u128(9)),
            Name::new("Receipts").unwrap(),
        )
        .with_ensemblr_projects(vec![web.clone()]);
        let task = definition().to_task(ids().task, ids().session, ids().harness);

        assert_eq!(task.ensemblr_projects(Some(&project)).unwrap(), [&web]);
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
        let automation = automation(Trigger::LocalWebhook(secret()));

        let (run, _) = automation.run_now(HOME, ids()).unwrap();

        assert_eq!(run.cause(), RunCause::RunNow);
    }

    #[test]
    fn a_run_is_a_task_set_up_from_the_automations_definition() {
        let automation = automation(Trigger::LoginOrWake);

        let (run, task) = automation.fire(HOME, ids()).unwrap();

        assert_eq!(run.task(), task.id());
        assert_eq!(task.session(), ids().session);
        assert_eq!(task.project(), automation.definition().project());
        assert_eq!(task.own_folders(), automation.definition().folders());
        assert_eq!(task.access(), automation.definition().access());
        assert_eq!(task.approval_mode(), ApprovalMode::Auto);
    }

    #[test]
    fn runs_happen_only_on_the_run_machines() {
        let automation = automation(Trigger::TerminalCommand);

        assert!(automation.runs_on(HOME));
        assert!(!automation.runs_on(LAPTOP));
        assert_eq!(
            automation.fire(LAPTOP, ids()),
            Err(NotARunMachine {
                machines: RunMachines::one(HOME)
            })
        );
    }

    #[test]
    fn an_automation_on_every_machine_runs_on_any_of_them() {
        let automation = automation(Trigger::LoginOrWake).with_machines(RunMachines::EVERY);

        for machine in [HOME, LAPTOP, STUDIO] {
            assert!(automation.runs_on(machine), "{machine}");
            assert!(automation.fire(machine, ids()).is_ok(), "{machine}");
        }
        assert_eq!(automation.machines().chosen(), None);
    }

    #[test]
    fn an_automation_on_some_machines_runs_on_each_of_them_and_no_other() {
        let machines = RunMachines::only([LAPTOP, STUDIO]).unwrap();
        let automation = automation(Trigger::LoginOrWake).with_machines(machines);

        assert!(automation.run_now(LAPTOP, ids()).is_ok());
        assert!(automation.run_now(STUDIO, ids()).is_ok());
        assert!(automation.run_now(HOME, ids()).is_err());
    }

    #[test]
    fn picked_run_machines_keep_their_order_and_drop_repeats() {
        let machines = RunMachines::only([STUDIO, HOME, STUDIO]).unwrap();

        assert_eq!(machines.chosen(), Some(&[STUDIO, HOME][..]));
    }

    #[test]
    fn an_automation_runs_on_at_least_one_machine() {
        assert_eq!(RunMachines::only([]), Err(NoRunMachines));
    }

    #[test]
    fn a_new_automation_is_turned_on_and_can_be_turned_off() {
        let automation = automation(Trigger::LoginOrWake);

        assert!(automation.enabled());
        assert!(!automation.clone().with_enabled(false).enabled());
        assert_eq!(
            automation.clone().with_enabled(false).with_enabled(true),
            automation
        );
    }

    #[test]
    fn run_now_on_another_machine_points_at_the_run_machines() {
        let automation = automation(Trigger::TerminalCommand);

        let refused = automation.run_now(LAPTOP, ids()).unwrap_err();

        assert_eq!(refused.machines, RunMachines::one(HOME));
    }

    #[test]
    fn a_trigger_knows_its_kind() {
        let watched = Trigger::WatchedFolder(Folder::new("/home/ada/Inbox").unwrap());

        assert_eq!(watched.kind(), TriggerKind::WatchedFolder);
        assert_eq!(Trigger::LoginOrWake.kind(), TriggerKind::LoginOrWake);
    }

    #[test]
    fn a_webhook_trigger_knows_its_kind() {
        assert_eq!(
            Trigger::LocalWebhook(secret()).kind(),
            TriggerKind::LocalWebhook
        );
    }

    #[test]
    fn a_webhook_secret_keeps_what_it_was_given() {
        assert_eq!(secret().as_str(), "k3Yq-9ZpL_x0AbCdEfGhIjKlMnOpQrSt");
    }

    #[test]
    fn a_webhook_secret_needs_32_characters() {
        assert_eq!(
            WebhookSecret::new("a".repeat(31)),
            Err(InvalidWebhookSecret)
        );
        assert!(WebhookSecret::new("a".repeat(32)).is_ok());
    }

    #[test]
    fn a_webhook_secret_refuses_characters_a_url_path_cant_carry() {
        for bad in ["/", " ", "?", "é", "."] {
            let secret = format!("{}{bad}", "a".repeat(40));

            assert_eq!(WebhookSecret::new(secret), Err(InvalidWebhookSecret));
        }
    }

    #[test]
    fn a_webhook_secret_does_not_show_in_debug_output() {
        let shown = format!("{:?}", Trigger::LocalWebhook(secret()));

        assert!(!shown.contains("k3Yq"));
        assert!(shown.contains("redacted"));
    }
}
