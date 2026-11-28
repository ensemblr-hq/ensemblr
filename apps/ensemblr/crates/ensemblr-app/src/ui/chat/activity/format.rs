//! What the strip and its popovers say about the data, as plain values the
//! views draw: no GPUI here, so each rule is tested on its own.

use std::collections::BTreeMap;

use ensemblr_client::{
    BackgroundKind, BackgroundStatus, BackgroundTask, BackgroundTaskView, GoalView,
    SessionCapabilities, StopProblem,
};

use crate::state::chat::activity::StopRequest;
use crate::strings::chat::activity as words;

/// What a task's Stop button is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StopControl {
    /// It stops the task.
    Available,
    /// The stop is on its way.
    Stopping,
    /// It can't, for this reason.
    Off(&'static str),
}

/// What a task's output area holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum OutputView {
    /// The kind of task has no output.
    NoOutput(&'static str),
    /// The Harness can't read output.
    Unsupported(&'static str),
    /// The user hasn't opened the output.
    Closed,
    /// The first read is on its way.
    Loading,
    /// The read failed, in a sentence.
    Failed(String),
    /// The read came back empty.
    Empty,
    /// The tail, and the note on a cut one.
    Text { text: String, note: Option<String> },
}

/// Which way a key moves the list's selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// Up one row.
    Up,
    /// Down one row.
    Down,
}

/// The goal's usage on one line: Claude's iterations, Codex's tokens and
/// elapsed time. `None` when the Harness reported none.
pub(super) fn goal_usage(goal: &GoalView) -> Option<String> {
    let parts: Vec<String> = [
        goal.iterations.map(words::iterations),
        goal.tokens_used
            .map(|used| words::tokens(used, goal.token_budget)),
        goal.elapsed_secs.map(words::elapsed),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// How long ago a task started, as the clock `now_ms` reads it; `None`
/// when the Harness gave no start.
pub(super) fn elapsed_since(started_at: Option<i64>, now_ms: u64) -> Option<String> {
    let started = u64::try_from(started_at?).ok()?;
    Some(words::elapsed(now_ms.saturating_sub(started) / 1_000))
}

/// What names a task in a row: its description, else its command, else
/// its kind.
pub(super) fn task_title(task: &BackgroundTask) -> String {
    [Some(&task.description), task.command.as_ref()]
        .into_iter()
        .flatten()
        .find(|text| !text.trim().is_empty())
        .map_or_else(|| words::kind(&task.kind), |text| text.trim().to_owned())
}

/// The line under a task's title: its summary, else its last tool, else
/// its command when the title is something else.
pub(super) fn task_line(task: &BackgroundTask) -> Option<String> {
    let summary = task.summary.as_ref().filter(|text| !text.trim().is_empty());
    let command = task
        .command
        .as_ref()
        .filter(|command| **command != task_title(task));
    summary
        .cloned()
        .or_else(|| task.last_tool.as_deref().map(words::last_tool))
        .or_else(|| command.cloned())
}

/// The icon of a kind of work, a path in the shared assets: the one table
/// the popover's rows and detail and the timeline's notices all read, so a
/// task looks the same wherever it appears.
pub(crate) const fn kind_icon(kind: &BackgroundKind) -> &'static str {
    match kind {
        BackgroundKind::Subagent => "icons/bot.svg",
        BackgroundKind::Shell => "icons/terminal.svg",
        BackgroundKind::Monitor => "icons/monitor.svg",
        BackgroundKind::Workflow => "icons/list-tree.svg",
        BackgroundKind::McpTask => "icons/plug.svg",
        BackgroundKind::Other(_) => "icons/box.svg",
    }
}

/// Whether a task is stopping, as the daemon says or as the user just
/// asked.
pub(super) fn is_stopping(view: &BackgroundTaskView, request: Option<&StopRequest>) -> bool {
    view.task.status == BackgroundStatus::Stopping || matches!(request, Some(StopRequest::Pending))
}

/// What the task's Stop is: on, on its way, or off with its reason.
pub(super) fn stop_control(
    view: &BackgroundTaskView,
    capabilities: SessionCapabilities,
    request: Option<&StopRequest>,
    stale: bool,
) -> StopControl {
    if is_stopping(view, request) {
        StopControl::Stopping
    } else if stale {
        StopControl::Off(words::STALE_OFF.get())
    } else if !capabilities.stop_background {
        StopControl::Off(words::NO_STOP_SUPPORT.get())
    } else if !view.task.can_stop {
        StopControl::Off(if view.task.kind == BackgroundKind::Subagent {
            words::NO_STOP_SUBAGENT.get()
        } else {
            words::NO_STOP_TASK.get()
        })
    } else {
        StopControl::Available
    }
}

/// What to say about a stop that didn't go through: the daemon's verdict
/// first, then the failure of the request itself.
pub(super) fn stop_note(
    view: &BackgroundTaskView,
    request: Option<&StopRequest>,
) -> Option<String> {
    match (&view.stop_problem, request) {
        (Some(StopProblem::Refused), _) => Some(words::STOP_REFUSED.get().to_owned()),
        (Some(StopProblem::OutcomeUnknown), _) => Some(words::STOP_UNKNOWN.get().to_owned()),
        (None, Some(StopRequest::Failed(failure))) => Some(words::failure(failure)),
        (None, _) => None,
    }
}

/// What the output area of `view` holds, from what the Session keeps.
pub(super) fn output_view(
    view: &BackgroundTaskView,
    capabilities: SessionCapabilities,
    shown: bool,
    read: &OutputRead<'_>,
) -> OutputView {
    if !view.task.has_output {
        return OutputView::NoOutput(if view.task.kind == BackgroundKind::Subagent {
            words::SUBAGENT_OUTPUT.get()
        } else {
            words::NO_OUTPUT_KIND.get()
        });
    }
    if !capabilities.read_output {
        return OutputView::Unsupported(words::NO_READ.get());
    }
    if !shown {
        return OutputView::Closed;
    }
    if let Some(failure) = read.failure {
        return OutputView::Failed(words::failure(failure));
    }
    match read.output {
        None => OutputView::Loading,
        Some(output) if output.text.is_empty() => OutputView::Empty,
        Some(output) => OutputView::Text {
            text: output.text.clone(),
            note: output
                .truncated
                .then(|| words::cut(output.text.len() as u64, output.total_bytes)),
        },
    }
}

/// What the Session has read of the selected task's output.
#[derive(Debug, Clone, Copy)]
pub(super) struct OutputRead<'a> {
    /// The last tail it got.
    pub(super) output: Option<&'a ensemblr_client::BackgroundOutput>,
    /// The failure of the last read, if it failed.
    pub(super) failure: Option<&'a ensemblr_client::Failure>,
}

