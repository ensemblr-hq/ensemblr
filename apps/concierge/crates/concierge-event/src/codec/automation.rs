//! Automations, their Triggers and Runs as the log writes them down.

use std::fmt;
use std::path::PathBuf;

use concierge_core::{
    Automation, AutomationId, FolderMode, MachineId, ProjectId, Run, RunCause, RunId, RunMachines,
    RunOutcome, Schedule, Slug, TaskDefinition, TaskId, Trigger, TriggerKind, WebhookSecret,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Corrupt, StoredAccess, StoredApprovalMode, StoredConnectorChoices, corrupt, folder_paths,
    to_folder, to_folders, to_name,
};
use crate::event::AutomationEvent;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StoredAutomationEvent {
    Saved {
        automation: StoredAutomation,
    },
    Deleted {
        automation: Uuid,
    },
    Placed {
        automation: Uuid,
        rank: i64,
    },
    ConnectorsChanged {
        automation: Uuid,
        #[serde(default)]
        choices: StoredConnectorChoices,
    },
    RunStarted {
        run: StoredRun,
    },
    RunEnded {
        run: Uuid,
        outcome: StoredRunOutcome,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAutomation {
    pub id: Uuid,
    name: String,
    /// Absent in an Automation saved before it had one, which goes by the
    /// slug its name makes.
    #[serde(default)]
    slug: Option<String>,
    prompt: String,
    project: Option<Uuid>,
    folders: Vec<PathBuf>,
    /// The Folders each Run gets read only, its own and its Project's
    /// (ADR 0093).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    read_only: Vec<PathBuf>,
    access: StoredAccess,
    approval_mode: StoredApprovalMode,
    trigger: StoredTrigger,
    /// The first Run machine, or the nil id for every Machine. Still
    /// written so a Concierge from before Run machines reads the event, and
    /// runs the Automation there alone (ADR 0092).
    home_machine: Uuid,
    /// Absent in an Automation saved before it had Run machines, or saved
    /// again by a Concierge from before them. It runs on `home_machine`
    /// alone, or on every Machine when that is the nil id.
    #[serde(default)]
    machines: Option<StoredRunMachines>,
    /// Absent in an Automation saved before it could be turned off.
    #[serde(default = "turned_on")]
    enabled: bool,
}

const fn turned_on() -> bool {
    true
}

impl StoredAutomation {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The Project the Automation is in, if any.
    pub const fn project(&self) -> Option<Uuid> {
        self.project
    }
}

/// Where an Automation's Runs happen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredRunMachines {
    Every,
    Only {
        machines: Vec<Uuid>,
    },
    /// A choice a newer Concierge wrote. The Automation runs on its
    /// `home_machine`, as that Concierge meant older ones to.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredTrigger {
    Schedule {
        cron: String,
    },
    WatchedFolder {
        folder: PathBuf,
    },
    LocalWebhook {
        /// Absent in a webhook saved before it had a secret.
        #[serde(default)]
        secret: Option<StoredSecret>,
    },
    LoginOrWake,
    TerminalCommand,
}

/// A webhook secret as written down: a plain JSON string whose `Debug`
/// hides the value.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
struct StoredSecret(String);

impl fmt::Debug for StoredSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StoredSecret(<redacted>)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredRunOutcome {
    Completed,
    Failed,
    Interrupted,
    /// An outcome a newer Concierge wrote. The event stays in the log and
    /// changes nothing here (ADR 0011).
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredTriggerKind {
    Schedule,
    WatchedFolder,
    LocalWebhook,
    LoginOrWake,
    TerminalCommand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredRun {
    pub id: Uuid,
    pub automation: Uuid,
    pub task: Uuid,
    cause: StoredRunCause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredRunCause {
    Trigger { trigger: StoredTriggerKind },
    RunNow,
}

impl StoredAutomationEvent {
    pub(super) fn from_event(event: &AutomationEvent) -> Self {
        match event {
            AutomationEvent::Saved(automation) => Self::Saved {
                automation: StoredAutomation::from_automation(automation),
            },
            AutomationEvent::Deleted { automation } => Self::Deleted {
                automation: automation.uuid(),
            },
            AutomationEvent::Placed { automation, rank } => Self::Placed {
                automation: automation.uuid(),
                rank: *rank,
            },
            AutomationEvent::ConnectorsChanged {
                automation,
                choices,
            } => Self::ConnectorsChanged {
                automation: automation.uuid(),
                choices: StoredConnectorChoices::from_choices(choices),
            },
            AutomationEvent::RunStarted(run) => Self::RunStarted {
                run: StoredRun::from_run(*run),
            },
            AutomationEvent::RunEnded { run, outcome } => Self::RunEnded {
                run: run.uuid(),
                outcome: StoredRunOutcome::from_outcome(*outcome),
            },
        }
    }

    pub(super) fn to_event(&self) -> Result<Option<AutomationEvent>, Corrupt> {
        Ok(Some(match self {
            Self::Saved { automation } => AutomationEvent::Saved(automation.to_automation()?),
            Self::Deleted { automation } => AutomationEvent::Deleted {
                automation: AutomationId::from_uuid(*automation),
            },
            Self::Placed { automation, rank } => AutomationEvent::Placed {
                automation: AutomationId::from_uuid(*automation),
                rank: *rank,
            },
            Self::ConnectorsChanged {
                automation,
                choices,
            } => AutomationEvent::ConnectorsChanged {
                automation: AutomationId::from_uuid(*automation),
                choices: choices.to_choices(),
            },
            Self::RunStarted { run } => AutomationEvent::RunStarted(run.to_run()),
            Self::RunEnded { run, outcome } => match outcome.to_outcome() {
                Some(outcome) => AutomationEvent::RunEnded {
                    run: RunId::from_uuid(*run),
                    outcome,
                },
                None => return Ok(None),
            },
            Self::Unknown => return Ok(None),
        }))
    }
}

impl StoredAutomation {
    fn from_automation(automation: &Automation) -> Self {
        let definition = automation.definition();
        Self {
            id: automation.id().uuid(),
            name: automation.name().as_str().to_owned(),
            slug: Some(automation.slug().as_str().to_owned()),
            prompt: definition.prompt().to_owned(),
            project: definition.project().map(ProjectId::uuid),
            folders: folder_paths(definition.folders()),
            read_only: folder_paths(definition.read_only_marks()),
            access: StoredAccess::from_access(definition.access()),
            approval_mode: StoredApprovalMode::from_mode(definition.approval_mode()),
            trigger: StoredTrigger::from_trigger(automation.trigger()),
            home_machine: automation
                .machines()
                .chosen()
                .and_then(<[MachineId]>::first)
                .map_or(Uuid::nil(), |machine| machine.uuid()),
            machines: Some(StoredRunMachines::from_machines(automation.machines())),
            enabled: automation.enabled(),
        }
    }

    pub fn to_automation(&self) -> Result<Automation, Corrupt> {
        let definition = TaskDefinition::new(
            self.prompt.clone(),
            self.access.to_access()?,
            self.approval_mode.to_mode(),
        )
        .map_err(corrupt)?;
        let definition = match self.project {
            Some(project) => definition.in_project(ProjectId::from_uuid(project)),
            None => definition,
        };
        let definition = to_folders(&self.folders)?
            .into_iter()
            .fold(definition, TaskDefinition::with_folder);
        let definition = to_folders(&self.read_only)?
            .into_iter()
            .fold(definition, |definition, folder| {
                definition.with_folder_mode(folder, FolderMode::ReadOnly)
            });
        let automation = Automation::new(
            AutomationId::from_uuid(self.id),
            to_name(&self.name)?,
            definition,
            self.trigger.to_trigger()?,
            self.run_machines()?,
        )
        .with_enabled(self.enabled);
        Ok(match &self.slug {
            Some(slug) => automation.with_slug(Slug::new(slug.as_str()).map_err(corrupt)?),
            None => automation,
        })
    }
}

impl StoredAutomation {
    fn run_machines(&self) -> Result<RunMachines, Corrupt> {
        Ok(match &self.machines {
            // Only an Automation on every Machine writes the nil id, so an
            // older Concierge that saved it again, dropping `machines`,
            // still means every Machine.
            None | Some(StoredRunMachines::Unknown) if self.home_machine.is_nil() => {
                RunMachines::EVERY
            }
            None | Some(StoredRunMachines::Unknown) => {
                RunMachines::one(MachineId::from_uuid(self.home_machine))
            }
            Some(StoredRunMachines::Every) => RunMachines::EVERY,
            Some(StoredRunMachines::Only { machines }) => {
                RunMachines::only(machines.iter().copied().map(MachineId::from_uuid))
                    .map_err(corrupt)?
            }
        })
    }
}

impl StoredRunMachines {
    fn from_machines(machines: &RunMachines) -> Self {
        match machines.chosen() {
            None => Self::Every,
            Some(chosen) => Self::Only {
                machines: chosen.iter().map(|machine| machine.uuid()).collect(),
            },
        }
    }
}

impl StoredTrigger {
    fn from_trigger(trigger: &Trigger) -> Self {
        match trigger {
            Trigger::Schedule(schedule) => Self::Schedule {
                cron: schedule.cron().to_owned(),
            },
            Trigger::WatchedFolder(folder) => Self::WatchedFolder {
                folder: folder.path().to_owned(),
            },
            Trigger::LocalWebhook(secret) => Self::LocalWebhook {
                secret: Some(StoredSecret(secret.as_str().to_owned())),
            },
            Trigger::LoginOrWake => Self::LoginOrWake,
            Trigger::TerminalCommand => Self::TerminalCommand,
        }
    }

    fn to_trigger(&self) -> Result<Trigger, Corrupt> {
        Ok(match self {
            Self::Schedule { cron } => Trigger::Schedule(Schedule::new(cron.clone())),
            Self::WatchedFolder { folder } => Trigger::WatchedFolder(to_folder(folder)?),
            Self::LocalWebhook { secret } => {
                let secret = secret
                    .as_ref()
                    .ok_or_else(|| corrupt("a webhook Trigger has no secret"))?;
                Trigger::LocalWebhook(WebhookSecret::new(secret.0.clone()).map_err(corrupt)?)
            }
            Self::LoginOrWake => Trigger::LoginOrWake,
            Self::TerminalCommand => Trigger::TerminalCommand,
        })
    }
}

impl StoredTriggerKind {
    fn from_kind(kind: TriggerKind) -> Self {
        match kind {
            TriggerKind::Schedule => Self::Schedule,
            TriggerKind::WatchedFolder => Self::WatchedFolder,
            TriggerKind::LocalWebhook => Self::LocalWebhook,
            TriggerKind::LoginOrWake => Self::LoginOrWake,
            TriggerKind::TerminalCommand => Self::TerminalCommand,
        }
    }

    fn to_kind(self) -> TriggerKind {
        match self {
            Self::Schedule => TriggerKind::Schedule,
            Self::WatchedFolder => TriggerKind::WatchedFolder,
            Self::LocalWebhook => TriggerKind::LocalWebhook,
            Self::LoginOrWake => TriggerKind::LoginOrWake,
            Self::TerminalCommand => TriggerKind::TerminalCommand,
        }
    }
}

impl StoredRunOutcome {
    fn from_outcome(outcome: RunOutcome) -> Self {
        match outcome {
            RunOutcome::Completed => Self::Completed,
            RunOutcome::Failed => Self::Failed,
            RunOutcome::Interrupted => Self::Interrupted,
        }
    }

    /// The outcome this stands for, or `None` for one this version doesn't
    /// know.
    pub fn to_outcome(self) -> Option<RunOutcome> {
        match self {
            Self::Completed => Some(RunOutcome::Completed),
            Self::Failed => Some(RunOutcome::Failed),
            Self::Interrupted => Some(RunOutcome::Interrupted),
            Self::Unknown => None,
        }
    }

    /// How the runs table spells it, or `None` for an outcome this version
    /// doesn't know.
    pub fn spelled(self) -> Option<&'static str> {
        match self {
            Self::Completed => Some("completed"),
            Self::Failed => Some("failed"),
            Self::Interrupted => Some("interrupted"),
            Self::Unknown => None,
        }
    }

    pub fn from_spelled(spelled: &str) -> Result<RunOutcome, Corrupt> {
        match spelled {
            "completed" => Ok(RunOutcome::Completed),
            "failed" => Ok(RunOutcome::Failed),
            "interrupted" => Ok(RunOutcome::Interrupted),
            other => Err(corrupt(format!("unknown Run outcome {other:?}"))),
        }
    }
}

impl StoredRun {
    fn from_run(run: Run) -> Self {
        Self {
            id: run.id().uuid(),
            automation: run.automation().uuid(),
            task: run.task().uuid(),
            cause: match run.cause() {
                RunCause::Trigger(kind) => StoredRunCause::Trigger {
                    trigger: StoredTriggerKind::from_kind(kind),
                },
                RunCause::RunNow => StoredRunCause::RunNow,
            },
        }
    }

    pub fn to_run(self) -> Run {
        Run::new(
            RunId::from_uuid(self.id),
            AutomationId::from_uuid(self.automation),
            TaskId::from_uuid(self.task),
            match self.cause {
                StoredRunCause::Trigger { trigger } => RunCause::Trigger(trigger.to_kind()),
                StoredRunCause::RunNow => RunCause::RunNow,
            },
        )
    }
}
