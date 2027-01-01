//! The activity strip above the composer (phase 22): the goal, the
//! background work and the two popovers they open.

use ensemblr_base::capitalised;
use ensemblr_client::{BackgroundKind, BackgroundStatus, Failure, GoalStatus};
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// The background trigger when the Harness lost contact and its tasks
/// are unknown.
pub(crate) const STATUS_UNKNOWN: Msg = msg("chat-activity-status-unknown");

/// The background trigger's label when contact is lost: what the strip
/// last counted, or [`STATUS_UNKNOWN`] when it counted nothing.
pub(crate) fn stale_label(running: usize, stopping: usize, paused: usize, compact: bool) -> String {
    let count = running + stopping + paused;
    if count == 0 {
        STATUS_UNKNOWN.get().to_owned()
    } else if compact {
        tr_with(
            "chat-activity-last-seen",
            &[("what", tasks_label(count).into())],
        )
    } else {
        tr_with(
            "chat-activity-last-seen",
            &[("what", background_label(running, stopping, paused).into())],
        )
    }
}

/// Why the trigger says [`STATUS_UNKNOWN`].
pub(crate) const STALE_TIP: Msg = msg("chat-activity-stale-tip");

/// The lost-contact banner over the popover's list.
pub(crate) const STALE_BANNER: Msg = msg("chat-activity-stale-banner");

/// The lost-contact banner at one line; [`STALE_BANNER`] is its tooltip.
pub(crate) const STALE_BANNER_SHORT: Msg = msg("chat-activity-stale-banner-short");

/// The goal trigger's tooltip.
pub(crate) const GOAL_TIP: Msg = msg("chat-activity-goal-tip");

/// The compact goal trigger's tooltip: the objective and its status, which
/// the compact trigger has no room to show.
pub(crate) fn goal_compact_tip(objective: &str, status: &str) -> String {
    tr_with(
        "chat-activity-goal-compact-tip",
        &[("status", status.into()), ("objective", objective.into())],
    )
}

/// The goal trigger's tooltip while the status is the last one reported.
pub(crate) const GOAL_STALE_TIP: Msg = msg("chat-activity-goal-stale-tip");

/// The goal popover's title.
pub(crate) const GOAL: Msg = msg("chat-activity-goal");

/// The trigger's line while a goal is set: `objective`, on one line.
pub(crate) fn goal_line(objective: &str) -> String {
    tr_with(
        "chat-activity-goal-line",
        &[("objective", objective.into())],
    )
}

/// The background popover's title.
pub(crate) const BACKGROUND: Msg = msg("chat-activity-background");

/// The trigger's line while `count` pieces of background work run.
pub(crate) fn background_count(count: usize) -> String {
    tr_with("chat-activity-background-count", &[("count", count.into())])
}

/// The background trigger's label: how many tasks run, how many are being
/// stopped and how many wait paused, each only when there is one.
pub(crate) fn background_label(running: usize, stopping: usize, paused: usize) -> String {
    let mut parts = Vec::new();
    if running > 0 {
        parts.push(tr_with(
            "chat-activity-count-running",
            &[("count", running.into())],
        ));
    }
    if stopping > 0 {
        parts.push(tr_with(
            "chat-activity-count-stopping",
            &[("count", stopping.into())],
        ));
    }
    if paused > 0 {
        parts.push(tr_with(
            "chat-activity-count-paused",
            &[("count", paused.into())],
        ));
    }
    if parts.is_empty() {
        NONE_RUNNING.get().to_owned()
    } else {
        parts.join(" · ")
    }
}

/// The compact background trigger's label: how many tasks there are.
pub(crate) fn tasks_label(count: usize) -> String {
    tr_with("chat-activity-tasks", &[("count", count.into())])
}

/// The background trigger's label when nothing runs but its popover is
/// still open for the last output.
pub(crate) const NONE_RUNNING: Msg = msg("chat-activity-none-running");

/// The background trigger's tooltip.
pub(crate) fn background_tip(running: usize, paused: usize) -> String {
    let total = running + paused;
    match total {
        0 => tr("chat-activity-background-tip-none").to_owned(),
        n => tr_with("chat-activity-background-tip", &[("count", n.into())]),
    }
}

/// The goal trigger's label where no goal shows: the Harness may or may
/// not have one, so it names no state.
pub(crate) const GOAL_TRIGGER: Msg = msg("chat-activity-goal-trigger");