/// The selection after `step` over `len` rows: none selected starts at the
/// first row, and the ends don't wrap.
pub(super) fn stepped(selected: Option<usize>, len: usize, step: Step) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (selected, step) {
        (None, _) => 0,
        (Some(at), Step::Up) => at.saturating_sub(1),
        (Some(at), Step::Down) => (at + 1).min(len - 1),
    })
}

/// The row of `id` among `tasks`.
pub(super) fn position(tasks: &[BackgroundTaskView], id: Option<&str>) -> Option<usize> {
    let id = id?;
    tasks.iter().position(|view| view.task.id == id)
}

/// How many of `tasks` run, how many are being stopped (as the daemon
/// says, or as the user just asked) and how many wait paused, so the strip
/// never calls a paused or a stopping task running.
pub(super) fn tally(tasks: &[BackgroundTaskView], stops: &BTreeMap<String, StopRequest>) -> Tally {
    tasks.iter().fold(Tally::default(), |mut tally, view| {
        if is_stopping(view, stops.get(&view.task.id)) {
            tally.stopping += 1;
        } else if view.task.status == BackgroundStatus::Paused {
            tally.paused += 1;
        } else {
            tally.running += 1;
        }
        tally
    })
}

/// What the strip counts of the background work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Tally {
    /// Tasks that run.
    pub(super) running: usize,
    /// Tasks whose stop is on its way.
    pub(super) stopping: usize,
    /// Tasks that wait paused.
    pub(super) paused: usize,
}

