//! The Automations the sidebar lists, the form the editor fills in, and the
//! Run history under it. Plain data: the editor's state and the views are
//! in `state` and `ui`.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

use concierge_client::{
    AutomationInfo, AutomationSpec, RunCause, RunInfo, RunOutcome, TaskStatus, TriggerSpec,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId, Grant, ProjectId, TaskId};

use crate::model::tasks::TaskList;

/// What a new Automation starts with: its Folders reachable, nothing beyond.
const NEW_ACCESS_LEVEL: AccessLevel = AccessLevel::FolderAccess;

/// What a new Automation starts with. Ask, as a new Task does.
const NEW_APPROVAL_MODE: ApprovalMode = ApprovalMode::Ask;

/// What the Run history says for a Run with no title yet.
const UNTITLED_RUN: &str = "Untitled";

const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;

/// The kinds of Trigger, without the settings each one carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TriggerKind {
    Schedule,
    WatchedFolder,
    LocalWebhook,
    LoginOrWake,
    TerminalCommand,
}

impl TriggerKind {
    /// Every kind, in the order the editor offers them.
    pub(crate) const ALL: [Self; 5] = [
        Self::Schedule,
        Self::WatchedFolder,
        Self::LocalWebhook,
        Self::LoginOrWake,
        Self::TerminalCommand,
    ];

    /// The kind `spec` is.
    pub(crate) const fn of(spec: &TriggerSpec) -> Self {
        match spec {
            TriggerSpec::Schedule { .. } => Self::Schedule,
            TriggerSpec::WatchedFolder { .. } => Self::WatchedFolder,
            TriggerSpec::LocalWebhook => Self::LocalWebhook,
            TriggerSpec::LoginOrWake => Self::LoginOrWake,
            TriggerSpec::TerminalCommand => Self::TerminalCommand,
        }
    }

    /// What the editor and the Run history call it.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Schedule => "Schedule",
            Self::WatchedFolder => "Watched Folder",
            Self::LocalWebhook => "Local webhook",
            Self::LoginOrWake => "Login or wake",
            Self::TerminalCommand => "Terminal command",
        }
    }
}

impl fmt::Display for TriggerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// What the Run history calls the reason a Run started.
pub(crate) const fn cause_label(cause: RunCause) -> &'static str {
    match cause {
        RunCause::RunNow => "Run now",
        RunCause::Schedule => TriggerKind::Schedule.label(),
        RunCause::WatchedFolder => TriggerKind::WatchedFolder.label(),
        RunCause::LocalWebhook => TriggerKind::LocalWebhook.label(),
        RunCause::LoginOrWake => TriggerKind::LoginOrWake.label(),
        RunCause::TerminalCommand => TriggerKind::TerminalCommand.label(),
    }
}

/// Why a draft can't be saved yet. The daemon checks the same things and
/// more; these are the ones the editor can say before asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DraftError {
    BlankName,
    BlankPrompt,
    BlankSchedule,
    NoWatchedFolder,
    RelativeWatchedFolder,
    GrantNeedsHigherAccess { grant: Grant, minimum: AccessLevel },
}

impl fmt::Display for DraftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlankName => f.write_str("Give the Automation a name."),
            Self::BlankPrompt => f.write_str("Write what Claude should do on each Run."),
            Self::BlankSchedule => {
                f.write_str("Enter a schedule, such as 0 9 * * MON for Mondays at 9:00.")
            }
            Self::NoWatchedFolder => f.write_str("Choose the Folder to watch."),
            Self::RelativeWatchedFolder => {
                f.write_str("The watched Folder needs a full path, starting with /.")
            }
            Self::GrantNeedsHigherAccess { grant, minimum } => {
                write!(
                    f,
                    "{grant} needs {minimum} or higher. Raise the Access level."
                )
            }
        }
    }
}

/// Everything the editor's form holds. It becomes an [`AutomationSpec`]
/// once [`AutomationDraft::to_spec`] accepts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AutomationDraft {
    pub(crate) name: String,
    pub(crate) prompt: String,
    pub(crate) project: Option<ProjectId>,
    pub(crate) folders: Vec<PathBuf>,
    pub(crate) access: AccessLevel,
    pub(crate) approval_mode: ApprovalMode,
    /// Kept as the daemon has them: the editor can't switch Grants yet.
    pub(crate) grants: Vec<Grant>,
    pub(crate) trigger: TriggerKind,
    /// The schedule, kept while another kind is chosen so switching back
    /// loses nothing.
    pub(crate) schedule: String,
    /// The watched Folder, kept the same way.
    pub(crate) watched: Option<PathBuf>,
}

