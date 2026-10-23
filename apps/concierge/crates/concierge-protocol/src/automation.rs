//! Automations and their Runs, as clients see them.

use std::path::PathBuf;

use concierge_core::{
    AccessLevel, AccountChoice, ApprovalMode, AutomationId, Grant, MachineId, NoRunMachines,
    ProjectId, RunId, RunMachines, TaskId,
};
use serde::{Deserialize, Serialize};

use crate::task::TaskStatus;
use crate::wire;

/// What starts a Run of an Automation, with the settings the user chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TriggerSpec {
    /// A schedule.
    Schedule {
        /// A five-field cron expression, such as `0 9 * * MON`.
        cron: String,
    },
    /// A change in a watched Folder.
    WatchedFolder {
        /// The Folder, as an absolute path to a directory.
        path: PathBuf,
    },
    /// A call to the Automation's webhook on localhost. The daemon makes up
    /// the secret; see [`AutomationInfo::webhook`].
    LocalWebhook,
    /// The user logging in or the machine waking.
    LoginOrWake,
    /// `concierge run <automation>` in a terminal.
    TerminalCommand,
}

/// Where an Automation's Runs happen: its Run machines (ADR 0092).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunMachinesSpec {
    /// Every Machine of the Account, those that sign in later too.
    Every,
    /// Only these Machines, in the order picked.
    Only {
        /// The Machines. At least one.
        #[serde(with = "wire::ids")]
        machines: Vec<MachineId>,
    },
}

impl RunMachinesSpec {
    /// What `machines` are, as a client sees them.
    #[must_use]
    pub fn of(machines: &RunMachines) -> Self {
        match machines.chosen() {
            None => Self::Every,
            Some(chosen) => Self::Only {
                machines: chosen.to_vec(),
            },
        }
    }

    /// The Run machines this says.
    ///
    /// # Errors
    ///
    /// [`NoRunMachines`] for [`RunMachinesSpec::Only`] with no Machine.
    pub fn to_run_machines(&self) -> Result<RunMachines, NoRunMachines> {
        match self {
            Self::Every => Ok(RunMachines::EVERY),
            Self::Only { machines } => RunMachines::only(machines.iter().copied()),
        }
    }
}

/// What a client sends to make an Automation or to replace one: everything
/// the user edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationSpec {
    /// Its name.
    pub name: String,
    /// What each Run starts with.
    pub prompt: String,
    /// The Project each Run's Task belongs to, if any.
    #[serde(default, with = "wire::optional_id")]
    pub project: Option<ProjectId>,
    /// Folders each Run's Task gets on top of its Project's, as absolute
    /// paths.
    #[serde(default)]
    pub folders: Vec<PathBuf>,
    /// The Folders each Run's Task gets read only, from `folders` or its
    /// Project's (ADR 0093).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_only: Vec<PathBuf>,
    /// Each Run's Access level.
    #[serde(with = "wire::access_level")]
    pub access: AccessLevel,
    /// The Grants each Run's Task gets. The Access level has to permit
    /// every one.
    #[serde(default, with = "wire::grants")]
    pub grants: Vec<Grant>,
    /// Each Run's Approval mode.
    #[serde(with = "wire::approval_mode")]
    pub approval_mode: ApprovalMode,
    /// What starts a Run.
    pub trigger: TriggerSpec,
    /// Where its Runs happen. `None` makes a new Automation run on this
    /// Machine alone and leaves an edited one's as they were. The daemon's
    /// answers always say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machines: Option<RunMachinesSpec>,
}

/// Where a webhook Automation listens, and the secret that opens it.
///
/// Showing the secret is the point: the user pastes it into whatever calls
/// the webhook. It goes to clients of the daemon and nowhere else.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebhookInfo {
    /// The URL to call, without the secret.
    pub url: String,
    /// The secret a call has to present.
    pub secret: String,
}

impl std::fmt::Debug for WebhookInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebhookInfo")
            .field("url", &self.url)
            .field("secret", &"<redacted>")
            .finish()
    }
}

