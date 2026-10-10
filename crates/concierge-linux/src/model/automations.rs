//! The Automations the sidebar lists, the form the editor fills in, and the
//! Run history under it. Plain data: the editor's state and the views are
//! in `state` and `ui`.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use concierge_client::{AutomationInfo, AutomationSpec, RunCause, RunInfo, RunState, TriggerSpec};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, Grant, NEW_AUTOMATION_ACCESS_LEVEL, ProjectId, TaskId,
};

use crate::model::tasks::TaskList;

/// What a new Automation starts with. Ask, as a new Task does.
const NEW_APPROVAL_MODE: ApprovalMode = ApprovalMode::Ask;

/// What the sidebar and the editor say for an Automation that is turned off.
pub(crate) const DISABLED: &str = "Disabled";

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

/// Why a draft can't be saved yet. The daemon checks these and more; these
/// are the ones the editor can say before asking, because the form itself
/// lacks them. What the daemon would refuse, such as a Grant above the
/// Access level, is left to the daemon, whose words the editor shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DraftError {
    BlankName,
    BlankPrompt,
    BlankSchedule,
    NoWatchedFolder,
    RelativeWatchedFolder,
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
    /// Switched in the editor; the daemon refuses one the Access level
    /// doesn't permit when the draft is saved.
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
            access: NEW_AUTOMATION_ACCESS_LEVEL,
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
    /// Replaces the list with what the daemon answered. The Runs of an
    /// Automation that is still there stay until they are read again.
    pub(crate) fn reset(&mut self, automations: Vec<AutomationInfo>) {
        self.automations = automations;
        let known = &self.automations;
        self.runs
            .retain(|id, _| known.iter().any(|automation| automation.id == *id));
        self.runs_failed
            .retain(|id| known.iter().any(|automation| automation.id == *id));
    }

    /// Takes in an Automation that was made or changed. A changed one keeps
    /// its place; a new one goes last until the daemon lists it again and
    /// says where it belongs.
    pub(crate) fn changed(&mut self, automation: AutomationInfo) {
        match self
            .automations
            .iter_mut()
            .find(|known| known.id == automation.id)
        {
            Some(known) => *known = automation,
            None => self.automations.push(automation),
        }
    }

    /// Forgets a deleted Automation and its Runs.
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

    /// Keeps the Runs read for `id`, newest first. Ignored when the
    /// Automation is gone.
    pub(crate) fn set_runs(&mut self, id: AutomationId, runs: Vec<RunInfo>) {
        if self.get(id).is_some() {
            self.runs.insert(id, runs);
            self.runs_failed.remove(&id);
        }
    }

    /// Notes that the Runs of `id` couldn't be read, or that a read is on its
    /// way again. A failure is not kept for an Automation whose Runs are
    /// already shown: the history keeps what it has.
    pub(crate) fn set_runs_failed(&mut self, id: AutomationId, failed: bool) {
        if failed && !self.has_runs(id) {
            self.runs_failed.insert(id);
        } else if !failed {
            self.runs_failed.remove(&id);
        }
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
    /// The text is something wrong the user can act on.
    pub(crate) problem: bool,
}

/// What the sidebar says under an Automation's name: the name of its
/// Project, `project`, when it has one, then "Disabled" for one turned
/// off, else its problem, else when it runs next, else what starts it.
pub(crate) fn summary(info: &AutomationInfo, project: Option<&str>, now: u64) -> Summary {
    let (state, problem) = state(info, now);
    let text = match project {
        Some(project) => format!("{project} · {state}"),
        None => state,
    };
    Summary { text, problem }
}

/// How an Automation stands, for its row, and whether that is a problem.
fn state(info: &AutomationInfo, now: u64) -> (String, bool) {
    if !info.enabled {
        return (DISABLED.to_owned(), false);
    }
    if let Some(problem) = info.problem.as_deref().filter(|text| !text.is_empty()) {
        return (problem.to_owned(), true);
    }
    let text = match (&info.spec.trigger, info.next_run) {
        (TriggerSpec::Schedule { .. }, Some(next)) => format!("Next run {}", relative(next, now)),
        (TriggerSpec::WatchedFolder { path }, _) => format!("Watching {}", file_name(path)),
        (trigger, _) => TriggerKind::of(trigger).label().to_owned(),
    };
    (text, false)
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

/// The Run history rows, newest first as the daemon listed them. Each Run
/// says how it stands the way the daemon resolved it; the title is the
/// Task's current one, which the Task list knows before the next read of the
/// history does.
pub(crate) fn run_rows(runs: &[RunInfo], tasks: &TaskList, now: u64) -> Vec<RunRow> {
    runs.iter()
        .map(|run| {
            let live = tasks.get(run.task);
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
                state: run.state.label(),
                tone: tone(run.state),
            }
        })
        .collect()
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
/// terminal. It names the Automation by `name`, quoted for a shell when it
/// needs it, or by its id when another Automation has the same name, which
/// the command line would refuse to pick between. The `--` keeps a name that
/// starts with a dash from being read as a flag.
pub(crate) fn terminal_command(
    name: &str,
    automation: Option<AutomationId>,
    list: &AutomationList,
) -> String {
    let name = name.trim();
    let shared = list.iter().any(|other| {
        Some(other.id) != automation && other.spec.name.trim().eq_ignore_ascii_case(name)
    });
    if let (true, Some(id)) = (shared, automation) {
        return format!("concierge run -- {id}");
    }
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if plain {
        format!("concierge run -- {name}")
    } else {
        format!("concierge run -- '{}'", name.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests;