impl Default for AutomationDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            prompt: String::new(),
            project: None,
            folders: Vec::new(),
            access: NEW_ACCESS_LEVEL,
            approval_mode: NEW_APPROVAL_MODE,
            grants: Vec::new(),
            trigger: TriggerKind::Schedule,
            schedule: String::new(),
            watched: None,
        }
    }
}

impl AutomationDraft {
    /// The form for `info`, as the daemon has it.
    pub(crate) fn from_info(info: &AutomationInfo) -> Self {
        let spec = &info.spec;
        let (schedule, watched) = match &spec.trigger {
            TriggerSpec::Schedule { cron } => (cron.clone(), None),
            TriggerSpec::WatchedFolder { path } => (String::new(), Some(path.clone())),
            TriggerSpec::LocalWebhook | TriggerSpec::LoginOrWake | TriggerSpec::TerminalCommand => {
                (String::new(), None)
            }
        };
        Self {
            name: spec.name.clone(),
            prompt: spec.prompt.clone(),
            project: spec.project,
            folders: spec.folders.clone(),
            access: spec.access,
            approval_mode: spec.approval_mode,
            grants: spec.grants.clone(),
            trigger: TriggerKind::of(&spec.trigger),
            schedule,
            watched,
        }
    }

    /// What to send the daemon, or what is missing.
    ///
    /// # Errors
    ///
    /// A [`DraftError`] for the first thing the form lacks.
    pub(crate) fn to_spec(&self) -> Result<AutomationSpec, DraftError> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(DraftError::BlankName);
        }
        if self.prompt.trim().is_empty() {
            return Err(DraftError::BlankPrompt);
        }
        if let Some(grant) = self
            .grants
            .iter()
            .find(|grant| !self.access.permits(**grant))
        {
            return Err(DraftError::GrantNeedsHigherAccess {
                grant: *grant,
                minimum: grant.minimum_access_level(),
            });
        }
        Ok(AutomationSpec {
            name: name.to_owned(),
            prompt: self.prompt.clone(),
            project: self.project,
            folders: self.folders.clone(),
            access: self.access,
            grants: self.grants.clone(),
            approval_mode: self.approval_mode,
            trigger: self.trigger_spec()?,
        })
    }

    fn trigger_spec(&self) -> Result<TriggerSpec, DraftError> {
        Ok(match self.trigger {
            TriggerKind::Schedule => {
                let cron = self.schedule.trim();
                if cron.is_empty() {
                    return Err(DraftError::BlankSchedule);
                }
                TriggerSpec::Schedule {
                    cron: cron.to_owned(),
                }
            }
            TriggerKind::WatchedFolder => match &self.watched {
                None => return Err(DraftError::NoWatchedFolder),
                Some(path) if !path.is_absolute() => {
                    return Err(DraftError::RelativeWatchedFolder);
                }
                Some(path) => TriggerSpec::WatchedFolder { path: path.clone() },
            },
            TriggerKind::LocalWebhook => TriggerSpec::LocalWebhook,
            TriggerKind::LoginOrWake => TriggerSpec::LoginOrWake,
            TriggerKind::TerminalCommand => TriggerSpec::TerminalCommand,
        })
    }

    /// Adds `folder` unless the draft has it.
    pub(crate) fn add_folder(&mut self, folder: PathBuf) {
        if !self.folders.contains(&folder) {
            self.folders.push(folder);
        }
    }

    /// Drops `folder`.
    pub(crate) fn remove_folder(&mut self, folder: &Path) {
        self.folders.retain(|known| known != folder);
    }
}

/// Every Automation the daemon reported, by name, and the Runs read for
/// each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AutomationList {
    automations: Vec<AutomationInfo>,
    runs: HashMap<AutomationId, Vec<RunInfo>>,
}

impl AutomationList {
    /// Replaces the list with what the daemon answered. The Runs of an
    /// Automation that is still there stay until they are read again.
    pub(crate) fn reset(&mut self, automations: Vec<AutomationInfo>) {
        self.automations = automations;
        self.sort();
        let known = &self.automations;
        self.runs
            .retain(|id, _| known.iter().any(|automation| automation.id == *id));
    }

