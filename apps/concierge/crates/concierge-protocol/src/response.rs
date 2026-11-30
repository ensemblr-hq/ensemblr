//! What the daemon answers a request with.

use std::path::PathBuf;

use concierge_core::Harness;
use serde::{Deserialize, Serialize};

use crate::account::{AccountKeyStatus, AccountsStatus, CollaboratorKey};
use crate::automation::{AutomationInfo, RunInfo};
use crate::composer::{FileMatch, ModelOption};
use crate::computer_use::ComputerUseState;
use crate::connector::ConnectorsReport;
use crate::defaults::NewTaskDefaults;
use crate::diagnostics::{Diagnostics, SetupCheck};
use crate::ensemblr::EnsemblrProjectInfo;
use crate::grant::GrantStatus;
use crate::network::NetworkSettings;
use crate::placement::ReachWarning;
use crate::project::{
    InstructionsPreview, OutputInfo, ProjectInfo, ProjectMemory, ProjectOutput, TaskDirectories,
};
use crate::published::PublishedCopy;
use crate::search::SearchHit;
use crate::skill::SkillsList;
use crate::storage::{StorageReport, TaskStorage, TrashOutcome};
use crate::task::{HistoryPage, TaskInfo, TaskState};
use crate::wire;

/// A successful answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    /// Current state of local application updates.
    UpdateSnapshot(ensemblr_base::update::UpdateSnapshot),
    /// Disposition of an update installation request.
    UpdateRestart(ensemblr_base::update::UpdateRestart),
    /// The request did what it asked.
    Done,
    /// The message wasn't sent yet: another Machine runs a turn in the
    /// Task, so it waits here and goes out once that turn ends (ADR 0077).
    /// It is in the Task's held messages until then.
    Held,
    /// Tasks, the most recently active first.
    Tasks {
        /// The Tasks.
        tasks: Vec<TaskInfo>,
    },
    /// One Task.
    Task {
        /// The Task. Boxed: it is among the largest answers.
        task: Box<TaskInfo>,
    },
    /// A page of history.
    History {
        /// The page.
        page: HistoryPage,
    },
    /// A Task subscription is open.
    TaskSubscribed {
        /// The Task's state as the subscription starts. Boxed: it is among
        /// the largest answers.
        state: Box<TaskState>,
    },
    /// A Task list subscription is open.
    TaskListSubscribed {
        /// The Tasks as the subscription starts, the most recently active
        /// first, archived ones included.
        tasks: Vec<TaskInfo>,
    },
    /// What a search found, the best matches first.
    SearchResults {
        /// The matches.
        hits: Vec<SearchHit>,
    },
    /// What the daemon found out about the user's Harnesses.
    Setup {
        /// Whether each is installed, recent enough and signed in. Boxed:
        /// it is among the larger answers.
        check: Box<SetupCheck>,
    },
    /// Whether each Grant can work on this machine.
    Grants {
        /// One status per Grant.
        statuses: Vec<GrantStatus>,
    },
    /// What a new Task starts with when its request leaves it out.
    NewTaskDefaults {
        /// The defaults.
        defaults: NewTaskDefaults,
        /// The models the latest `claude` offered, as the composer lists
        /// them, so Settings can offer them too and tell when the default
        /// model is gone. Empty until a `claude` has started.
        #[serde(default)]
        models: Vec<ModelOption>,
        /// The Harnesses installed on this Machine, so a picker can
        /// disable the others (ADR 0087). Empty from a daemon from before
        /// Harnesses, which only has Claude Code.
        #[serde(default, with = "wire::harnesses")]
        installed_harnesses: Vec<Harness>,
        /// The starred models, `<harness word>/<model>`, in the order
        /// starred (ADR 0144). Empty from a daemon from before stars.
        #[serde(default)]
        starred_models: Vec<String>,
        /// Each installed Harness's models, as it last offered them, for
        /// the model picker. Empty from a daemon from before it.
        #[serde(default)]
        harness_models: Vec<crate::HarnessModels>,
    },
    /// What the daemon knows about itself and this machine.
    Diagnostics {
        /// What it found. Boxed: it is among the largest answers.
        diagnostics: Box<Diagnostics>,
    },
    /// What a reference in a Task's answer shows as (ADR 0132).
    Media {
        /// It.
        media: crate::Media,
    },
    /// How the daemon treats pictures from the web (ADR 0132).
    MediaSettings {
        /// The settings.
        settings: crate::MediaSettings,
    },
    /// The hosts a sandbox may reach below Home access.
    NetworkSettings {
        /// What `sandbox.json` says about them. Boxed: it is among the
        /// largest answers.
        settings: Box<NetworkSettings>,
    },
    /// Every Account this Machine is signed in to, and the sign-in on its
    /// way.
    Accounts {
        /// The status.
        status: Box<AccountsStatus>,
    },
    /// The keys of each Account this Machine is signed in to (ADR 0098),
    /// the earliest signed in first.
    AccountKeys {
        /// One for each Account.
        keys: Vec<AccountKeyStatus>,
    },
    /// The fingerprints of the Accounts in a shared Task (ADR 0098).
    CollaboratorKeys {
        /// The Account that started the Task first, then the Collaborators
        /// in the order they were invited. This Machine's own Account is
        /// among them.
        keys: Vec<CollaboratorKey>,
    },
    /// The Connectors, and what one scope says about them.
    Connectors {
        /// What the daemon knows. Boxed: it is among the largest answers.
        report: Box<ConnectorsReport>,
    },
    /// Everything Concierge keeps on disk.
    Storage {
        /// What the daemon measured. Boxed: it is among the largest answers.
        report: Box<StorageReport>,
    },
    /// A Task's Published copies, newest first (ADR 0095).
    PublishedCopies {
        /// The copies.
        copies: Vec<PublishedCopy>,
    },
    /// One Task's files on disk.
    TaskStorage {
        /// The Task and its files.
        task: Box<TaskStorage>,
    },
    /// What moving files to the trash did.
    Trashed {
        /// The paths that went and those that stayed, and the report
        /// measured afterwards.
        outcome: Box<TrashOutcome>,
    },
    /// The daemon will restart.
    Restarting {
        /// How many Tasks it waits for: those working or waiting for an
        /// answer when it was asked. Zero when it stops at once.
        waiting: u32,
    },
    /// This client is an overlay host for Computer use.
    ComputerUseSubscribed {
        /// What waits and shows as the subscription starts.
        state: ComputerUseState,
    },
    /// The files a Task created or changed.
    Outputs {
        /// The files, by path.
        outputs: Vec<OutputInfo>,
    },
    /// Projects, by name.
    Projects {
        /// The Projects.
        projects: Vec<ProjectInfo>,
    },
    /// One Project.
    Project {
        /// The Project.
        project: ProjectInfo,
    },
    /// Automations: the ones the user placed in that order, then the rest
    /// by name.
    Automations {
        /// The Automations.
        automations: Vec<AutomationInfo>,
    },
    /// One Automation.
    Automation {
        /// The Automation. Boxed: it is the largest answer by far.
        automation: Box<AutomationInfo>,
    },
    /// An Automation's Runs, newest first.
    Runs {
        /// The Runs.
        runs: Vec<RunInfo>,
    },
    /// The Run a Task is, or `None` when no Automation started it.
    RunOfTask {
        /// The Run.
        run: Option<RunInfo>,
    },
    /// One Run.
    Run {
        /// The Run.
        run: RunInfo,
    },
    /// "Run now" from a Machine that isn't one of the Automation's Run
    /// machines (ADR 0078, 0092): the daemon sent a request to each of them
    /// through the Sync server, and each starts a Run when it hears it.
    /// There is no Run to show yet; they arrive with the Automation's Runs.
    RunRequested {
        /// The names of the Machines asked.
        machines: Vec<String>,
    },
    /// Files a Task reaches, the best matches first.
    Files {
        /// The matches.
        files: Vec<FileMatch>,
    },
    /// Where a Project's Instructions are.
    Instructions {
        /// The file. It exists, possibly empty.
        path: PathBuf,
    },
    /// The start of a Project's Instructions.
    InstructionsPreview {
        /// The text.
        preview: InstructionsPreview,
    },
    /// What is in a Project's Memory.
    Memory {
        /// The Memory.
        memory: ProjectMemory,
    },
    /// What one file of a Project's Memory holds.
    MemoryText {
        /// The text, as UTF-8 with anything else replaced.
        text: String,
    },
    /// Concierge Skills and each installed Harness's own.
    Skills {
        /// The Skills.
        skills: SkillsList,
    },
    /// The whole `SKILL.md` of a Concierge Skill.
    SkillText {
        /// The text.
        text: String,
    },
    /// The Outputs of a Project's Tasks, the most recently changed first.
    ProjectOutputs {
        /// The files, each with its Task.
        outputs: Vec<ProjectOutput>,
    },
    /// Where a Task's Scratch and its Project's directory are.
    TaskDirectories {
        /// The directories.
        directories: TaskDirectories,
    },
    /// For each path a [`Request::AccountReach`](crate::Request::AccountReach)
    /// named, in order, what the Composer warns about it, or `None` when
    /// the file stays within the Task's Account (ADR 0097).
    AccountReach {
        /// The warnings.
        warnings: Vec<Option<ReachWarning>>,
    },
    /// The Projects Ensemblr has on this Machine, for linking, in its
    /// order. Asked for while the Bridge isn't
    /// [`Running`](crate::EnsemblrState::Running), or refused by Ensemblr,
    /// the request fails with
    /// [`FailureKind::EnsemblrUnavailable`](crate::FailureKind::EnsemblrUnavailable).
    EnsemblrProjects {
        /// The Projects.
        projects: Vec<EnsemblrProjectInfo>,
    },
}
