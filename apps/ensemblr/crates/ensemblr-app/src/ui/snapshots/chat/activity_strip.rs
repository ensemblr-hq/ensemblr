//! The activity strip's scenes (phase 22, U1): no activity, a goal in each
//! Harness's words, background work of 1, 3 and 12 tasks, both halves, the
//! strip after contact was lost, each popover open, a stop on its way and
//! the goal editor.
//!
//! Each is the Main window on the crowded fixtures with the open Session's
//! detail carrying the activity, and the timeline's popover state set the
//! way the user's clicks set it.

use std::fmt::Write as _;

use ensemblr_client::{
    BackgroundKind, BackgroundOutput, BackgroundStatus, BackgroundTask, BackgroundTaskView,
    GoalCapability, GoalStatus, GoalView, SessionActivity, SessionCapabilities, SessionDetail,
    SessionState, SessionSummary, TaskUsage,
};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::composer::{
    MakeTimeline, app_with, chat_window, open_session, session, session_id, three_tabs,
    timeline_window, with_marks,
};
use super::fixtures::{NOW, kinds, tool_call};
use super::timeline::approval_with_activity;
use crate::model::chat::TabKey;
use crate::model::chat::timeline::Row;
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::snapshots::{Scene, scene};

/// What a Claude Code Session offers: a goal through its slash command, a
/// stop and the output of one task.
pub(super) const CLAUDE: SessionCapabilities = SessionCapabilities {
    goal_budget: false,
    goal: GoalCapability::SlashCommand,
    stop_background: true,
    move_to_background: true,
    read_output: true,
    interrupt_spares_background: false,
};

/// What a Codex Session offers: a native goal, a stop and the output of
/// its terminals.
const CODEX: SessionCapabilities = SessionCapabilities {
    goal_budget: true,
    goal: GoalCapability::Native,
    stop_background: true,
    move_to_background: false,
    read_output: true,
    interrupt_spares_background: true,
};

/// What a Muse Code Session offers: Codex's, without a token budget, and an
/// interrupt that stops its background work too.
const MUSE: SessionCapabilities = SessionCapabilities {
    goal_budget: false,
    interrupt_spares_background: false,
    ..CODEX
};

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene("activity-none", none),
        scene("activity-goal-claude-reported", goal_claude),
        scene("activity-goal-codex", goal_codex),
        scene("activity-goal-codex-paused", goal_codex_paused),
        scene("activity-goal-codex-budget", goal_codex_budget),
        scene("activity-background-1", background_1),
        scene("activity-background-3", background_3),
        scene("activity-background-12", background_12),
        scene("activity-both", both),
        scene("activity-stale", stale),
        scene("activity-popover-background", popover_background),
        scene("activity-popover-background-12", popover_background_12),
        scene("activity-popover-background-subagent", popover_subagent),
        scene("activity-popover-stopping", popover_stopping),
        scene("activity-popover-stale", popover_stale),
        scene("activity-popover-goal-claude-reported", popover_goal_claude),
        scene("activity-popover-goal-codex", popover_goal_codex),
        scene("activity-popover-goal-none", popover_goal_none),
        scene("activity-editor-codex", editor_codex),
        scene("activity-editor-muse", editor_muse),
        scene("activity-editor-empty", editor_empty),
        scene("activity-subagent-tab", subagent_tab),
        scene("activity-over-approval", over_approval),
    ]
}

/// A goal in `status`: Claude's iterations and last reason when `claude`,
/// else Codex's tokens against its budget and elapsed time.
fn goal(status: GoalStatus, claude: bool) -> GoalView {
    GoalView {
        objective: "Make every parser test pass and keep the public API unchanged".to_owned(),
        status,
        iterations: claude.then_some(4),
        last_reason: claude.then(|| "Two lexer tests still fail on unicode input".to_owned()),
        tokens_used: (!claude).then_some(12_400),
        token_budget: (!claude).then_some(50_000),
        elapsed_secs: (!claude).then_some(754),
    }
}

