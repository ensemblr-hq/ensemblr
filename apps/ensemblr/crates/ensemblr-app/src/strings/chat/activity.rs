//! The activity strip above the composer (phase 22): the goal, the
//! background work and the two popovers they open.

use ensemblr_client::{BackgroundKind, BackgroundStatus, Failure, GoalStatus};

/// The background trigger when the Harness lost contact and its tasks
/// are unknown.
pub(crate) const STATUS_UNKNOWN: &str = "Status unknown";

/// The background trigger's label when contact is lost: what the strip
/// last counted, or [`STATUS_UNKNOWN`] when it counted nothing.
pub(crate) fn stale_label(running: usize, stopping: usize, paused: usize, compact: bool) -> String {
    let count = running + stopping + paused;
    if count == 0 {
        STATUS_UNKNOWN.to_owned()
    } else if compact {
        format!("Last seen {}", tasks_label(count))
    } else {
        format!("Last seen {}", background_label(running, stopping, paused))
    }
}

/// Why the trigger says [`STATUS_UNKNOWN`].
pub(crate) const STALE_TIP: &str = "Ensemblr lost contact with the Harness. What it lists is the \
    last it reported; the next report replaces it.";

/// The lost-contact banner over the popover's list.
pub(crate) const STALE_BANNER: &str = "Last reported. Ensemblr lost contact with the Harness; the \
    next report replaces these rows.";

/// The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
pub(crate) const STALE_BANNER_SHORT: &str = "Last reported. Contact with the Harness was lost.";

/// The goal trigger's tooltip.
pub(crate) const GOAL_TIP: &str = "Show the goal";

/// The compact goal trigger's tooltip: the objective and its status, which
/// the compact trigger has no room to show.
pub(crate) fn goal_compact_tip(objective: &str, status: &str) -> String {
    format!("Show the goal. {status}: {objective}")
}

/// The goal trigger's tooltip while the status is the last one reported.
pub(crate) const GOAL_STALE_TIP: &str = "Show the goal. The Harness hasn't confirmed this status \
    since contact was lost.";

/// The goal popover's title.
pub(crate) const GOAL: &str = "Goal";

/// The background popover's title.
pub(crate) const BACKGROUND: &str = "Background work";

/// The background trigger's label: how many tasks run, how many are being
/// stopped and how many wait paused, each only when there is one.
pub(crate) fn background_label(running: usize, stopping: usize, paused: usize) -> String {
    let parts: Vec<String> = [
        (running, "running"),
        (stopping, "stopping"),
        (paused, "paused"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, word)| format!("{count} {word}"))
    .collect();
    if parts.is_empty() {
        NONE_RUNNING.to_owned()
    } else {
        parts.join(" · ")
    }
}

/// The compact background trigger's label: how many tasks there are.
pub(crate) fn tasks_label(count: usize) -> String {
    match count {
        1 => "1 task".to_owned(),
        n => format!("{n} tasks"),
    }
}

/// The background trigger's label when nothing runs but its popover is
/// still open for the last output.
pub(crate) const NONE_RUNNING: &str = "None running";

/// The background trigger's tooltip.
pub(crate) fn background_tip(running: usize, paused: usize) -> String {
    let total = running + paused;
    match total {
        0 => "Show the last background work".to_owned(),
        1 => "Show the 1 task in the background".to_owned(),
        n => format!("Show the {n} tasks in the background"),
    }
}

/// The goal trigger's label where no goal shows: the Harness may or may
/// not have one, so it names no state.
pub(crate) const GOAL_TRIGGER: &str = "Goal";

/// The popover when no task runs and none is on show.
pub(crate) const NO_TASKS: &str = "Nothing runs in the background.";

/// The detail of a sub-agent: where its work is. A Claude Code Subagent
/// has no chat of its own; its messages sit in this conversation under the
/// call that launched it.
pub(crate) const SUBAGENT_OUTPUT: &str = "Its work shows in this conversation, under its call.";

/// The detail of a sub-agent beside its Show in conversation button, which
/// already says where.
pub(crate) const SUBAGENT_OUTPUT_SHOWN: &str = "Its work shows under its call.";

/// Scrolls the conversation to the call that launched a sub-agent.
pub(crate) const SHOW_IN_CONVERSATION: &str = "Show in conversation";

/// [`SHOW_IN_CONVERSATION`]'s tooltip.
pub(crate) const SHOW_IN_CONVERSATION_TIP: &str =
    "Close this and scroll the conversation to the call that started the sub-agent";

/// The accessible name of the Stop button of the task called `name`.
pub(crate) fn stop_name(name: &str) -> String {
    format!("Stop {name}")
}