/// An Automation as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationInfo {
    /// The Automation.
    #[serde(with = "wire::id")]
    pub id: AutomationId,
    /// The one word `concierge run` and the other commands know it by,
    /// made from its name and unique among Automations (ADR 0045).
    pub slug: String,
    /// What the user edits.
    #[serde(flatten)]
    pub spec: AutomationSpec,
    /// What the Account's Machines call its Run machines, in the order
    /// picked. Empty when it runs on every Machine.
    #[serde(default)]
    pub machine_names: Vec<String>,
    /// Whether this Machine is one of its Run machines, so "Run now"
    /// starts the Run here.
    pub runs_here: bool,
    /// Whether it is turned on. A turned-off Automation's Trigger starts no
    /// Runs, so it is never armed; "Run now" still starts one. Turned on and
    /// off with its own request, never by saving the spec, so a Save from
    /// an editor opened earlier doesn't undo it.
    pub enabled: bool,
    /// Whether the daemon watches for its Trigger now.
    pub armed: bool,
    /// Why the Trigger isn't armed or can't fire, in words a person can
    /// act on.
    pub problem: Option<String>,
    /// When a schedule fires next, in milliseconds since the Unix epoch.
    pub next_run: Option<u64>,
    /// When its latest Run started, in milliseconds since the Unix epoch.
    pub last_run: Option<u64>,
    /// Its webhook, for an Automation with a webhook Trigger.
    pub webhook: Option<WebhookInfo>,
    /// Where it lives (ADR 0097): its Account, or This Machine only.
    #[serde(
        default = "wire::account_choice::this_machine_only",
        with = "wire::account_choice"
    )]
    pub account: AccountChoice,
}

/// Why a Run started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunCause {
    /// Someone chose "Run now". This isn't a Trigger.
    RunNow,
    /// The schedule fired.
    Schedule,
    /// A watched Folder changed.
    WatchedFolder,
    /// The webhook was called.
    LocalWebhook,
    /// The user logged in or the machine woke.
    LoginOrWake,
    /// `concierge run` in a terminal.
    TerminalCommand,
}

/// How a Run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    /// Claude finished the Task's first turn.
    Completed,
    /// The turn ended in an error.
    Failed,
    /// The turn was cut short.
    Interrupted,
}

/// How a Run stands, as the daemon resolves it from the Run's outcome and
/// what its Task is doing, so every client says the same thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    /// The Run hasn't ended and its Task is working or between turns.
    Running,
    /// The Run hasn't ended and its Task waits for the user's approval.
    AwaitingApproval,
    /// The Run hasn't ended and its Task waits for the user to answer
    /// Claude's Questions.
    AwaitingAnswer,
    /// The Run ended: Claude finished the Task's first turn.
    Completed,
    /// The Run ended in an error.
    Failed,
    /// The Run was cut short.
    Interrupted,
}

impl RunState {
    /// What clients call it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::AwaitingApproval => "Awaiting approval",
            Self::AwaitingAnswer => "Awaiting answer",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
            Self::Interrupted => "Interrupted",
        }
    }

    /// How a Run with `outcome` stands while its Task is `status`. An ended
    /// Run says how it ended; one that hasn't failed if its Task did. A Run
    /// whose Task was deleted before it ended can't still be running, so it
    /// counts as interrupted.
    #[must_use]
    pub const fn resolve(
        outcome: Option<RunOutcome>,
        status: &TaskStatus,
        task_deleted: bool,
    ) -> Self {
        match (outcome, status) {
            (None, _) if task_deleted => Self::Interrupted,
            (Some(RunOutcome::Completed), _) => Self::Completed,
            (Some(RunOutcome::Failed), _) | (None, TaskStatus::Failed { .. }) => Self::Failed,
            (Some(RunOutcome::Interrupted), _) => Self::Interrupted,
            (None, TaskStatus::AwaitingApproval) => Self::AwaitingApproval,
            (None, TaskStatus::AwaitingAnswer) => Self::AwaitingAnswer,
            (None, TaskStatus::Working | TaskStatus::Idle | TaskStatus::Elsewhere { .. }) => {
                Self::Running
            }
        }
    }
}

