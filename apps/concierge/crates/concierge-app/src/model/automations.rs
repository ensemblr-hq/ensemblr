//! The Automations the sidebar lists, the form the editor fills in, and the
//! Run history under it. Plain data: the editor's state and the views are
//! in `state` and `ui`.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use concierge_client::{
    AutomationInfo, AutomationSpec, RunCause, RunInfo, RunMachinesSpec, RunState, TriggerSpec,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, FolderMode, Grant, InvalidSchedule,
    NEW_AUTOMATION_ACCESS_LEVEL, ProjectId, Schedule, Slug, TaskId, marked_paths,
};

use crate::model::tasks::TaskList;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;
use ensemblr_ui::parts::file_name;

pub(crate) mod form;
pub(crate) mod header;
pub(crate) mod machines;
pub(crate) mod prompt_file;
pub(crate) mod simple_schedule;
pub(crate) mod tabs;
pub(crate) mod words;

use form::Field;

/// What a new Automation starts with. Ask, as a new Task does.
const NEW_APPROVAL_MODE: ApprovalMode = ApprovalMode::Ask;

/// What the sidebar and the editor say for an Automation that is turned off.
pub(crate) const DISABLED: Msg = msg("automations-disabled");

/// What the Run history says for a Run with no title yet.
const UNTITLED_RUN: Msg = msg("automations-untitled-run");

/// What the Run history says for a Run whose Task was deleted.
pub(crate) const TASK_DELETED: Msg = msg("automations-task-deleted");

/// What the question before deleting an Automation says goes with it.
pub(crate) const DELETION_NOTE: Msg = msg("automations-deletion-note");

/// The question before deleting the Automation called `name`, from the
/// sidebar or its screen.
pub(crate) fn deletion_question(name: &str) -> String {
    tr_with("automations-deletion-question", &[("name", name.into())])
}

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
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Schedule => tr("automations-trigger-schedule"),
            Self::WatchedFolder => tr("automations-trigger-watched-folder"),
            Self::LocalWebhook => tr("automations-trigger-local-webhook"),
            Self::LoginOrWake => tr("automations-trigger-login-or-wake"),
            Self::TerminalCommand => tr("automations-trigger-terminal-command"),
        }
    }
}

impl fmt::Display for TriggerKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// What the Run history calls the reason a Run started.
pub(crate) fn cause_label(cause: RunCause) -> &'static str {
    match cause {
        RunCause::RunNow => tr("automations-cause-run-now"),
        RunCause::Schedule => TriggerKind::Schedule.label(),
        RunCause::WatchedFolder => TriggerKind::WatchedFolder.label(),
        RunCause::LocalWebhook => TriggerKind::LocalWebhook.label(),
        RunCause::LoginOrWake => TriggerKind::LoginOrWake.label(),
        RunCause::TerminalCommand => TriggerKind::TerminalCommand.label(),
    }
}

/// Why a draft can't be saved yet. The daemon checks these and more; these
/// are the ones the editor can say before asking, because the form itself
/// lacks them or, for a schedule, reads it as the daemon does. What the
/// daemon would refuse, such as a Grant above the Access level, is left to
/// the daemon, whose words the editor shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DraftError {
    BlankName,
    BlankPrompt,
    BlankSchedule,
    /// The schedule isn't one the daemon can read.
    BadSchedule(InvalidSchedule),
    NoWatchedFolder,
    RelativeWatchedFolder,
    /// Every Machine was switched off.
    NoMachines,
}

impl DraftError {
    /// The field the error is shown under.
    pub(crate) const fn field(&self) -> Field {
        match self {
            Self::BlankName => Field::Name,
            Self::BlankPrompt => Field::Prompt,
            Self::BlankSchedule | Self::BadSchedule(_) => Field::Schedule,
            Self::NoWatchedFolder | Self::RelativeWatchedFolder => Field::WatchedFolder,
            Self::NoMachines => Field::Machines,
        }
    }
}

/// Returns what the editor says about a schedule refused for `why`, in the
/// app's language. The parser's own reason for an expression it refuses is
/// English, so it is left out and stays in the error for diagnostics.
fn schedule_fault(why: &InvalidSchedule) -> String {
    let why = match why {
        InvalidSchedule::Blank => tr("automations-schedule-fault-blank").to_owned(),
        InvalidSchedule::FieldCount(count) => tr_with(
            "automations-schedule-fault-fields",
            &[("count", (*count).into())],
        ),
        InvalidSchedule::Unreadable(_) => {
            return tr("automations-header-bad-schedule").to_owned();
        }
    };
    tr_with("automations-error-bad-schedule", &[("why", why.into())])
}