    /// Takes in an Automation that was made or changed.
    pub(crate) fn changed(&mut self, automation: AutomationInfo) {
        match self
            .automations
            .iter_mut()
            .find(|known| known.id == automation.id)
        {
            Some(known) => *known = automation,
            None => self.automations.push(automation),
        }
        self.sort();
    }

    /// Forgets a deleted Automation and its Runs.
    pub(crate) fn removed(&mut self, id: AutomationId) {
        self.automations.retain(|automation| automation.id != id);
        self.runs.remove(&id);
    }

    /// Every Automation, by name.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &AutomationInfo> {
        self.automations.iter()
    }

    /// The Automation with `id`.
    pub(crate) fn get(&self, id: AutomationId) -> Option<&AutomationInfo> {
        self.automations
            .iter()
            .find(|automation| automation.id == id)
    }

    /// Keeps the Runs read for `id`, newest first. Ignored when the
    /// Automation is gone.
    pub(crate) fn set_runs(&mut self, id: AutomationId, runs: Vec<RunInfo>) {
        if self.get(id).is_some() {
            self.runs.insert(id, runs);
        }
    }

    /// The Runs last read for `id`, newest first.
    pub(crate) fn runs(&self, id: AutomationId) -> &[RunInfo] {
        self.runs.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Whether the Runs of `id` were read at all.
    pub(crate) fn has_runs(&self, id: AutomationId) -> bool {
        self.runs.contains_key(&id)
    }

    fn sort(&mut self) {
        self.automations.sort_by(|a, b| {
            a.spec
                .name
                .to_lowercase()
                .cmp(&b.spec.name.to_lowercase())
                .then(a.id.to_string().cmp(&b.id.to_string()))
        });
    }
}

/// The second line of an Automation's sidebar row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Summary {
    pub(crate) text: String,
    /// The text is something wrong the user can act on.
    pub(crate) problem: bool,
}

/// What the sidebar says under an Automation's name: its problem, else when
/// it runs next, else what starts it.
pub(crate) fn summary(info: &AutomationInfo, now: u64) -> Summary {
    if let Some(problem) = info.problem.as_deref().filter(|text| !text.is_empty()) {
        return Summary {
            text: problem.to_owned(),
            problem: true,
        };
    }
    let text = match (&info.spec.trigger, info.next_run) {
        (TriggerSpec::Schedule { .. }, Some(next)) => format!("Next run {}", relative(next, now)),
        (TriggerSpec::WatchedFolder { path }, _) => format!("Watching {}", file_name(path)),
        (trigger, _) => TriggerKind::of(trigger).label().to_owned(),
    };
    Summary {
        text,
        problem: false,
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// `at` as a person says it next to `now`: "in 5 min", "2 h ago". Both are
/// milliseconds since the Unix epoch.
pub(crate) fn relative(at: u64, now: u64) -> String {
    let (distance, later) = if at >= now {
        (at - now, true)
    } else {
        (now - at, false)
    };
    let span = if distance < MINUTE_MS {
        return if later {
            "in under a minute".to_owned()
        } else {
            "just now".to_owned()
        };
    } else if distance < HOUR_MS {
        format!("{} min", distance / MINUTE_MS)
    } else if distance < DAY_MS {
        format!("{} h", distance / HOUR_MS)
    } else {
        format!("{} d", distance / DAY_MS)
    };
    if later {
        format!("in {span}")
    } else {
        format!("{span} ago")
    }
}

/// How a Run is going, for the colour of its mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    Neutral,
    Working,
    Attention,
    Good,
    Bad,
}

/// A Run's row in the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunRow {
    /// The Task the Run is, opened by clicking the row.
    pub(crate) task: TaskId,
    pub(crate) title: String,
    pub(crate) started: String,
    pub(crate) cause: &'static str,
    pub(crate) state: &'static str,
    pub(crate) tone: Tone,
}

/// The Run history rows, newest first as the daemon listed them. A Run that
/// hasn't ended shows what its Task is doing now, which the Task list knows
/// before the next read of the history does.
pub(crate) fn run_rows(runs: &[RunInfo], tasks: &TaskList, now: u64) -> Vec<RunRow> {
    runs.iter()
        .map(|run| {
            let live = tasks.get(run.task);
            let status = live.map_or(&run.status, |task| &task.status);
            let (state, tone) = run_state(run.outcome, status);
            let title = live
                .and_then(|task| task.title.as_deref())
                .or(run.title.as_deref())
                .unwrap_or(UNTITLED_RUN)
                .to_owned();
            RunRow {
                task: run.task,
                title,
                started: relative(run.started, now),
                cause: cause_label(run.cause),
                state,
                tone,
            }
        })
        .collect()
}