/// One task of the kind `at` cycles to, started `at + 1` minutes before
/// the frozen clock.
fn task(at: usize) -> BackgroundTaskView {
    let (kind, description, command, summary, last_tool) = match at % 6 {
        0 => (
            BackgroundKind::Shell,
            "Run the parser tests",
            Some("cargo nextest run -p ensemblr-parser"),
            Some("12 passed, 3 running"),
            None,
        ),
        1 => (
            BackgroundKind::Subagent,
            "Review the lexer changes for unicode handling",
            None,
            None,
            Some("Read"),
        ),
        2 => (
            BackgroundKind::Monitor,
            "Watch the build log for warnings",
            Some("tail -f target/build.log"),
            Some("No warnings yet"),
            None,
        ),
        3 => (
            BackgroundKind::Workflow,
            "Release checks",
            None,
            Some("Step 2 of 5: formatting"),
            None,
        ),
        4 => (
            BackgroundKind::McpTask,
            "Index the repository",
            None,
            Some("4,210 files indexed"),
            None,
        ),
        _ => (
            BackgroundKind::Other("remote".to_owned()),
            "Sync the cache with the build farm",
            None,
            None,
            None,
        ),
    };
    let subagent = kind == BackgroundKind::Subagent;
    let shellish = matches!(kind, BackgroundKind::Shell | BackgroundKind::Monitor);
    BackgroundTaskView {
        run: "run-1".to_owned(),
        task: BackgroundTask {
            id: format!("task-{at}"),
            run_id: None,
            call: subagent.then(|| format!("call-{at}")),
            kind,
            description: description.to_owned(),
            command: command.map(str::to_owned),
            started_at: Some(NOW - (i64::try_from(at).unwrap_or_default() + 1) * 60_000),
            status: if subagent {
                BackgroundStatus::Paused
            } else {
                BackgroundStatus::Running
            },
            usage: Some(TaskUsage {
                tokens: 1_800 + u64::try_from(at).unwrap_or_default() * 310,
                tool_uses: 6,
                duration_ms: 90_000,
            }),
            last_tool: last_tool.map(str::to_owned),
            summary: summary.map(str::to_owned),
            can_stop: !subagent,
            has_output: shellish,
        },
        stop_problem: None,
    }
}

/// `count` tasks cycling through the kinds, on a Harness with `capabilities`.
pub(super) fn tasks(count: usize, capabilities: SessionCapabilities) -> SessionActivity {
    SessionActivity {
        background: (0..count).map(task).collect(),
        capabilities,
        ..SessionActivity::default()
    }
}

/// A goal in `status` with `count` tasks beside it.
pub(super) fn with_goal(
    mut activity: SessionActivity,
    status: GoalStatus,
    claude: bool,
) -> SessionActivity {
    activity.goal = Some(goal(status, claude));
    activity.capabilities = if claude { CLAUDE } else { CODEX };
    activity
}

/// A goal alone, in `status`.
fn goal_only(status: GoalStatus, claude: bool) -> SessionActivity {
    with_goal(SessionActivity::default(), status, claude)
}

/// A short tail.
fn short_output() -> BackgroundOutput {
    let text = "running 12 tests\ntest lexer::tokens ... ok\ntest lexer::unicode ... ok\n\
        test parser::calls ... ok\ntest parser::edge_cases ... FAILED\n";
    BackgroundOutput {
        total_bytes: text.len() as u64,
        text: text.to_owned(),
        truncated: false,
    }
}

/// A tail that fills its 8 KiB and says earlier output was cut.
fn cut_output() -> BackgroundOutput {
    let mut text = String::new();
    let mut at = 0;
    while text.len() < 8 * 1024 {
        let _ = writeln!(text, "[{at:04}] compiled module parser::rules::r{at}");
        at += 1;
    }
    BackgroundOutput {
        total_bytes: 3 * 1024 * 1024,
        text,
        truncated: true,
    }
}

/// The Main window with `activity` on its open Session; `then` sets the
/// timeline's popover up.
pub(super) fn window_with(
    activity: SessionActivity,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<SessionTimeline>, &mut App),
) -> AnyView {
    window_with_rows(activity, Vec::new(), chrome, window, cx, then)
}