impl fmt::Display for DraftError {
    /// Writes into `f` what the editor says under the field.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlankName => f.write_str(tr("automations-error-blank-name")),
            Self::BlankPrompt => f.write_str(tr("automations-error-blank-prompt")),
            Self::BlankSchedule => f.write_str(&tr_with(
                "automations-error-blank-schedule",
                &[("time", words::nine().into())],
            )),
            Self::BadSchedule(why) => f.write_str(&schedule_fault(why)),
            Self::NoWatchedFolder => f.write_str(tr("automations-error-no-watched-folder")),
            Self::RelativeWatchedFolder => {
                f.write_str(tr("automations-error-relative-watched-folder"))
            }
            Self::NoMachines => f.write_str(tr("automations-error-no-machines")),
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
    /// Those of `folders`, or of the Project's, each Run only reads
    /// (ADR 0093).
    pub(crate) read_only: Vec<PathBuf>,
    pub(crate) access: AccessLevel,
    pub(crate) approval_mode: ApprovalMode,
    /// Switched in the editor; the daemon refuses one the Access level
    /// doesn't permit when the draft is saved.
    pub(crate) grants: Vec<Grant>,
    pub(crate) trigger: TriggerKind,
    /// The schedule, kept while another kind is chosen so switching back
    /// loses nothing.
    pub(crate) schedule: String,
    /// The watched Folder, kept the same way.
    pub(crate) watched: Option<PathBuf>,
    /// Where its Runs happen. `None` until the form says, so a new
    /// Automation runs on this Machine alone (ADR 0092).
    pub(crate) machines: Option<RunMachinesSpec>,
}