/// The popover when no task runs and none is on show.
pub(crate) const NO_TASKS: Msg = msg("chat-activity-no-tasks");

/// The detail of a sub-agent: where its work is. A Claude Code Subagent
/// has no chat of its own; its messages sit in this conversation under the
/// call that launched it.
pub(crate) const SUBAGENT_OUTPUT: Msg = msg("chat-activity-subagent-output");

/// The detail of a sub-agent beside its Show in conversation button, which
/// already says where.
pub(crate) const SUBAGENT_OUTPUT_SHOWN: Msg = msg("chat-activity-subagent-output-shown");

/// Scrolls the conversation to the call that launched a sub-agent.
pub(crate) const SHOW_IN_CONVERSATION: Msg = msg("chat-activity-show-in-conversation");

/// [`SHOW_IN_CONVERSATION`]'s tooltip.
pub(crate) const SHOW_IN_CONVERSATION_TIP: Msg = msg("chat-activity-show-in-conversation-tip");

/// The accessible name of the Stop button of the task called `name`.
pub(crate) fn stop_name(name: &str) -> String {
    tr_with("chat-activity-stop-name", &[("name", name.into())])
}

/// A long command output's expander: how many lines it adds.
pub(crate) fn show_more_lines(count: usize) -> String {
    tr_with("chat-activity-show-more-lines", &[("count", count.into())])
}

/// The expanded output's collapser.
pub(crate) const SHOW_FEWER_LINES: Msg = msg("chat-activity-show-fewer-lines");

/// A goal's status as the Harness reports it.
pub(crate) fn goal_status(status: &GoalStatus) -> String {
    match status {
        GoalStatus::Active => tr("chat-activity-goal-active").to_owned(),
        GoalStatus::Paused => tr("chat-activity-goal-paused").to_owned(),
        GoalStatus::Blocked => tr("chat-activity-goal-blocked").to_owned(),
        GoalStatus::UsageLimited => tr("chat-activity-goal-usage-limited").to_owned(),
        GoalStatus::BudgetLimited => tr("chat-activity-goal-budget-limited").to_owned(),
        GoalStatus::Complete => tr("chat-activity-goal-complete").to_owned(),
        GoalStatus::Other(word) => capitalised(word),
    }
}

/// What a goal status means, for its tooltip.
pub(crate) fn goal_status_tip(status: &GoalStatus) -> &'static str {
    match status {
        GoalStatus::Active => tr("chat-activity-goal-status-tip-the-harness-works-toward"),
        GoalStatus::Paused => tr("chat-activity-goal-status-tip-the-goal-is-paused"),
        GoalStatus::Blocked => tr("chat-activity-goal-status-tip-the-harness-can-t"),
        GoalStatus::UsageLimited => tr("chat-activity-goal-status-tip-the-goal-stopped-on"),
        GoalStatus::BudgetLimited => tr("chat-activity-goal-status-tip-the-goal-stopped-on-2"),
        GoalStatus::Complete => tr("chat-activity-goal-status-tip-the-harness-reports-the"),
        GoalStatus::Other(_) => tr("chat-activity-goal-status-tip-the-status-the-harness"),
    }
}

/// The goal's labels in its popover.
pub(crate) const OBJECTIVE: Msg = msg("chat-activity-objective");
/// The status row's label.
pub(crate) const STATUS: Msg = msg("chat-activity-status");
/// The usage row's label.
pub(crate) const USAGE: Msg = msg("chat-activity-usage");
/// The last reason's label.
pub(crate) const LAST_REASON: Msg = msg("chat-activity-last-reason");

/// The goal's actions.
pub(crate) const EDIT: Msg = msg("chat-activity-edit");
/// Clear the goal.
pub(crate) const CLEAR: Msg = msg("chat-activity-clear");
/// Pause the goal.
pub(crate) const PAUSE: Msg = msg("chat-activity-pause");
/// Resume the goal.
pub(crate) const RESUME: Msg = msg("chat-activity-resume");
/// Open the editor with no goal set.
pub(crate) const SET_GOAL: Msg = msg("chat-activity-set-goal");