/// A Run as an Automation's history lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunInfo {
    /// The Run.
    #[serde(with = "wire::id")]
    pub id: RunId,
    /// The Automation that started it. It may be deleted since.
    #[serde(with = "wire::id")]
    pub automation: AutomationId,
    /// The Task the Run is: `concierge attach` follows it.
    #[serde(with = "wire::id")]
    pub task: TaskId,
    /// Why it started.
    pub cause: RunCause,
    /// When it started, in milliseconds since the Unix epoch.
    pub started: u64,
    /// The Task's title, once it has one. `None` once the Task is deleted.
    pub title: Option<String>,
    /// Whether the Task was deleted. The Run stays in history without its
    /// conversation, and `task` opens nothing.
    #[serde(default)]
    pub task_deleted: bool,
    /// What the Task is doing now.
    pub status: TaskStatus,
    /// How the Run ended, or `None` while it hasn't.
    pub outcome: Option<RunOutcome>,
    /// How the Run stands, resolved from `outcome` and `status`. Clients
    /// show this rather than working it out again.
    pub state: RunState,
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const AUTOMATION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";
    const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";
    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
    const RUN: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";

    fn round_trip<T>(value: &T) -> Value
    where
        T: Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_value(value).unwrap();
        let back: T = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(&back, value);
        json
    }

    fn spec(trigger: TriggerSpec) -> AutomationSpec {
        AutomationSpec {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            project: None,
            folders: vec!["/home/ada/Receipts".into()],
            read_only: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: vec![Grant::BrowserControl],
            approval_mode: ApprovalMode::Auto,
            trigger,
            machines: None,
        }
    }

    #[test]
    fn a_spec_is_written_with_words_for_its_domain_values() {
        let json = round_trip(&spec(TriggerSpec::Schedule {
            cron: "0 9 * * MON".to_owned(),
        }));

        assert_eq!(
            json,
            json!({
                "name": "Receipts",
                "prompt": "Sort the new receipts",
                "project": null,
                "folders": ["/home/ada/Receipts"],
                "access": "folder_access",
                "grants": ["browser_control"],
                "approval_mode": "auto",
                "trigger": {"type": "schedule", "cron": "0 9 * * MON"},
            })
        );
    }

    #[test]
    fn a_spec_without_project_folders_or_grants_gets_none() {
        let spec: AutomationSpec = serde_json::from_value(json!({
            "name": "Hello",
            "prompt": "Say hello",
            "access": "sandboxed",
            "approval_mode": "ask",
            "trigger": {"type": "terminal_command"},
        }))
        .unwrap();

        assert_eq!(spec.project, None);
        assert_eq!(spec.folders, Vec::<PathBuf>::new());
        assert_eq!(spec.grants, Vec::<Grant>::new());
        assert_eq!(spec.trigger, TriggerSpec::TerminalCommand);
    }

    #[test]
    fn every_trigger_survives_the_wire() {
        let triggers = [
            TriggerSpec::Schedule {
                cron: "*/5 * * * *".to_owned(),
            },
            TriggerSpec::WatchedFolder {
                path: "/home/ada/Inbox".into(),
            },
            TriggerSpec::LocalWebhook,
            TriggerSpec::LoginOrWake,
            TriggerSpec::TerminalCommand,
        ];
        for trigger in triggers {
            round_trip(&trigger);
        }
        assert_eq!(
            round_trip(&TriggerSpec::LoginOrWake),
            json!({"type": "login_or_wake"})
        );
    }

    #[test]
    fn grants_are_written_as_words() {
        let mut all = spec(TriggerSpec::LocalWebhook);
        all.grants = Grant::ALL.to_vec();

        assert_eq!(
            round_trip(&all)["grants"],
            json!(["browser_control", "computer_use"])
        );
    }

    #[test]
    fn an_info_flattens_its_spec_beside_its_own_fields() {
        let info = AutomationInfo {
            id: AUTOMATION.parse().unwrap(),
            slug: "receipts".to_owned(),
            spec: spec(TriggerSpec::LocalWebhook),
            machine_names: Vec::new(),
            runs_here: true,
            enabled: true,
            armed: true,
            problem: None,
            next_run: None,
            last_run: Some(1_700_000_000_000),
            webhook: Some(WebhookInfo {
                url: format!("http://127.0.0.1:47831/hooks/{AUTOMATION}"),
                secret: "s".repeat(64),
            }),
            account: AccountChoice::ThisMachineOnly,
        };

        let json = round_trip(&info);

        assert_eq!(json["id"], json!(AUTOMATION));
        assert_eq!(json["slug"], json!("receipts"));
        assert_eq!(json["name"], json!("Receipts"));
        assert_eq!(json["runs_here"], json!(true));
        assert_eq!(json["last_run"], json!(1_700_000_000_000_u64));
        assert_eq!(
            json["webhook"]["url"],
            json!(format!("http://127.0.0.1:47831/hooks/{AUTOMATION}"))
        );
    }

    #[test]
    fn an_info_names_its_run_machines_beside_their_ids() {
        let mut picked = spec(TriggerSpec::TerminalCommand);
        picked.machines = Some(RunMachinesSpec::Only {
            machines: vec![MACHINE.parse().unwrap()],
        });
        let info = AutomationInfo {
            id: AUTOMATION.parse().unwrap(),
            slug: "receipts".to_owned(),
            spec: picked,
            machine_names: vec!["laptop".to_owned()],
            runs_here: false,
            enabled: true,
            armed: false,
            problem: None,
            next_run: None,
            last_run: None,
            webhook: None,
            account: AccountChoice::ThisMachineOnly,
        };

        let json = round_trip(&info);

        assert_eq!(
            json["machines"],
            json!({"type": "only", "machines": [MACHINE]})
        );
        assert_eq!(json["machine_names"], json!(["laptop"]));
    }

    #[test]
    fn a_spec_without_run_machines_leaves_them_to_the_daemon() {
        let json = round_trip(&spec(TriggerSpec::LoginOrWake));

        assert!(json.get("machines").is_none(), "{json}");
        let every = round_trip(&RunMachinesSpec::Every);
        assert_eq!(every, json!({"type": "every"}));
    }

    #[test]
    fn run_machines_cross_to_the_domain_and_back() {
        let machine: MachineId = MACHINE.parse().unwrap();
        for spec in [
            RunMachinesSpec::Every,
            RunMachinesSpec::Only {
                machines: vec![machine],
            },
        ] {
            let machines = spec.to_run_machines().unwrap();

            assert_eq!(RunMachinesSpec::of(&machines), spec);
        }
        let none = RunMachinesSpec::Only {
            machines: Vec::new(),
        };
        assert!(none.to_run_machines().is_err());
    }

    #[test]
    fn a_webhook_secret_stays_out_of_debug_output() {
        let webhook = WebhookInfo {
            url: "http://127.0.0.1:47831/hooks/x".to_owned(),
            secret: "very-secret-value".to_owned(),
        };

        assert!(!format!("{webhook:?}").contains("very-secret-value"));
    }

    #[test]
    fn a_run_names_its_cause_and_outcome_in_words() {
        let run = RunInfo {
            id: RUN.parse().unwrap(),
            automation: AUTOMATION.parse().unwrap(),
            task: TASK.parse().unwrap(),
            cause: RunCause::LoginOrWake,
            started: 5,
            title: Some("Sort the new receipts".to_owned()),
            task_deleted: false,
            status: TaskStatus::Idle,
            outcome: Some(RunOutcome::Interrupted),
            state: RunState::Interrupted,
        };

        let json = round_trip(&run);

        assert_eq!(json["cause"], json!("login_or_wake"));
        assert_eq!(json["outcome"], json!("interrupted"));
        assert_eq!(json["state"], json!("interrupted"));
        assert_eq!(json["status"], json!({"state": "idle"}));
        assert_eq!(json["task"], json!(TASK));
        assert_eq!(json["task_deleted"], json!(false));
        assert_eq!(round_trip(&RunCause::RunNow), json!("run_now"));
    }

    #[test]
    fn a_run_from_an_older_daemon_has_a_task_that_is_not_deleted() {
        let run: RunInfo = serde_json::from_value(json!({
            "id": RUN,
            "automation": AUTOMATION,
            "task": TASK,
            "cause": "run_now",
            "started": 5,
            "title": null,
            "status": {"state": "idle"},
            "outcome": null,
            "state": "running",
        }))
        .unwrap();

        assert!(!run.task_deleted);
    }

    #[test]
    fn a_run_stands_by_its_outcome_and_until_it_has_one_by_its_task() {
        let failed = TaskStatus::Failed {
            message: "boom".to_owned(),
        };
        let cases = [
            (
                Some(RunOutcome::Completed),
                TaskStatus::Working,
                RunState::Completed,
            ),
            (Some(RunOutcome::Failed), TaskStatus::Idle, RunState::Failed),
            (
                Some(RunOutcome::Interrupted),
                TaskStatus::Idle,
                RunState::Interrupted,
            ),
            (None, TaskStatus::Working, RunState::Running),
            (None, TaskStatus::Idle, RunState::Running),
            (
                None,
                TaskStatus::AwaitingApproval,
                RunState::AwaitingApproval,
            ),
            (None, TaskStatus::AwaitingAnswer, RunState::AwaitingAnswer),
            (None, failed, RunState::Failed),
        ];
        for (outcome, status, state) in cases {
            assert_eq!(
                RunState::resolve(outcome, &status, false),
                state,
                "{outcome:?} {status:?}"
            );
        }
        assert_eq!(RunState::AwaitingApproval.label(), "Awaiting approval");
        assert_eq!(RunState::AwaitingAnswer.label(), "Awaiting answer");
    }

    #[test]
    fn a_run_whose_task_was_deleted_before_it_ended_is_interrupted() {
        for status in [TaskStatus::Idle, TaskStatus::Working] {
            assert_eq!(
                RunState::resolve(None, &status, true),
                RunState::Interrupted
            );
        }
        assert_eq!(
            RunState::resolve(Some(RunOutcome::Completed), &TaskStatus::Idle, true),
            RunState::Completed
        );
    }
}