impl Default for AutomationDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            prompt: String::new(),
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: NEW_AUTOMATION_ACCESS_LEVEL,
            approval_mode: NEW_APPROVAL_MODE,
            grants: Vec::new(),
            trigger: TriggerKind::Schedule,
            schedule: String::new(),
            watched: None,
            machines: None,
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
            read_only: spec.read_only.clone(),
            access: spec.access,
            approval_mode: spec.approval_mode,
            grants: spec.grants.clone(),
            trigger: TriggerKind::of(&spec.trigger),
            schedule,
            watched,
            machines: spec.machines.clone(),
        }
    }

    /// This form, with the change from `baseline` to `known` taken into
    /// every field the user left as `baseline` had it. A rename from the
    /// sidebar, or an edit from another client, reaches a form the user is
    /// editing without losing what they typed.
    pub(crate) fn rebased(&self, baseline: &Self, known: &Self) -> Self {
        fn pick<T: Clone + PartialEq>(draft: &T, baseline: &T, known: &T) -> T {
            if draft == baseline { known } else { draft }.clone()
        }
        Self {
            name: pick(&self.name, &baseline.name, &known.name),
            prompt: pick(&self.prompt, &baseline.prompt, &known.prompt),
            project: pick(&self.project, &baseline.project, &known.project),
            folders: pick(&self.folders, &baseline.folders, &known.folders),
            read_only: pick(&self.read_only, &baseline.read_only, &known.read_only),
            access: pick(&self.access, &baseline.access, &known.access),
            approval_mode: pick(
                &self.approval_mode,
                &baseline.approval_mode,
                &known.approval_mode,
            ),
            grants: pick(&self.grants, &baseline.grants, &known.grants),
            trigger: pick(&self.trigger, &baseline.trigger, &known.trigger),
            schedule: pick(&self.schedule, &baseline.schedule, &known.schedule),
            watched: pick(&self.watched, &baseline.watched, &known.watched),
            machines: pick(&self.machines, &baseline.machines, &known.machines),
        }
    }

    /// What to send the daemon, or what is missing.
    ///
    /// # Errors
    ///
    /// A [`DraftError`] for the first thing the form lacks.
    pub(crate) fn to_spec(&self) -> Result<AutomationSpec, DraftError> {
        if let Some(first) = self.problems().into_iter().next() {
            return Err(first);
        }
        Ok(AutomationSpec {
            name: self.name.trim().to_owned(),
            prompt: self.prompt.clone(),
            project: self.project,
            folders: self.folders.clone(),
            read_only: self.read_only.clone(),
            access: self.access,
            grants: self.grants.clone(),
            approval_mode: self.approval_mode,
            trigger: self.trigger_spec()?,
            machines: self.machines.clone(),
        })
    }

    /// Everything the form lacks, in the order the fields show.
    pub(crate) fn problems(&self) -> Vec<DraftError> {
        let name = self.name.trim().is_empty().then_some(DraftError::BlankName);
        let prompt = self
            .prompt
            .trim()
            .is_empty()
            .then_some(DraftError::BlankPrompt);
        let trigger = self.trigger_spec().err();
        let machines = matches!(
            &self.machines,
            Some(RunMachinesSpec::Only { machines }) if machines.is_empty()
        )
        .then_some(DraftError::NoMachines);
        [name, prompt, trigger, machines]
            .into_iter()
            .flatten()
            .collect()
    }

    fn trigger_spec(&self) -> Result<TriggerSpec, DraftError> {
        Ok(match self.trigger {
            TriggerKind::Schedule => {
                let cron = self.schedule.trim();
                match Schedule::new(cron).parse() {
                    Ok(_) => {}
                    Err(InvalidSchedule::Blank) => return Err(DraftError::BlankSchedule),
                    Err(why) => return Err(DraftError::BadSchedule(why)),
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

    /// Adds `folder` unless the draft has it, read only or read and write
    /// as `mode` says.
    pub(crate) fn add_folder(&mut self, folder: PathBuf, mode: FolderMode) {
        self.set_folder_mode(&folder, mode);
        if !self.folders.contains(&folder) {
            self.folders.push(folder);
        }
    }

    /// Drops `folder`, and whether each Run only reads it.
    pub(crate) fn remove_folder(&mut self, folder: &Path) {
        self.folders.retain(|known| known != folder);
        self.set_folder_mode(folder, FolderMode::ReadAndWrite);
    }

    /// Moves each Run into `project`, or into no Project. Marks on the old
    /// Project's Folders go: the daemon takes marks only on the draft's own
    /// Folders and its Project's.
    pub(crate) fn set_project(&mut self, project: Option<ProjectId>) {
        if project != self.project {
            let own = &self.folders;
            self.read_only.retain(|marked| own.contains(marked));
        }
        self.project = project;
    }

    /// Sets `folder`, one of the draft's or its Project's, to `mode`, read
    /// only or read and write, for each Run.
    pub(crate) fn set_folder_mode(&mut self, folder: &Path, mode: FolderMode) {
        self.read_only = marked_paths(&self.read_only, folder, mode);
    }

    /// Changes the Access level, dropping the Grants it doesn't permit, as
    /// the picker warned.
    pub(crate) fn set_access(&mut self, access: AccessLevel) {
        self.access = access;
        self.grants.retain(|grant| access.permits(*grant));
    }

    /// Switches `grant` on or off, keeping the Grants in their usual order.
    pub(crate) fn set_grant(&mut self, grant: Grant, on: bool) {
        self.grants = Grant::ALL
            .into_iter()
            .filter(|known| {
                if *known == grant {
                    on
                } else {
                    self.grants.contains(known)
                }
            })
            .collect();
    }
}

/// Every Automation the daemon reported, in the order it listed them (the
/// ones the user placed, then the rest by name), and the Runs read for
/// each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AutomationList {
    automations: Vec<AutomationInfo>,
    runs: HashMap<AutomationId, Vec<RunInfo>>,
    /// Automations whose Runs the last read couldn't get.
    runs_failed: HashSet<AutomationId>,
}

impl AutomationList {
    /// Replaces the list with what the daemon answered, and says whether
    /// that changed it. The Runs of an Automation that is still there stay
    /// until they are read again.
    pub(crate) fn reset(&mut self, automations: Vec<AutomationInfo>) -> bool {
        if self.automations == automations {
            return false;
        }
        self.automations = automations;
        let known = &self.automations;
        self.runs
            .retain(|id, _| known.iter().any(|automation| automation.id == *id));
        self.runs_failed
            .retain(|id| known.iter().any(|automation| automation.id == *id));
        true
    }

    /// Takes in an Automation that was made or changed, and says whether
    /// that changed the list. A changed one keeps its place; a new one goes
    /// last until the daemon lists it again and says where it belongs.
    pub(crate) fn changed(&mut self, automation: AutomationInfo) -> bool {
        match self
            .automations
            .iter_mut()
            .find(|known| known.id == automation.id)
        {
            Some(known) if *known == automation => return false,
            Some(known) => *known = automation,
            None => self.automations.push(automation),
        }
        true
    }

    /// Forgets the deleted Automation `id` and its Runs.
    pub(crate) fn removed(&mut self, id: AutomationId) {
        self.automations.retain(|automation| automation.id != id);
        self.runs.remove(&id);
        self.runs_failed.remove(&id);
    }

    /// Every Automation, in the daemon's order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &AutomationInfo> {
        self.automations.iter()
    }

    /// The Automation with `id`.
    pub(crate) fn get(&self, id: AutomationId) -> Option<&AutomationInfo> {
        self.automations
            .iter()
            .find(|automation| automation.id == id)
    }

    /// Keeps the Runs read for `id`, newest first, and says whether that
    /// changed what its history shows. Ignored when the Automation is gone.
    pub(crate) fn set_runs(&mut self, id: AutomationId, runs: Vec<RunInfo>) -> bool {
        if self.get(id).is_none() {
            return false;
        }
        let failed = self.runs_failed.remove(&id);
        if self.runs.get(&id) == Some(&runs) {
            return failed;
        }
        self.runs.insert(id, runs);
        true
    }

    /// Notes that the Runs of `id` couldn't be read, or that a read is on its
    /// way again, and says whether that changed what its history shows. A
    /// failure is not kept for an Automation whose Runs are already shown:
    /// the history keeps what it has.
    pub(crate) fn set_runs_failed(&mut self, id: AutomationId, failed: bool) -> bool {
        if !failed {
            return self.runs_failed.remove(&id);
        }
        !self.has_runs(id) && self.runs_failed.insert(id)
    }

    /// Whether the last read of the Runs of `id` failed and nothing is shown.
    pub(crate) fn runs_failed(&self, id: AutomationId) -> bool {
        self.runs_failed.contains(&id)
    }

    /// The Runs last read for `id`, newest first.
    pub(crate) fn runs(&self, id: AutomationId) -> &[RunInfo] {
        self.runs.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Whether the Runs of `id` were read at all.
    pub(crate) fn has_runs(&self, id: AutomationId) -> bool {
        self.runs.contains_key(&id)
    }
}

/// The second line of an Automation's sidebar row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Summary {
    pub(crate) text: String,
    /// What is wrong, in full, when the text says something is: the row has
    /// room for [`WONT_START`] only, its tooltip and the Automation's
    /// screen for this.
    pub(crate) problem: Option<String>,
}

/// What an Automation's row says while its Trigger can't fire.
pub(crate) const WONT_START: Msg = msg("automations-wont-start");

/// What the sidebar says under an Automation's name: the name of its
/// Project, `project`, when it has one, then "Disabled" for one turned
/// off, else its problem, else when it runs next, else what starts it.
pub(crate) fn summary(info: &AutomationInfo, project: Option<&str>, now: u64) -> Summary {
    let (state, problem) = state(info, now);
    let text = match project {
        Some(project) => tr_with(
            "automations-summary-with-project",
            &[("project", project.into()), ("state", state.into())],
        ),
        None => state,
    };
    Summary { text, problem }
}

/// How an Automation stands, for its row, and what is wrong, if anything.
fn state(info: &AutomationInfo, now: u64) -> (String, Option<String>) {
    if !info.enabled {
        return (DISABLED.to_string(), None);
    }
    if let Some(problem) = info.problem.as_deref().filter(|text| !text.is_empty()) {
        return (WONT_START.to_string(), Some(problem.to_owned()));
    }
    let text = match (&info.spec.trigger, info.next_run) {
        (TriggerSpec::Schedule { .. }, Some(next)) => tr_with(
            "automations-next-run",
            &[("when", relative(next, now).into())],
        ),
        (TriggerSpec::WatchedFolder { path }, _) => {
            tr_with("automations-watching", &[("name", file_name(path).into())])
        }
        (trigger, _) => TriggerKind::of(trigger).label().to_owned(),
    };
    (text, None)
}

/// `distance` in whole `unit`s, halves rounded up.
const fn nearest(distance: u64, unit: u64) -> u64 {
    (distance + unit / 2) / unit
}

/// `at` as a person says it next to `now`: "in 5 min", "2 h ago". Both are
/// milliseconds since the Unix epoch.
pub(crate) fn relative(at: u64, now: u64) -> String {
    let (distance, later) = if at >= now {
        (at - now, true)
    } else {
        (now - at, false)
    };
    if distance < MINUTE_MS {
        return if later {
            tr("automations-in-under-a-minute").to_owned()
        } else {
            tr("automations-just-now").to_owned()
        };
    }
    // Rounded to the nearest unit, so 45 h reads "2 d" rather than "1 d",
    // and 59.5 min moves up to "1 h" instead of "60 min".
    if distance < HOUR_MS - MINUTE_MS / 2 {
        let count = nearest(distance, MINUTE_MS);
        if later {
            tr_with("automations-in-minutes", &[("count", count.into())])
        } else {
            tr_with("automations-minutes-ago", &[("count", count.into())])
        }
    } else if distance < DAY_MS - HOUR_MS / 2 {
        let count = nearest(distance, HOUR_MS);
        if later {
            tr_with("automations-in-hours", &[("count", count.into())])
        } else {
            tr_with("automations-hours-ago", &[("count", count.into())])
        }
    } else {
        let count = nearest(distance, DAY_MS);
        if later {
            tr_with("automations-in-days", &[("count", count.into())])
        } else {
            tr_with("automations-days-ago", &[("count", count.into())])
        }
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
    /// The Task the Run is, opened by clicking the row; `None` once the Task
    /// was deleted, when the row opens nothing.
    pub(crate) task: Option<TaskId>,
    pub(crate) title: String,
    pub(crate) started: String,
    pub(crate) cause: &'static str,
    pub(crate) state: &'static str,
    pub(crate) tone: Tone,
}

/// The Run history rows, newest first as the daemon listed them. Each Run
/// says how it stands the way the daemon resolved it; the title is the
/// Task's current one, which the Task list knows before the next read of the
/// history does. A Run whose Task was deleted stays, as "Task deleted".
pub(crate) fn run_rows(runs: &[RunInfo], tasks: &TaskList, now: u64) -> Vec<RunRow> {
    runs.iter()
        .map(|run| {
            let (task, title) = if run.task_deleted {
                (None, TASK_DELETED.to_string())
            } else {
                let title = tasks
                    .get(run.task)
                    .and_then(|task| task.title.as_deref())
                    .or(run.title.as_deref())
                    .unwrap_or(UNTITLED_RUN.get())
                    .to_owned();
                (Some(run.task), title)
            };
            RunRow {
                task,
                title,
                started: relative(run.started, now),
                cause: cause_label(run.cause),
                state: state_label(run.state),
                tone: tone(run.state),
            }
        })
        .collect()
}

/// What deleting a Task adds to the question when the Task is a Run of the
/// Automation called `automation`.
pub(crate) fn run_deletion_note(automation: &str) -> String {
    tr_with(
        "automations-run-deletion-note",
        &[("automation", automation.into())],
    )
}

/// Every state a Run can be in. The history's column of state tags is as wide
/// as the widest of their words.
pub(crate) const RUN_STATES: [RunState; 6] = [
    RunState::Running,
    RunState::AwaitingApproval,
    RunState::AwaitingAnswer,
    RunState::Completed,
    RunState::Failed,
    RunState::Interrupted,
];

/// What the Run history calls a Run in `state`.
pub(crate) fn state_label(state: RunState) -> &'static str {
    match state {
        RunState::Running => tr("automations-run-state-running"),
        RunState::AwaitingApproval => tr("automations-run-state-awaiting-approval"),
        RunState::AwaitingAnswer => tr("automations-run-state-awaiting-answer"),
        RunState::Completed => tr("automations-run-state-completed"),
        RunState::Failed => tr("automations-run-state-failed"),
        RunState::Interrupted => tr("automations-run-state-interrupted"),
    }
}

/// The colour of a Run's mark.
const fn tone(state: RunState) -> Tone {
    match state {
        RunState::Completed => Tone::Good,
        RunState::Failed => Tone::Bad,
        RunState::Interrupted => Tone::Neutral,
        RunState::Running => Tone::Working,
        RunState::AwaitingApproval | RunState::AwaitingAnswer => Tone::Attention,
    }
}

/// The command that starts a Run of the Automation called `name` from a
/// terminal. It names the Automation by the slug it has once saved under
/// that name, picked as the daemon picks it (ADR 0045): a saved one keeps
/// its slug while its name still makes it, and a name another Automation's
/// slug already has gets the next free number.
pub(crate) fn terminal_command(
    name: &str,
    automation: Option<AutomationId>,
    list: &AutomationList,
) -> String {
    if name.trim().is_empty() {
        return "concierge run".to_owned();
    }
    let saved = automation.and_then(|id| list.get(id)).and_then(|info| {
        Slug::new(info.slug.as_str())
            .ok()
            .map(|slug| (info.spec.name.as_str(), slug))
    });
    let slug = Slug::for_name(
        name,
        saved.as_ref().map(|(saved_name, slug)| (*saved_name, slug)),
        |slug| {
            list.iter()
                .any(|other| Some(other.id) != automation && other.slug == slug.as_str())
        },
    );
    format!("concierge run {slug}")
}

#[cfg(test)]
mod tests;