const fn run_state(outcome: Option<RunOutcome>, status: &TaskStatus) -> (&'static str, Tone) {
    match (outcome, status) {
        (Some(RunOutcome::Completed), _) => ("Completed", Tone::Good),
        (Some(RunOutcome::Failed), _) | (None, TaskStatus::Failed { .. }) => ("Failed", Tone::Bad),
        (Some(RunOutcome::Interrupted), _) => ("Interrupted", Tone::Neutral),
        (None, TaskStatus::Working) => ("Running", Tone::Working),
        (None, TaskStatus::AwaitingApproval) => ("Needs you", Tone::Attention),
        (None, TaskStatus::Idle) => ("Waiting", Tone::Neutral),
    }
}

/// The command that starts a Run of the Automation called `name` from a
/// terminal, with the name quoted for a shell when it needs it.
pub(crate) fn terminal_command(name: &str) -> String {
    let name = name.trim();
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if plain {
        format!("concierge run {name}")
    } else {
        format!("concierge run '{}'", name.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{RunInfo, TaskInfo, WebhookInfo};
    use concierge_core::MachineId;

    use super::*;

    fn automation_id(n: u8) -> AutomationId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000002{n:02}")
            .parse()
            .unwrap()
    }

    fn task_id(n: u8) -> TaskId {
        format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
            .parse()
            .unwrap()
    }

    fn info(n: u8, name: &str, trigger: TriggerSpec) -> AutomationInfo {
        AutomationInfo {
            id: automation_id(n),
            spec: AutomationSpec {
                name: name.to_owned(),
                prompt: "Sort the new receipts".to_owned(),
                project: None,
                folders: vec!["/home/me/Receipts".into()],
                access: AccessLevel::FolderAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Auto,
                trigger,
            },
            home_machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa"
                .parse::<MachineId>()
                .unwrap(),
            armed: true,
            problem: None,
            next_run: None,
            last_run: None,
            webhook: None,
        }
    }

    fn schedule(cron: &str) -> TriggerSpec {
        TriggerSpec::Schedule {
            cron: cron.to_owned(),
        }
    }

    fn run(n: u8, task: u8, started: u64, outcome: Option<RunOutcome>) -> RunInfo {
        RunInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000003{n:02}")
                .parse()
                .unwrap(),
            automation: automation_id(1),
            task: task_id(task),
            cause: RunCause::Schedule,
            started,
            title: Some(format!("Run {n}")),
            status: TaskStatus::Idle,
            outcome,
        }
    }

    fn filled() -> AutomationDraft {
        AutomationDraft {
            name: "Receipts".to_owned(),
            prompt: "Sort the new receipts".to_owned(),
            schedule: "0 9 * * MON".to_owned(),
            ..AutomationDraft::default()
        }
    }

    #[test]
    fn a_new_draft_starts_with_the_safest_settings_that_reach_folders() {
        let draft = AutomationDraft::default();

        assert_eq!(draft.access, AccessLevel::FolderAccess);
        assert_eq!(draft.approval_mode, ApprovalMode::Ask);
        assert_eq!(draft.trigger, TriggerKind::Schedule);
        assert_eq!(draft.grants, Vec::<Grant>::new());
    }

    #[test]
    fn a_draft_needs_a_name_and_a_prompt() {
        let blank_name = AutomationDraft {
            name: "  ".to_owned(),
            ..filled()
        };
        let blank_prompt = AutomationDraft {
            prompt: "\n ".to_owned(),
            ..filled()
        };

        assert_eq!(blank_name.to_spec(), Err(DraftError::BlankName));
        assert_eq!(blank_prompt.to_spec(), Err(DraftError::BlankPrompt));
    }

    #[test]
    fn a_schedule_needs_an_expression_and_is_trimmed() {
        let blank = AutomationDraft {
            schedule: "   ".to_owned(),
            ..filled()
        };
        let padded = AutomationDraft {
            name: " Receipts ".to_owned(),
            schedule: " 0 9 * * MON ".to_owned(),
            ..filled()
        };

        assert_eq!(blank.to_spec(), Err(DraftError::BlankSchedule));
        let spec = padded.to_spec().unwrap();
        assert_eq!(spec.name, "Receipts");
        assert_eq!(spec.trigger, schedule("0 9 * * MON"));
    }

    #[test]
    fn a_watched_folder_needs_an_absolute_path() {
        let none = AutomationDraft {
            trigger: TriggerKind::WatchedFolder,
            ..filled()
        };
        let relative = AutomationDraft {
            watched: Some("Inbox".into()),
            ..none.clone()
        };
        let absolute = AutomationDraft {
            watched: Some("/home/me/Inbox".into()),
            ..none.clone()
        };

        assert_eq!(none.to_spec(), Err(DraftError::NoWatchedFolder));
        assert_eq!(relative.to_spec(), Err(DraftError::RelativeWatchedFolder));
        assert_eq!(
            absolute.to_spec().unwrap().trigger,
            TriggerSpec::WatchedFolder {
                path: "/home/me/Inbox".into()
            }
        );
    }

    #[test]
    fn triggers_without_settings_ignore_what_the_other_kinds_hold() {
        for (kind, spec) in [
            (TriggerKind::LocalWebhook, TriggerSpec::LocalWebhook),
            (TriggerKind::LoginOrWake, TriggerSpec::LoginOrWake),
            (TriggerKind::TerminalCommand, TriggerSpec::TerminalCommand),
        ] {
            let draft = AutomationDraft {
                trigger: kind,
                watched: Some("Inbox".into()),
                schedule: String::new(),
                ..filled()
            };

            assert_eq!(draft.to_spec().unwrap().trigger, spec);
        }
    }

    #[test]
    fn a_grant_below_its_access_level_is_caught_before_asking_the_daemon() {
        let draft = AutomationDraft {
            access: AccessLevel::Sandboxed,
            grants: vec![Grant::BrowserControl],
            ..filled()
        };

        let error = draft.to_spec().unwrap_err();

        assert_eq!(
            error,
            DraftError::GrantNeedsHigherAccess {
                grant: Grant::BrowserControl,
                minimum: AccessLevel::FolderAccess
            }
        );
        assert_eq!(
            error.to_string(),
            "Browser control needs Folder access or higher. Raise the Access level."
        );
    }

    #[test]
    fn every_kind_of_automation_round_trips_through_a_draft() {
        let triggers = [
            schedule("*/5 * * * *"),
            TriggerSpec::WatchedFolder {
                path: "/home/me/Inbox".into(),
            },
            TriggerSpec::LocalWebhook,
            TriggerSpec::LoginOrWake,
            TriggerSpec::TerminalCommand,
        ];
        for trigger in triggers {
            let mut automation = info(1, "Receipts", trigger);
            automation.spec.project = Some(
                "0190f0e2-6c1e-7b1a-9f00-000000000101"
                    .parse::<ProjectId>()
                    .unwrap(),
            );
            automation.spec.grants = vec![Grant::BrowserControl];

            let draft = AutomationDraft::from_info(&automation);

            assert_eq!(draft.to_spec(), Ok(automation.spec));
        }
    }

    #[test]
    fn a_folder_is_added_once_and_removed_by_path() {
        let mut draft = filled();

        draft.add_folder("/home/me/Receipts".into());
        draft.add_folder("/home/me/Taxes".into());
        draft.add_folder("/home/me/Taxes".into());
        draft.remove_folder(Path::new("/home/me/Receipts"));

        assert_eq!(draft.folders, [PathBuf::from("/home/me/Taxes")]);
    }

    #[test]
    fn the_list_keeps_automations_by_name_and_drops_the_runs_of_a_deleted_one() {
        let mut list = AutomationList::default();
        list.reset(vec![
            info(2, "weekly report", TriggerSpec::LoginOrWake),
            info(1, "Receipts", schedule("0 9 * * *")),
        ]);
        list.set_runs(automation_id(1), vec![run(1, 1, 5, None)]);
        list.set_runs(automation_id(9), vec![run(2, 2, 5, None)]);

        let names = |list: &AutomationList| -> Vec<String> {
            list.iter().map(|a| a.spec.name.clone()).collect()
        };
        assert_eq!(names(&list), ["Receipts", "weekly report"]);
        assert!(!list.has_runs(automation_id(9)));

        list.changed(info(3, "Archive", TriggerSpec::TerminalCommand));
        assert_eq!(names(&list), ["Archive", "Receipts", "weekly report"]);

        list.removed(automation_id(1));
        assert_eq!(list.runs(automation_id(1)), &[]);
        assert!(list.get(automation_id(1)).is_none());
    }

    #[test]
    fn a_reset_keeps_the_runs_of_an_automation_that_is_still_there() {
        let mut list = AutomationList::default();
        list.reset(vec![info(1, "Receipts", schedule("0 9 * * *"))]);
        list.set_runs(automation_id(1), vec![run(1, 1, 5, None)]);

        list.reset(vec![info(1, "Receipts", schedule("0 9 * * *"))]);

        assert_eq!(list.runs(automation_id(1)).len(), 1);
    }

    #[test]
    fn time_reads_as_a_person_says_it() {
        let now = 10 * DAY_MS;
        assert_eq!(relative(now + 20_000, now), "in under a minute");
        assert_eq!(relative(now - 20_000, now), "just now");
        assert_eq!(relative(now + 5 * MINUTE_MS, now), "in 5 min");
        assert_eq!(relative(now - 90 * MINUTE_MS, now), "1 h ago");
        assert_eq!(relative(now + 30 * HOUR_MS, now), "in 1 d");
        assert_eq!(relative(now - 3 * DAY_MS, now), "3 d ago");
    }

    #[test]
    fn a_row_says_the_problem_before_anything_else() {
        let now = 1_000_000;
        let mut receipts = info(1, "Receipts", schedule("0 9 * * *"));
        receipts.next_run = Some(now + 5 * MINUTE_MS);
        assert_eq!(summary(&receipts, now).text, "Next run in 5 min");

        receipts.problem = Some("The schedule has no next run.".to_owned());
        assert_eq!(
            summary(&receipts, now),
            Summary {
                text: "The schedule has no next run.".to_owned(),
                problem: true
            }
        );

        let inbox = info(
            2,
            "Inbox",
            TriggerSpec::WatchedFolder {
                path: "/home/me/Inbox".into(),
            },
        );
        assert_eq!(summary(&inbox, now).text, "Watching Inbox");
        let hook = info(3, "Hook", TriggerSpec::LocalWebhook);
        assert_eq!(summary(&hook, now).text, "Local webhook");
    }

    #[test]
    fn a_run_ends_in_its_outcome_and_until_then_shows_what_its_task_does() {
        let mut tasks = TaskList::default();
        tasks.reset(vec![TaskInfo {
            title: Some("Live title".to_owned()),
            status: TaskStatus::Working,
            ..task_info(2)
        }]);
        let runs = [
            run(1, 1, 100, Some(RunOutcome::Completed)),
            run(2, 2, 200, None),
            run(3, 3, 300, Some(RunOutcome::Failed)),
        ];

        let rows = run_rows(&runs, &tasks, 100 + 3 * HOUR_MS);

        assert_eq!(
            rows.iter().map(|r| (r.state, r.tone)).collect::<Vec<_>>(),
            [
                ("Completed", Tone::Good),
                ("Running", Tone::Working),
                ("Failed", Tone::Bad)
            ]
        );
        assert_eq!(rows[0].task, task_id(1));
        assert_eq!(rows[0].started, "3 h ago");
        assert_eq!(rows[0].cause, "Schedule");
        assert_eq!(rows[1].title, "Live title");
        assert_eq!(rows[2].title, "Run 3");
    }

    #[test]
    fn a_run_started_by_hand_says_so() {
        assert_eq!(cause_label(RunCause::RunNow), "Run now");
        assert_eq!(cause_label(RunCause::LocalWebhook), "Local webhook");
    }

    #[test]
    fn the_terminal_command_quotes_a_name_a_shell_would_split() {
        assert_eq!(terminal_command("receipts"), "concierge run receipts");
        assert_eq!(
            terminal_command("Daily receipts"),
            "concierge run 'Daily receipts'"
        );
        assert_eq!(terminal_command("Ada's"), r"concierge run 'Ada'\''s'");
        assert_eq!(terminal_command(""), "concierge run ''");
    }

    #[test]
    fn a_webhook_secret_stays_out_of_the_debug_form_of_a_listed_automation() {
        let mut hook = info(1, "Hook", TriggerSpec::LocalWebhook);
        hook.webhook = Some(WebhookInfo {
            url: "http://127.0.0.1:1/hooks/x".to_owned(),
            secret: "very-secret-value".to_owned(),
        });
        let mut list = AutomationList::default();

        list.reset(vec![hook]);

        assert!(!format!("{list:?}").contains("very-secret-value"));
    }

    fn task_info(n: u8) -> TaskInfo {
        TaskInfo {
            id: task_id(n),
            title: None,
            archived: false,
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
        }
    }
}