/// A long command output's expander: how many lines it adds.
pub(crate) fn show_more_lines(count: usize) -> String {
    match count {
        1 => "Show 1 more line".to_owned(),
        n => format!("Show {n} more lines"),
    }
}

/// The expanded output's collapser.
pub(crate) const SHOW_FEWER_LINES: &str = "Show fewer lines";

/// A goal's status as the Harness reports it.
pub(crate) fn goal_status(status: &GoalStatus) -> String {
    match status {
        GoalStatus::Active => "Active".to_owned(),
        GoalStatus::Paused => "Paused".to_owned(),
        GoalStatus::Blocked => "Blocked".to_owned(),
        GoalStatus::UsageLimited => "Usage limited".to_owned(),
        GoalStatus::BudgetLimited => "Budget reached".to_owned(),
        GoalStatus::Complete => "Complete".to_owned(),
        GoalStatus::Other(word) => capitalised(word),
    }
}

/// `word` with its first letter in capitals.
fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// What a goal status means, for its tooltip.
pub(crate) fn goal_status_tip(status: &GoalStatus) -> &'static str {
    match status {
        GoalStatus::Active => "The Harness works toward the goal.",
        GoalStatus::Paused => "The goal is paused. Resume it to carry on.",
        GoalStatus::Blocked => "The Harness can't make progress toward the goal.",
        GoalStatus::UsageLimited => "The goal stopped on the Harness's usage limit.",
        GoalStatus::BudgetLimited => "The goal stopped on its token budget.",
        GoalStatus::Complete => "The Harness reports the goal reached.",
        GoalStatus::Other(_) => "The status the Harness reported.",
    }
}

/// The goal's labels in its popover.
pub(crate) const OBJECTIVE: &str = "Objective";
/// The status row's label.
pub(crate) const STATUS: &str = "Status";
/// The usage row's label.
pub(crate) const USAGE: &str = "Usage";
/// The last reason's label.
pub(crate) const LAST_REASON: &str = "Last reason";

/// The goal's actions.
pub(crate) const EDIT: &str = "Edit";
/// Clear the goal.
pub(crate) const CLEAR: &str = "Clear";
/// Pause the goal.
pub(crate) const PAUSE: &str = "Pause";
/// Resume the goal.
pub(crate) const RESUME: &str = "Resume";
/// Open the editor with no goal set.
pub(crate) const SET_GOAL: &str = "Set goal";

/// The Edit button's tooltip.
pub(crate) const EDIT_TIP: &str = "Change the objective";
/// The Clear button's tooltip.
pub(crate) const CLEAR_TIP: &str = "Remove the goal. The Harness stops working toward it.";
/// The Pause button's tooltip.
pub(crate) const PAUSE_TIP: &str = "Pause the goal until you resume it";
/// The Resume button's tooltip.
pub(crate) const RESUME_TIP: &str = "Resume working toward the goal";

/// Why a goal action is off: the Harness has no goal of its own.
pub(crate) const NO_GOAL_SUPPORT: &str = "This Harness has no goal to change from here.";

/// Why a goal action is off: a change is on its way.
pub(crate) const GOAL_PENDING: &str = "A goal change is on its way.";

/// The goal popover with no goal.
pub(crate) const NO_GOAL: &str = "No goal";
/// The goal popover on a Harness that never reports a goal.
pub(crate) const NO_GOAL_UNKNOWN: &str =
    "Ensemblr can't tell whether a goal is set. Clear goal removes any goal set for this chat.";
/// The label of Clear where the goal can't be seen: it names what it clears.
pub(crate) const CLEAR_GOAL: &str = "Clear goal";
/// Clear's tooltip where the goal can't be seen: it still sends the clear.
pub(crate) const CLEAR_UNKNOWN_TIP: &str =
    "Ensemblr can't tell whether a goal is set. This sends the clear anyway.";
/// The Set goal button's tooltip.
pub(crate) const SET_GOAL_TIP: &str = "Give the agent a goal to work toward";
/// The editor's title over a goal that exists.
pub(crate) const EDIT_TITLE: &str = "Edit goal";
/// The Save button's tooltip.
pub(crate) const SAVE_TIP: &str = "Set this as the goal";