/// The Edit button's tooltip.
pub(crate) const EDIT_TIP: Msg = msg("chat-activity-edit-tip");
/// The Clear button's tooltip.
pub(crate) const CLEAR_TIP: Msg = msg("chat-activity-clear-tip");
/// The Pause button's tooltip.
pub(crate) const PAUSE_TIP: Msg = msg("chat-activity-pause-tip");
/// The Resume button's tooltip.
pub(crate) const RESUME_TIP: Msg = msg("chat-activity-resume-tip");

/// Why a goal action is off: the Harness has no goal of its own.
pub(crate) const NO_GOAL_SUPPORT: Msg = msg("chat-activity-no-goal-support");

/// Why a goal action is off: a change is on its way.
pub(crate) const GOAL_PENDING: Msg = msg("chat-activity-goal-pending");

/// The goal popover with no goal.
pub(crate) const NO_GOAL: Msg = msg("chat-activity-no-goal");
/// The goal popover on a Harness that never reports a goal.
pub(crate) const NO_GOAL_UNKNOWN: Msg = msg("chat-activity-no-goal-unknown");
/// The label of Clear where the goal can't be seen: it names what it clears.
pub(crate) const CLEAR_GOAL: Msg = msg("chat-activity-clear-goal");
/// Clear's tooltip where the goal can't be seen: it still sends the clear.
pub(crate) const CLEAR_UNKNOWN_TIP: Msg = msg("chat-activity-clear-unknown-tip");
/// The Set goal button's tooltip.
pub(crate) const SET_GOAL_TIP: Msg = msg("chat-activity-set-goal-tip");
/// The editor's title over a goal that exists.
pub(crate) const EDIT_TITLE: Msg = msg("chat-activity-edit-title");
/// The Save button's tooltip.
pub(crate) const SAVE_TIP: Msg = msg("chat-activity-save-tip");

/// The goal editor.
pub(crate) const EDITOR_OBJECTIVE_PLACEHOLDER: Msg =
    msg("chat-activity-editor-objective-placeholder");
/// The budget field's label.
pub(crate) const BUDGET: Msg = msg("chat-activity-budget");
/// The budget field's placeholder.
pub(crate) const BUDGET_PLACEHOLDER: Msg = msg("chat-activity-budget-placeholder");
/// The budget field's unit, after its digits.
pub(crate) const TOKENS_UNIT: Msg = msg("chat-activity-tokens-unit");
/// Save the goal.
pub(crate) const SAVE: Msg = msg("chat-activity-save");
/// Back out of the editor.
pub(crate) const CANCEL: Msg = msg("chat-activity-cancel");
/// The empty-objective message.
pub(crate) const OBJECTIVE_REQUIRED: Msg = msg("chat-activity-objective-required");
/// The not-a-number message.
pub(crate) const BUDGET_INVALID: Msg = msg("chat-activity-budget-invalid");

/// Usage of a goal: Claude's iterations.
pub(crate) fn iterations(count: u32) -> String {
    tr_with("chat-activity-iterations", &[("count", count.into())])
}

/// Usage of a goal: Codex's tokens against its budget.
pub(crate) fn tokens(used: u64, budget: Option<u64>) -> String {
    budget.map_or_else(
        || tr_with("chat-activity-tokens", &[("used", compact(used).into())]),
        |budget| {
            tr_with(
                "chat-activity-tokens-of",
                &[
                    ("used", compact(used).into()),
                    ("budget", compact(budget).into()),
                ],
            )
        },
    )
}

/// A count in thousands and millions: `1.2k`, `10k`, `3.4M`.
pub(crate) fn compact(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=999_999 => tr_with(
            "chat-activity-compact-thousands",
            &[("number", tenths(count / 100).into())],
        ),
        _ => tr_with(
            "chat-activity-compact-millions",
            &[("number", tenths(count / 100_000).into())],
        ),
    }
}

/// `tenths` tenths of a unit as a number with one decimal, none when it
/// is whole.
fn tenths(tenths: u64) -> String {
    match tenths % 10 {
        0 => format!("{}", tenths / 10),
        fraction => format!(
            "{}{}{fraction}",
            tenths / 10,
            ensemblr_lang::current().decimal_separator()
        ),
    }
}