/// [`window_with`] over the crowded fixtures' rows and `extra` after them.
fn window_with_rows(
    activity: SessionActivity,
    extra: Vec<Row>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<SessionTimeline>, &mut App),
) -> AnyView {
    let app = with_marks(
        app_with(three_tabs(), TabKey::Session(open_session()), None),
        open_session(),
        &activity,
    );
    let detail = SessionDetail {
        activity,
        ..SessionDetail::default()
    };
    let build: MakeTimeline = Box::new(move |session, cx| {
        let rows = kinds().into_iter().chain(extra).collect();
        cx.new(|_| SessionTimeline::with_rows(session, rows, Vec::new(), Some(detail)))
    });
    timeline_window(app, Some(build), chrome, window, cx, |chat, _, _, cx| {
        let timeline = chat
            .read(cx)
            .current()
            .and_then(|tabs| tabs.read(cx).timeline().cloned());
        if let Some(timeline) = timeline {
            then(&timeline, cx);
        }
    })
}

/// The window with `activity` and nothing open.
fn closed(activity: SessionActivity, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    window_with(activity, chrome, window, cx, |_, _| {})
}

/// The window with `activity` and `popover` open.
fn opened(
    activity: SessionActivity,
    popover: ActivityPopover,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    window_with(activity, chrome, window, cx, move |timeline, cx| {
        timeline.update(cx, |timeline, cx| {
            timeline.set_activity_popover(Some(popover), cx);
        });
    })
}

/// The window with the background popover open on `task` and its `output`.
fn detailed(
    activity: SessionActivity,
    task: &'static str,
    output: Option<BackgroundOutput>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    detailed_over(activity, Vec::new(), task, output, (chrome, window), cx)
}

/// [`detailed`] over `extra` rows after the crowded fixtures'.
fn detailed_over(
    activity: SessionActivity,
    extra: Vec<Row>,
    task: &'static str,
    output: Option<BackgroundOutput>,
    (chrome, window): (Chrome, &mut Window),
    cx: &mut App,
) -> AnyView {
    window_with_rows(activity, extra, chrome, window, cx, move |timeline, cx| {
        timeline.update(cx, |timeline, cx| {
            timeline.seed_background_detail(task, output, cx);
        });
    })
}

/// No goal and no background work: no strip.
fn none(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    closed(SessionActivity::default(), chrome, window, cx)
}

/// A Claude goal as it would look if Claude Code reported one (Remote
/// Control, or a later CLI): iterations, no tokens. Claude Code 2.1.332
/// reports none to a local host, so a real Session shows no such goal yet.
fn goal_claude(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    closed(goal_only(GoalStatus::Active, true), chrome, window, cx)
}

/// Codex's goal at work, with its usage.
fn goal_codex(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    closed(goal_only(GoalStatus::Active, false), chrome, window, cx)
}

/// Codex's paused goal.
fn goal_codex_paused(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    closed(goal_only(GoalStatus::Paused, false), chrome, window, cx)
}

/// Codex's goal stopped on its token budget.
fn goal_codex_budget(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    closed(
        goal_only(GoalStatus::BudgetLimited, false),
        chrome,
        window,
        cx,
    )
}

/// One task running.
fn background_1(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    closed(tasks(1, CODEX), chrome, window, cx)
}

/// Three tasks of mixed kinds.
fn background_3(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    closed(tasks(3, CODEX), chrome, window, cx)
}

/// Twelve tasks.
fn background_12(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    closed(tasks(12, CODEX), chrome, window, cx)
}

/// Both halves.
fn both(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let activity = with_goal(tasks(3, CODEX), GoalStatus::Active, false);
    closed(activity, chrome, window, cx)
}

/// Contact lost: the goal as last reported and "Status unknown".
fn stale(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut activity = with_goal(tasks(3, CODEX), GoalStatus::Active, false);
    activity.stale = true;
    closed(activity, chrome, window, cx)
}

/// The list over a running shell's detail: its command and a short tail.
fn popover_background(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    detailed(
        tasks(3, CODEX),
        "task-0",
        Some(short_output()),
        chrome,
        window,
        cx,
    )
}

/// Twelve tasks: the list scrolls, the tail was cut.
fn popover_background_12(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    detailed(
        tasks(12, CODEX),
        "task-6",
        Some(cut_output()),
        chrome,
        window,
        cx,
    )
}