/// The notes in the popover that take height of its output box: the
/// one-line lost-contact banner and a stop's verdict. The cut tail's note
/// is not one: it shares the footer's line. The plan keeps them whole.
pub(super) fn notes_height(stale: bool, stop_note: bool) -> f32 {
    let banner = if stale { 34. } else { 0. };
    let stop = if stop_note { 26. } else { 0. };
    banner + stop
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{BackgroundOutput, Failure, GoalCapability, GoalStatus, TaskUsage};

    use super::*;

    fn task(id: &str) -> BackgroundTask {
        BackgroundTask {
            id: id.to_owned(),
            run_id: None,
            call: None,
            kind: BackgroundKind::Shell,
            description: String::new(),
            command: None,
            started_at: None,
            status: BackgroundStatus::Running,
            usage: Some(TaskUsage {
                tokens: 0,
                tool_uses: 0,
                duration_ms: 0,
            }),
            last_tool: None,
            summary: None,
            can_stop: true,
            has_output: true,
        }
    }

    fn view(task: BackgroundTask) -> BackgroundTaskView {
        BackgroundTaskView {
            run: "run-1".to_owned(),
            task,
            stop_problem: None,
        }
    }

    const CAPS: SessionCapabilities = SessionCapabilities {
        goal: GoalCapability::Native,
        stop_background: true,
        read_output: true,
        interrupt_spares_background: true,
    };

    #[test]
    fn the_tally_keeps_stopping_and_paused_tasks_out_of_running() {
        let mut stopping = task("a");
        stopping.status = BackgroundStatus::Stopping;
        let mut paused = task("b");
        paused.status = BackgroundStatus::Paused;
        let asked = task("c");
        let tasks = [view(stopping), view(paused), view(asked), view(task("d"))];
        let stops = BTreeMap::from([("c".to_owned(), StopRequest::Pending)]);
        assert_eq!(
            tally(&tasks, &stops),
            Tally {
                running: 1,
                stopping: 2,
                paused: 1
            }
        );
        let counted = tally(&tasks, &stops);
        assert_eq!(counted.running + counted.stopping + counted.paused, 4);
    }

    #[test]
    fn a_goals_usage_joins_what_the_harness_reported() {
        let goal = GoalView {
            objective: "Ship it".to_owned(),
            status: GoalStatus::Active,
            iterations: None,
            last_reason: None,
            tokens_used: Some(1_200),
            token_budget: Some(10_000),
            elapsed_secs: Some(95),
        };
        assert_eq!(
            goal_usage(&goal).as_deref(),
            Some("1.2k of 10k tokens · 1m")
        );
        let claude = GoalView {
            iterations: Some(3),
            tokens_used: None,
            token_budget: None,
            elapsed_secs: None,
            ..goal
        };
        assert_eq!(goal_usage(&claude).as_deref(), Some("3 iterations"));
    }

    #[test]
    fn a_goal_with_no_usage_says_nothing() {
        let goal = GoalView {
            objective: "Ship it".to_owned(),
            status: GoalStatus::Active,
            iterations: None,
            last_reason: None,
            tokens_used: None,
            token_budget: None,
            elapsed_secs: None,
        };
        assert_eq!(goal_usage(&goal), None);
    }

    #[test]
    fn elapsed_time_counts_from_the_start_and_never_goes_negative() {
        assert_eq!(elapsed_since(Some(1_000), 33_000).as_deref(), Some("32s"));
        assert_eq!(elapsed_since(Some(5_000), 1_000).as_deref(), Some("0s"));
        assert_eq!(elapsed_since(None, 1_000), None);
        assert_eq!(elapsed_since(Some(-1), 1_000), None);
    }

    #[test]
    fn a_task_is_named_by_description_then_command_then_kind() {
        let mut shell = task("a");
        assert_eq!(task_title(&shell), "Shell");
        shell.command = Some("cargo test".to_owned());
        assert_eq!(task_title(&shell), "cargo test");
        shell.description = "Run the tests".to_owned();
        assert_eq!(task_title(&shell), "Run the tests");
        assert_eq!(task_line(&shell).as_deref(), Some("cargo test"));
        shell.last_tool = Some("Bash".to_owned());
        assert_eq!(task_line(&shell).as_deref(), Some("Last tool: Bash"));
        shell.summary = Some("2 of 5 passed".to_owned());
        assert_eq!(task_line(&shell).as_deref(), Some("2 of 5 passed"));
    }

    #[test]
    fn stop_is_off_with_its_reason_when_it_cannot_run() {
        let mut subagent = view(task("a"));
        subagent.task.can_stop = false;
        assert_eq!(
            stop_control(&subagent, CAPS, None, false),
            StopControl::Off(words::NO_STOP_TASK.get())
        );
        let none = SessionCapabilities {
            stop_background: false,
            ..CAPS
        };
        assert_eq!(
            stop_control(&view(task("a")), none, None, false),
            StopControl::Off(words::NO_STOP_SUPPORT.get())
        );
        assert_eq!(
            stop_control(&view(task("a")), CAPS, None, false),
            StopControl::Available
        );
    }

    #[test]
    fn stop_is_off_while_contact_is_lost() {
        assert_eq!(
            stop_control(&view(task("a")), CAPS, None, true),
            StopControl::Off(words::STALE_OFF.get())
        );
    }

    #[test]
    fn stop_reads_stopping_from_the_daemon_or_from_the_users_own_request() {
        let mut stopping = view(task("a"));
        stopping.task.status = BackgroundStatus::Stopping;
        assert_eq!(
            stop_control(&stopping, CAPS, None, false),
            StopControl::Stopping
        );
        assert_eq!(
            stop_control(&view(task("a")), CAPS, Some(&StopRequest::Pending), false),
            StopControl::Stopping
        );
    }

    #[test]
    fn the_daemons_stop_verdict_outranks_the_requests_own_failure() {
        let mut refused = view(task("a"));
        refused.stop_problem = Some(StopProblem::Refused);
        let failed = StopRequest::Failed(Failure::Unsupported);
        assert_eq!(
            stop_note(&refused, Some(&failed)).as_deref(),
            Some(words::STOP_REFUSED.get())
        );
        assert_eq!(
            stop_note(&view(task("a")), Some(&failed)).as_deref(),
            Some("This Harness doesn't support that.")
        );
        assert_eq!(stop_note(&view(task("a")), None), None);
    }

    #[test]
    fn output_says_why_there_is_none_before_it_says_anything_else() {
        let mut quiet = view(task("a"));
        quiet.task.has_output = false;
        let read = OutputRead {
            output: None,
            failure: None,
        };
        assert_eq!(
            output_view(&quiet, CAPS, true, &read),
            OutputView::NoOutput(words::NO_OUTPUT_KIND.get())
        );
        let blind = SessionCapabilities {
            read_output: false,
            ..CAPS
        };
        assert_eq!(
            output_view(&view(task("a")), blind, true, &read),
            OutputView::Unsupported(words::NO_READ.get())
        );
        assert_eq!(
            output_view(&view(task("a")), CAPS, false, &read),
            OutputView::Closed
        );
        assert_eq!(
            output_view(&view(task("a")), CAPS, true, &read),
            OutputView::Loading
        );
    }

    #[test]
    fn output_notes_a_cut_tail_and_keeps_an_empty_one_apart() {
        let empty = BackgroundOutput::default();
        let cut = BackgroundOutput {
            text: "tail".to_owned(),
            total_bytes: 12_288,
            truncated: true,
        };
        let one = view(task("a"));
        assert_eq!(
            output_view(
                &one,
                CAPS,
                true,
                &OutputRead {
                    output: Some(&empty),
                    failure: None
                }
            ),
            OutputView::Empty
        );
        assert_eq!(
            output_view(
                &one,
                CAPS,
                true,
                &OutputRead {
                    output: Some(&cut),
                    failure: None
                }
            ),
            OutputView::Text {
                text: "tail".to_owned(),
                note: Some("Showing the last 4 B of 12 KB.".to_owned())
            }
        );
    }

    #[test]
    fn a_failed_read_shows_its_sentence() {
        let failure = Failure::Refused;
        assert_eq!(
            output_view(
                &view(task("a")),
                CAPS,
                true,
                &OutputRead {
                    output: None,
                    failure: Some(&failure)
                }
            ),
            OutputView::Failed("The Harness refused the request.".to_owned())
        );
    }

    #[test]
    fn the_selection_steps_without_wrapping() {
        assert_eq!(stepped(None, 3, Step::Down), Some(0));
        assert_eq!(stepped(None, 3, Step::Up), Some(0));
        assert_eq!(stepped(Some(0), 3, Step::Up), Some(0));
        assert_eq!(stepped(Some(1), 3, Step::Down), Some(2));
        assert_eq!(stepped(Some(2), 3, Step::Down), Some(2));
        assert_eq!(stepped(Some(0), 0, Step::Down), None);
    }

    #[test]
    fn a_selected_id_finds_its_row() {
        let tasks = [view(task("a")), view(task("b"))];
        assert_eq!(position(&tasks, Some("b")), Some(1));
        assert_eq!(position(&tasks, Some("z")), None);
        assert_eq!(position(&tasks, None), None);
    }
}