/// A duration of whole seconds: `32s`, `4m`, `1h 20m`.
pub(crate) fn elapsed(seconds: u64) -> String {
    match seconds {
        0..=59 => tr_with(
            "chat-activity-elapsed-seconds",
            &[("seconds", seconds.into())],
        ),
        60..=3_599 => tr_with(
            "chat-activity-elapsed-minutes",
            &[("minutes", (seconds / 60).into())],
        ),
        _ => match seconds / 60 % 60 {
            0 => tr_with(
                "chat-activity-elapsed-hours",
                &[("hours", (seconds / 3_600).into())],
            ),
            minutes => tr_with(
                "chat-activity-elapsed-hours-minutes",
                &[
                    ("hours", (seconds / 3_600).into()),
                    ("minutes", minutes.into()),
                ],
            ),
        },
    }
}

/// A kind of background work, as a word.
pub(crate) fn kind(kind: &BackgroundKind) -> String {
    match kind {
        BackgroundKind::Subagent => tr("chat-activity-kind-subagent").to_owned(),
        BackgroundKind::Shell => tr("chat-activity-kind-shell").to_owned(),
        BackgroundKind::Monitor => tr("chat-activity-kind-monitor").to_owned(),
        BackgroundKind::Workflow => tr("chat-activity-kind-workflow").to_owned(),
        BackgroundKind::McpTask => tr("chat-activity-kind-mcp-task").to_owned(),
        BackgroundKind::Other(word) => capitalised(word),
    }
}

/// A task's state, as a word.
pub(crate) fn state(status: BackgroundStatus) -> &'static str {
    match status {
        BackgroundStatus::Running => tr("chat-activity-state-running"),
        BackgroundStatus::Paused => tr("chat-activity-state-paused"),
        BackgroundStatus::Stopping => tr("chat-activity-state-stopping"),
    }
}

/// A task's state after contact was lost: what it was last seen doing.
pub(crate) fn state_stale(status: BackgroundStatus) -> &'static str {
    match status {
        BackgroundStatus::Running => tr("chat-activity-state-stale-last-seen-running"),
        BackgroundStatus::Paused => tr("chat-activity-state-stale-last-seen-paused"),
        BackgroundStatus::Stopping => tr("chat-activity-state-stale-last-seen-stopping"),
    }
}

/// The tool a task ran last.
pub(crate) fn last_tool(tool: &str) -> String {
    tr_with("chat-activity-last-tool", &[("tool", tool.into())])
}

/// No output has arrived.
pub(crate) const NO_OUTPUT: Msg = msg("chat-activity-no-output");
/// The task has no output to read.
pub(crate) const NO_OUTPUT_KIND: Msg = msg("chat-activity-no-output-kind");
/// The tail is loading for the first time.
pub(crate) const LOADING_OUTPUT: Msg = msg("chat-activity-loading-output");
/// The Harness can't read output.
pub(crate) const NO_READ: Msg = msg("chat-activity-no-read");
/// Nothing is selected.
pub(crate) const SELECT_A_TASK: Msg = msg("chat-activity-select-a-task");

/// Opens a task's output tail.
pub(crate) const SHOW_OUTPUT: Msg = msg("chat-activity-show-output");

/// The tail was cut: how much shows of how much was written, or only that
/// there was more when `total` isn't past `shown`, since then the Harness
/// didn't say how much.
pub(crate) fn cut(shown: u64, total: u64) -> String {
    if total <= shown {
        return tr("chat-activity-cut-unknown").to_owned();
    }
    tr_with(
        "chat-activity-cut",
        &[
            ("shown", bytes(shown).into()),
            ("total", bytes(total).into()),
        ],
    )
}

/// A size in bytes: `812 B`, `8 KB`, `2.4 MB`.
pub(crate) fn bytes(count: u64) -> String {
    match count {
        0..=1_023 => tr_with("chat-activity-bytes", &[("count", count.into())]),
        1_024..=1_048_575 => tr_with(
            "chat-activity-kilobytes",
            &[("number", tenths(count * 10 / 1_024).into())],
        ),
        _ => tr_with(
            "chat-activity-megabytes",
            &[("number", tenths(count * 10 / 1_048_576).into())],
        ),
    }
}

