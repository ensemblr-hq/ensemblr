//! Concierge's domain model, named after `GLOSSARY.md`.
//!
//! Plain types and the rules between them. Nothing here does I/O, spawns a
//! process or knows which platform it runs on; the daemon and the UIs build
//! on these types instead of defining their own. Ids come from the daemon,
//! so this crate needs no randomness or clock either.
//!
//! Where each Glossary term lives:
//!
//! | Term | Type or rule |
//! | --- | --- |
//! | Task | [`Task`], identified by [`TaskId`] |
//! | Chat, Cowork task | [`TaskKind`], derived by [`Task::kind`] |
//! | Folder | [`Folder`], [`AccessLevel::reaches_folders`] |
//! | Project | [`Project`], identified by [`ProjectId`] |
//! | Instructions | [`Instructions`] |
//! | Memory | [`MemoryFileName`], its index [`MEMORY_INDEX`], kept tidy by [`index_without`] |
//! | Skill | [`Skill`], named by [`SkillName`] |
//! | Front matter of a Memory file or a Skill | [`front_matter_value`] |
//! | Scratch | [`Scratch`], and [`WorkingDirectory::Scratch`] |
//! | Output | [`Output`] |
//! | What Open does with a file a Task shows | [`Opening`] |
//! | Work file, work folder | [`is_work_file`], [`is_work_folder`], [`WORK_FOLDER`] |
//! | Access level and its four levels | [`AccessLevel`] |
//! | A host Folder access may reach | [`HostPattern`], checked by [`HostPattern::advice`] |
//! | Grant, Browser control, Computer use | [`Grant`], [`Grants`], [`AccessLevel::permits`] |
//! | Connector, Allowed, Ask first, Off | [`ConnectorName`], [`ConnectorSetting`], [`ConnectorChoices::effective`] |
//! | Online service, App on this computer, Program on this computer | [`ConnectorKind`] |
//! | Approval mode, Ask, Auto, Never ask | [`ApprovalMode`], [`ApprovalMode::decide`], why it asks: [`AskReason`] |
//! | Automation | [`Automation`], identified by [`AutomationId`] |
//! | Slug | [`Slug`], picked by [`Slug::for_name`] |
//! | Trigger | [`Trigger`]; a schedule is [`Schedule`], read by [`Schedule::parse`] |
//! | Run | [`Run`], identified by [`RunId`] |
//! | Run machines | [`RunMachines`], [`Automation::machines`], [`Automation::runs_on`] |
//! | Machine | [`Machine`], identified by [`MachineId`] |
//! | Account, Alias | known by an [`EmailAddress`], identified by [`AccountId`], proven with a [`SignInCode`]; its Alias is a [`Name`] |
//! | A Task's model | [`Model`], [`Task::model`] |
//! | Thinking level | [`ThinkingLevel`], [`Task::thinking_level`] |
//! | Share | [`Share`], and the `concierge://share` link [`Share::from_link`] reads |

mod account;
mod approval;
mod automation;
mod connector;
mod ensemblr;
mod folder;
mod front_matter;
mod id;
mod machine;
mod memory;
mod name;
mod opening;
mod output;
mod project;
mod schedule;
mod share;
mod skill;
mod slug;
mod starred;
mod task;

pub use account::AccountChoice;
pub use approval::{Action, ActionKind, ApprovalMode, AskReason, Decision, Reach};
pub use automation::{
    Automation, BlankPrompt, InvalidWebhookSecret, NEW_AUTOMATION_ACCESS_LEVEL, NoRunMachines,
    NotARunMachine, Run, RunCause, RunIds, RunMachines, RunOutcome, Schedule, TaskDefinition,
    Trigger, TriggerKind, WebhookSecret,
};
pub use connector::{
    ConnectorAddress, ConnectorChange, ConnectorChoices, ConnectorKind, ConnectorName,
    ConnectorOrigin, DEFAULT_CONNECTOR_SETTING, ENSEMBLR_CONNECTOR, InvalidConnectorName,
    MAX_CONNECTOR_NAME,
};
pub use ensemblr::{
    EnsemblrProject, InvalidEnsemblrProject, MAX_ENSEMBLR_PROJECT_ID, MAX_ENSEMBLR_PROJECT_NAME,
    MAX_LINKED_ENSEMBLR_PROJECTS,
};
pub use ensemblr_base::{
    Access, AccessLevel, AccountId, CODEX_APP_PREFIX, ConnectorSetting, EmailAddress, Grant,
    GrantNeedsHigherAccess, Grants, Harness, HostAdvice, HostPattern, Install, InvalidEmailAddress,
    InvalidHostPattern, InvalidModel, InvalidSignInCode, MAX_MODEL_LENGTH, MachineId, Model,
    ParseIdError, SHARED_SERVICES, SessionId, SignInCode, ThinkingLevel, capitalised, lexical,
};
pub use folder::{Folder, FolderMode, RelativePath, Scratch, marked_paths};
pub use front_matter::front_matter_value;
pub use id::{AutomationId, ProjectId, RunId, TaskId};
pub use machine::Machine;
pub use memory::{
    InvalidMemoryFileName, MAX_MEMORY_FILE_NAME, MEMORY_INDEX, MemoryFileName, index_without,
};
pub use name::{BlankName, Name};
pub use opening::Opening;
pub use output::{Output, OutputChange, WORK_FOLDER, is_work_file, is_work_folder};
pub use project::{Instructions, Project};
pub use schedule::{InvalidSchedule, ParsedSchedule, ScheduleDays, ScheduleShape};
pub use share::{
    LeftOut, MAX_LINK_LENGTH, MAX_SHARED_FILES, MAX_SHARED_LINKS, MAX_SHARED_TEXT,
    MAX_TITLE_LENGTH, SCHEME, Share, ShareArgumentError,
};
pub use skill::{
    InvalidSkill, InvalidSkillName, MAX_SKILL_DESCRIPTION, MAX_SKILL_NAME, MAX_SKILL_TEXT, Skill,
    SkillName,
};
pub use slug::{InvalidSlug, Slug};
pub use starred::StarredModels;
pub use task::{AccessLevelChange, Restart, Task, TaskKind, WorkingDirectory, WrongProject};