/// A Subagent launched by an `Agent` call the conversation holds: no
/// output, Stop says why it is off, and Show in conversation scrolls to the
/// call.
fn popover_subagent(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut activity = tasks(3, CODEX);
    activity.background[1].task.call = Some(LAUNCHING_CALL.to_owned());
    let launch = tool_call(
        LAUNCHING_SEQ,
        2,
        "Agent",
        serde_json::json!({ "description": "Review the lexer changes for unicode handling" }),
        &[],
    );
    detailed_over(activity, vec![launch], "task-1", None, (chrome, window), cx)
}

/// The entry number of the `Agent` call the sub-agent scene's task names.
const LAUNCHING_SEQ: u64 = 9_001;

/// The call id [`tool_call`] gives that entry.
const LAUNCHING_CALL: &str = "call-9001";

/// A shell whose stop is on its way.
fn popover_stopping(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut activity = tasks(3, CODEX);
    activity.background[0].task.status = BackgroundStatus::Stopping;
    detailed(activity, "task-0", Some(short_output()), chrome, window, cx)
}

/// Contact lost with the popover open: Stop is off and says why.
fn popover_stale(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut activity = tasks(3, CODEX);
    activity.stale = true;
    detailed(activity, "task-0", Some(short_output()), chrome, window, cx)
}

/// A Claude goal as it would look if Claude Code reported one: the status,
/// iterations, last reason, no Pause.
fn popover_goal_claude(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    opened(
        goal_only(GoalStatus::Active, true),
        ActivityPopover::Goal,
        chrome,
        window,
        cx,
    )
}

/// Codex's goal: tokens against the budget, Pause.
fn popover_goal_codex(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    opened(
        goal_only(GoalStatus::Active, false),
        ActivityPopover::Goal,
        chrome,
        window,
        cx,
    )
}

/// Claude Code reports no goal to a local host: the popover says so and
/// keeps Clear on.
fn popover_goal_none(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let activity = SessionActivity {
        capabilities: CLAUDE,
        ..SessionActivity::default()
    };
    opened(activity, ActivityPopover::Goal, chrome, window, cx)
}

/// The editor over Codex's goal: the objective and the token budget.
fn editor_codex(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    opened(
        goal_only(GoalStatus::Active, false),
        ActivityPopover::GoalEditor,
        chrome,
        window,
        cx,
    )
}

/// Returns the editor over Muse Code's goal, in `chrome` and `window`
/// through `cx`: the objective alone, since Muse takes no budget.
fn editor_muse(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let activity = goal_only(GoalStatus::Active, false);
    let activity = SessionActivity {
        capabilities: MUSE,
        goal: activity.goal.map(|goal| GoalView {
            token_budget: None,
            ..goal
        }),
        ..activity
    };
    opened(activity, ActivityPopover::GoalEditor, chrome, window, cx)
}

/// Set Goal… from no activity: the strip appears for the empty editor.
fn editor_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let activity = SessionActivity {
        capabilities: CLAUDE,
        ..SessionActivity::default()
    };
    opened(activity, ActivityPopover::GoalEditor, chrome, window, cx)
}

/// A sub-agent's tab: the strip over its read-only strip, with its own
/// goal-less background work and the popover closed.
fn subagent_tab(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let leaf = SessionSummary {
        depth: 1,
        ..session(4, "Read the renderer", SessionState::Running, 0)
    };
    let mut sessions = three_tabs();
    sessions.push(leaf);
    let activity = tasks(2, CODEX);
    let app = with_marks(
        app_with(sessions, TabKey::Session(session_id(4)), None),
        session_id(4),
        &activity,
    );
    let detail = SessionDetail {
        activity,
        ..SessionDetail::default()
    };
    chat_window(app, Some(detail), chrome, window, cx, |_, _, _, _| {})
}

/// The first permission request in the composer's place, the strip
/// staying over it with a goal and three tasks.
fn over_approval(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let activity = with_goal(tasks(3, CODEX), GoalStatus::Active, false);
    approval_with_activity(activity, chrome, window, cx)
}