/// The Copy button.
pub(crate) const COPY: Msg = msg("chat-activity-copy");
/// The Copy button's tooltip.
pub(crate) const COPY_TIP: Msg = msg("chat-activity-copy-tip");
/// The Copy button while earlier output was discarded: it copies the
/// retained tail only.
pub(crate) const COPY_TAIL: Msg = msg("chat-activity-copy-tail");
/// [`COPY_TAIL`]'s tooltip: `kept` is the note on the cut ("Showing the
/// last 8 KB of 3 MB"). Its full stop is dropped, since the tooltip goes on
/// with a comma. A Chinese note ends in `。`; a Japanese one keeps it.
pub(crate) fn copy_tail_tip(kept: &str) -> String {
    let stop = match ensemblr_lang::current() {
        ensemblr_lang::Language::ChineseSimplified
        | ensemblr_lang::Language::ChineseTraditional => '。',
        _ => '.',
    };
    tr_with(
        "chat-activity-copy-tail-tip",
        &[("kept", kept.trim_end_matches(stop).into())],
    )
}
/// Why Copy is off.
pub(crate) const COPY_OFF: Msg = msg("chat-activity-copy-off");

/// Why a stop or a goal change is off: Ensemblr lost contact with the Harness.
pub(crate) const STALE_OFF: Msg = msg("chat-activity-stale-off");

/// A stale row's age: how long ago the task started, said so it cannot read
/// as how fresh the report is. `elapsed` is [`elapsed`]'s text.
pub(crate) fn started_ago(elapsed: &str) -> String {
    tr_with("chat-activity-started-ago", &[("elapsed", elapsed.into())])
}

/// The footer's short reason while contact is lost: Stop is off.
pub(crate) const STALE_STOP_NOTE: Msg = msg("chat-activity-stale-stop-note");

/// Why Stop is off: the task already ended.
pub(crate) const TASK_ENDED: Msg = msg("chat-activity-task-ended");

/// The Stop button.
pub(crate) const STOP: Msg = msg("chat-activity-stop");
/// The Stop button, while the stop is on its way.
pub(crate) const STOPPING: Msg = msg("chat-activity-stopping");
/// The Stop button's tooltip for the task called `name`: the turn and the
/// other tasks go on.
pub(crate) fn stop_tip(name: &str) -> String {
    tr_with("chat-activity-stop-tip", &[("name", name.into())])
}
/// Why Stop is off: the Harness stops no single task.
pub(crate) const NO_STOP_SUPPORT: Msg = msg("chat-activity-no-stop-support");
/// Why Stop is off: the task has no stop of its own.
pub(crate) const NO_STOP_TASK: Msg = msg("chat-activity-no-stop-task");
/// Why Stop is off: a sub-agent ends with its turn.
pub(crate) const NO_STOP_SUBAGENT: Msg = msg("chat-activity-no-stop-subagent");
/// Why Stop is off: it already runs.
pub(crate) const STOP_PENDING: Msg = msg("chat-activity-stop-pending");

/// The Harness declined the stop.
pub(crate) const STOP_REFUSED: Msg = msg("chat-activity-stop-refused");
/// The stop's reply never came.
pub(crate) const STOP_UNKNOWN: Msg = msg("chat-activity-stop-unknown");

/// A failure of a request from the strip, in a sentence.
pub(crate) fn failure(failure: &Failure) -> String {
    match failure {
        Failure::Unsupported => tr("chat-activity-failure-unsupported").to_owned(),
        Failure::SessionNotRunning { .. } => tr("chat-activity-failure-not-running").to_owned(),
        other => crate::strings::failures::refused(other),
    }
}

/// The popover list's keys for the selected task: ↑↓ and Esc always, ↵
/// where the task has an output still hidden, ⌫ where Stop is on, so the
/// hint never offers what the buttons below have off or what is done.
pub(crate) fn keys_hint(output: bool, stop: bool) -> String {
    let mut keys = vec![tr("chat-activity-key-select")];
    if output {
        keys.push(tr("chat-activity-key-show-output"));
    }
    if stop {
        keys.push(tr("chat-activity-key-stop"));
    }
    keys.push(tr("chat-activity-key-close"));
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

    #[test]
    fn a_chinese_cut_note_is_not_followed_by_a_comma() {
        let _language = ensemblr_lang::serial();
        for language in [
            ensemblr_lang::Language::ChineseSimplified,
            ensemblr_lang::Language::ChineseTraditional,
        ] {
            ensemblr_lang::set(language);
            let tip = super::copy_tail_tip(&super::cut(8_192, 3_000_000));
            assert!(!tip.contains("。，"), "{tip}");
        }
    }
}