/// The goal editor.
pub(crate) const EDITOR_OBJECTIVE_PLACEHOLDER: &str = "What should the agent work toward?";
/// The budget field's label.
pub(crate) const BUDGET: &str = "Token budget";
/// The budget field's placeholder.
pub(crate) const BUDGET_PLACEHOLDER: &str = "No limit";
/// The budget field's unit, after its digits.
pub(crate) const TOKENS_UNIT: &str = "tokens";
/// Save the goal.
pub(crate) const SAVE: &str = "Save goal";
/// Back out of the editor.
pub(crate) const CANCEL: &str = "Cancel";
/// The empty-objective message.
pub(crate) const OBJECTIVE_REQUIRED: &str = "Enter an objective.";
/// The not-a-number message.
pub(crate) const BUDGET_INVALID: &str = "Enter a whole number of tokens, or leave it empty.";

/// Usage of a goal: Claude's iterations.
pub(crate) fn iterations(count: u32) -> String {
    match count {
        1 => "1 iteration".to_owned(),
        n => format!("{n} iterations"),
    }
}

/// Usage of a goal: Codex's tokens against its budget.
pub(crate) fn tokens(used: u64, budget: Option<u64>) -> String {
    budget.map_or_else(
        || format!("{} tokens", compact(used)),
        |budget| format!("{} of {} tokens", compact(used), compact(budget)),
    )
}

/// A count in thousands and millions: `1.2k`, `10k`, `3.4M`.
pub(crate) fn compact(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=999_999 => tenths(count / 100, "k"),
        _ => tenths(count / 100_000, "M"),
    }
}

/// `tenths` tenths of a unit as a number with one decimal, none when it
/// is whole, and `unit`.
fn tenths(tenths: u64, unit: &str) -> String {
    match tenths % 10 {
        0 => format!("{}{unit}", tenths / 10),
        fraction => format!("{}.{fraction}{unit}", tenths / 10),
    }
}

/// A duration of whole seconds: `32s`, `4m`, `1h 20m`.
pub(crate) fn elapsed(seconds: u64) -> String {
    match seconds {
        0..=59 => format!("{seconds}s"),
        60..=3_599 => format!("{}m", seconds / 60),
        _ => match seconds / 60 % 60 {
            0 => format!("{}h", seconds / 3_600),
            minutes => format!("{}h {minutes}m", seconds / 3_600),
        },
    }
}

/// A kind of background work, as a word.
pub(crate) fn kind(kind: &BackgroundKind) -> String {
    match kind {
        BackgroundKind::Subagent => "Subagent".to_owned(),
        BackgroundKind::Shell => "Shell".to_owned(),
        BackgroundKind::Monitor => "Monitor".to_owned(),
        BackgroundKind::Workflow => "Workflow".to_owned(),
        BackgroundKind::McpTask => "MCP task".to_owned(),
        BackgroundKind::Other(word) => capitalised(word),
    }
}

/// A task's state, as a word.
pub(crate) const fn state(status: BackgroundStatus) -> &'static str {
    match status {
        BackgroundStatus::Running => "Running",
        BackgroundStatus::Paused => "Paused",
        BackgroundStatus::Stopping => "Stopping…",
    }
}

/// A task's state after contact was lost: what it was last seen doing.
pub(crate) const fn state_stale(status: BackgroundStatus) -> &'static str {
    match status {
        BackgroundStatus::Running => "Last seen running",
        BackgroundStatus::Paused => "Last seen paused",
        BackgroundStatus::Stopping => "Last seen stopping",
    }
}

/// The tool a task ran last.
pub(crate) fn last_tool(tool: &str) -> String {
    format!("Last tool: {tool}")
}

/// No output has arrived.
pub(crate) const NO_OUTPUT: &str = "No output yet.";
/// The task has no output to read.
pub(crate) const NO_OUTPUT_KIND: &str = "This kind of task has no output to show.";
/// The tail is loading for the first time.
pub(crate) const LOADING_OUTPUT: &str = "Reading the output…";
/// The Harness can't read output.
pub(crate) const NO_READ: &str = "This Harness can't show a task's output.";
/// Nothing is selected.
pub(crate) const SELECT_A_TASK: &str = "Select a task to see its output.";

/// Opens a task's output tail.
pub(crate) const SHOW_OUTPUT: &str = "Show output";

/// The tail was cut: how much shows of how much was written.
pub(crate) fn cut(shown: u64, total: u64) -> String {
    format!("Showing the last {} of {}.", bytes(shown), bytes(total))
}

/// A size in bytes: `812 B`, `8 KB`, `2.4 MB`.
pub(crate) fn bytes(count: u64) -> String {
    match count {
        0..=1_023 => format!("{count} B"),
        1_024..=1_048_575 => tenths(count * 10 / 1_024, " KB"),
        _ => tenths(count * 10 / 1_048_576, " MB"),
    }
}

/// The Copy button.
pub(crate) const COPY: &str = "Copy";
/// The Copy button's tooltip.
pub(crate) const COPY_TIP: &str = "Copy the output shown";
/// The Copy button while earlier output was discarded: it copies the
/// retained tail only.
pub(crate) const COPY_TAIL: &str = "Copy tail";
/// [`COPY_TAIL`]'s tooltip: `kept` is the note on the cut ("Showing the
/// last 8 KB of 3 MB").
pub(crate) fn copy_tail_tip(kept: &str) -> String {
    format!(
        "Copy the output shown. {}; earlier output is gone.",
        kept.trim_end_matches('.')
    )
}
/// The folded command's copy button: its name, tooltip and accessible name.
pub(crate) const COPY_COMMAND: &str = "Copy command";
/// Why Copy is off.
pub(crate) const COPY_OFF: &str = "There is no output to copy yet.";

/// Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
pub(crate) const STALE_OFF: &str =
    "Contact with the Harness was lost, so nothing can be sent until it is back.";

/// A stale row's age: how long ago the task started, said so it cannot read
/// as how fresh the report is. `elapsed` is [`elapsed`]'s text.
pub(crate) fn started_ago(elapsed: &str) -> String {
    format!("Started {elapsed} ago")
}

/// The footer's short reason while contact is lost: Stop is off.
pub(crate) const STALE_STOP_NOTE: &str = "Stop needs contact with the Harness";

/// Why Stop is off: the task already ended.
pub(crate) const TASK_ENDED: &str = "This task has ended.";

/// The Stop button.
pub(crate) const STOP: &str = "Stop";
/// The Stop button, while the stop is on its way.
pub(crate) const STOPPING: &str = "Stopping…";
/// The Stop button's tooltip for the task called `name`: the turn and the
/// other tasks go on.
pub(crate) fn stop_tip(name: &str) -> String {
    format!("Stop “{name}”. The turn and the other tasks carry on.")
}
/// Why Stop is off: the Harness stops no single task.
pub(crate) const NO_STOP_SUPPORT: &str = "This Harness can't stop a single task.";
/// Why Stop is off: the task has no stop of its own.
pub(crate) const NO_STOP_TASK: &str =
    "This task has no stop of its own. It ends with its work or with the Session.";
/// Why Stop is off: a sub-agent ends with its turn.
pub(crate) const NO_STOP_SUBAGENT: &str =
    "A sub-agent has no stop of its own. It ends when its turn ends.";
/// Why Stop is off: it already runs.
pub(crate) const STOP_PENDING: &str = "The stop is on its way.";

/// The Harness declined the stop.
pub(crate) const STOP_REFUSED: &str = "The Harness refused to stop this task.";
/// The stop's reply never came.
pub(crate) const STOP_UNKNOWN: &str =
    "The stop went out but the outcome is unknown. The next update settles it.";

/// A failure of a request from the strip, in a sentence.
pub(crate) fn failure(failure: &Failure) -> String {
    match failure {
        Failure::Unsupported => "This Harness doesn't support that.".to_owned(),
        Failure::SessionNotRunning { .. } => {
            "The Session isn't running, so there is nothing to ask.".to_owned()
        }
        other => crate::strings::failures::refused(other),
    }
}

/// The popover list's keys for the selected task: ↑↓ and Esc always, ↵
/// where the task has an output still hidden, ⌫ where Stop is on, so the
/// hint never offers what the buttons below have off or what is done.
pub(crate) fn keys_hint(output: bool, stop: bool) -> String {
    let mut keys = vec!["↑↓ select"];
    if output {
        keys.push("↵ show output");
    }
    if stop {
        keys.push("⌫ stop");
    }
    keys.push("Esc close");
    keys.join(" · ")
}

#[cfg(test)]
mod keys_tests {
    use super::keys_hint;

    #[test]
    fn the_keys_name_only_what_the_selected_task_can_do() {
        assert_eq!(
            keys_hint(true, true),
            "↑↓ select · ↵ show output · ⌫ stop · Esc close"
        );
        assert_eq!(keys_hint(false, false), "↑↓ select · Esc close");
        assert_eq!(
            keys_hint(true, false),
            "↑↓ select · ↵ show output · Esc close"
        );
    }
}

#[cfg(test)]
mod label_tests {
    use super::{background_label, tasks_label};

    #[test]
    fn the_trigger_counts_running_stopping_and_paused_apart() {
        assert_eq!(
            background_label(2, 1, 1),
            "2 running · 1 stopping · 1 paused"
        );
        assert_eq!(background_label(0, 1, 0), "1 stopping");
        assert_eq!(background_label(0, 0, 0), "None running");
        assert_eq!(tasks_label(1), "1 task");
        assert_eq!(tasks_label(3), "3 tasks");
    }
}
