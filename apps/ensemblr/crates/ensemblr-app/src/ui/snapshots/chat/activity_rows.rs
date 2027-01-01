//! Phase 22's timeline and mark scenes (U2): the rows background work, a
//! goal and a command's output leave in the timeline (`activity-timeline-*`),
//! and the marks on the chat tabs and the Agents rows (`activity-marks-*`).

use ensemblr_client::{ActivityBrief, GoalStatus, SessionDetail, SessionState, SessionSummary};
use ensemblr_core::harness_activity::{BackgroundKind, BackgroundOutcome, BackgroundOutput};
use ensemblr_core::timeline::{BackgroundPhase, EntryKind, KeptRun, SessionNotice, TimelineSeq};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::surface::Surface;
use super::super::surfaces::surface;
use super::super::{Scene, scene};
use super::activity_strip::{CLAUDE, tasks, with_goal};
use super::composer::{app_with, chat_window, open_session, session};
use super::fixtures::{self, prompt, text};
use super::timeline::{idle_with, with_open};
use crate::model::chat::TabKey;
use crate::model::chat::timeline::Row;

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let mut scenes = vec![
        scene("activity-timeline-goal", goal),
        scene("activity-timeline-command-output", command_output),
        scene("activity-marks-tabs", tabs),
    ];
    scenes.extend(super::super::review::activity::scenes());
    scenes
}

/// The background work's rows, with the keyboard on the last one.
pub(in crate::ui::snapshots) fn surfaces() -> Vec<Surface> {
    vec![surface("activity-timeline-background", background, |d| {
        d.tab_to(FOCUSED_ROW);
    })]
}

/// Returns `kind` as entry `seq` of the first turn, a row of its own.
fn row(seq: u64, kind: EntryKind) -> Row {
    fixtures::alone(fixtures::entry(seq, 1, kind))
}

/// Returns the fixture description for the background task `id`.
fn background_title(id: &str) -> String {
    BACKGROUND_TITLES
        .iter()
        .find(|(task, _)| *task == id)
        .map_or_else(String::new, |(_, title)| (*title).to_owned())
}

/// A background task's Started row.
fn started(seq: u64, id: &str, kind: BackgroundKind) -> Row {
    row(
        seq,
        EntryKind::Background {
            id: id.to_owned(),
            description: background_title(id),
            run: None,
            kind,
            phase: BackgroundPhase::Started,
        },
    )
}

/// A background task's Ended row, with what was `kept` of it; `None` for one
/// recorded before anything was.
fn ended(
    (seq, id): (u64, &str),
    kind: BackgroundKind,
    (outcome, said): (BackgroundOutcome, &str),
    kept: Option<KeptRun>,
) -> Row {
    row(
        seq,
        EntryKind::Background {
            id: id.to_owned(),
            description: background_title(id),
            run: None,
            kind,
            phase: BackgroundPhase::Ended {
                outcome,
                summary: said.to_owned(),
                kept: kept.map(Box::new),
            },
        },
    )
}

/// What was kept of a run of `command` that took `secs` and left `exit`,
/// without its output.
fn ran(command: &str, secs: u64, exit: i32) -> KeptRun {
    KeptRun {
        command: Some(command.to_owned()),
        exit_code: Some(exit),
        duration_ms: Some(secs * 1_000),
        output: None,
    }
}

/// The end of a test run's output, of which the start was cut.
fn suite_output() -> BackgroundOutput {
    let passes = (1..=14).fold(String::new(), |log, n| {
        format!("{log}        PASS [   0.0{n:02}s] parser::tests::case_{n}\n")
    });
    BackgroundOutput {
        text: format!("{passes}\n     Summary [   9.412s] 765 tests run: 765 passed, 1 skipped\n"),
        total_bytes: 61_440,
        truncated: true,
    }
}

/// A tool call for the rows' icons and words to line up with, every kind
/// started, and each way an end reads: as it was recorded before anything was
/// kept of it, failed with a reason, open with output and without it, failed
/// with an exit code and stopped. The last four show at the smallest window.
fn background_rows() -> Vec<Row> {
    let shell = || BackgroundKind::Shell;
    vec![
        prompt(1, 1, "Run the suite in the background and watch the build."),
        started(2, "b1", shell()),
        started(3, "b2", BackgroundKind::Monitor),
        started(4, "b3", BackgroundKind::Workflow),
        started(5, "b4", BackgroundKind::Other("remote".to_owned())),
        started(6, "b5", BackgroundKind::McpTask),
        ended(
            (7, "b5"),
            BackgroundKind::McpTask,
            (BackgroundOutcome::Completed, "Indexed 4,120 files"),
            None,
        ),
        ended(
            (8, "b3"),
            BackgroundKind::Workflow,
            (
                BackgroundOutcome::Failed,
                "Step 3 of 5 stopped after the lint gate\nrejected the change",
            ),
            Some(KeptRun::default()),
        ),
        fixtures::tool_call(
            9,
            1,
            "Bash",
            serde_json::json!({"command": "git status --short"}),
            &[fixtures::result(10, "")],
        ),
        ended(
            (OPEN[0].0, "b1"),
            shell(),
            (BackgroundOutcome::Completed, ""),
            Some(KeptRun {
                output: Some(suite_output()),
                ..ran("cargo nextest run -p parser --no-fail-fast", 72, 0)
            }),
        ),
        ended(
            (OPEN[1].0, "b4"),
            BackgroundKind::Other("remote".to_owned()),
            (BackgroundOutcome::Completed, ""),
            Some(KeptRun::default()),
        ),
        ended(
            (13, "b6"),
            shell(),
            (BackgroundOutcome::Failed, ""),
            Some(ran("just build", 341, 101)),
        ),
        ended(
            (14, "b2"),
            BackgroundKind::Monitor,
            (BackgroundOutcome::Stopped, ""),
            Some(KeptRun {
                duration_ms: Some(3_900_000),
                ..KeptRun::default()
            }),
        ),
    ]
}

/// The rows of the background scene that are open: one with output and one
/// without it.
const OPEN: [TimelineSeq; 2] = [TimelineSeq(11), TimelineSeq(12)];

/// What the row the keyboard is on is probed as: the last one.
const FOCUSED_ROW: &str = "background-end-14";

/// The background rows, two of them open, in a turn that still runs, so the
/// tool call shows beside them.
fn background(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with_open(
        SessionState::Running,
        (background_rows(), &OPEN),
        chrome,
        window,
        cx,
    )
}

/// What the background scene's tasks were called.
const BACKGROUND_TITLES: &[(&str, &str)] = &[
    ("b1", "Run the parser tests"),
    ("b2", "Watch the build log"),
    ("b3", "Deploy the preview"),
    ("b4", "Sync the cache"),
    ("b5", "Index the repository"),
    (
        "b6",
        "Build every crate of the workspace for release with debug info and the snapshot feature on, then pack both apps",
    ),
];

/// A goal notice row.
fn notice(seq: u64, notice: SessionNotice) -> Row {
    row(
        seq,
        EntryKind::Notice {
            notice,
            detail: None,
        },
    )
}

/// The five goal notices, one with a long objective.
fn goal(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = vec![
        prompt(1, 1, "Work toward the goal until the benchmarks pass."),
        notice(
            2,
            SessionNotice::GoalSet {
                objective: "Bring cold start under 400 ms with fifty agents streaming, and keep every frame under 16 ms while the Board is open".to_owned(),
            },
        ),
        text(3, 1, "Starting with the sidebar's allocations."),
        notice(4, SessionNotice::GoalPaused),
        notice(5, SessionNotice::GoalResumed),
        notice(6, SessionNotice::GoalReached),
        notice(7, SessionNotice::GoalCleared),
    ];
    idle_with(rows, chrome, window, cx)
}

/// What `/usage` and `/changes` printed, short and long, and one with no
/// command named. Returns the idle timeline scene, built in `window` with
/// the supplied `chrome` through `cx`.
fn command_output(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let long = (1..=40)
        .map(|n| format!("- `crates/app/src/file{n}.rs`: {n} lines changed"))
        .collect::<Vec<_>>()
        .join("\n");
    let printed = |seq, turn, command: Option<&str>, markdown: String| {
        fixtures::alone(fixtures::entry(
            seq,
            turn,
            EntryKind::CommandOutput {
                command: command.map(str::to_owned),
                markdown,
            },
        ))
    };
    let rows = vec![
        prompt(1, 1, "/usage"),
        printed(
            2,
            1,
            Some("usage"),
            "**Session** 64,210 of 200,000 tokens\n\n| Window | Used |\n| --- | --- |\n| 5 hours | 41% |\n| Week | 12% |".to_owned(),
        ),
        prompt(3, 2, "/changes"),
        printed(4, 2, Some("changes"), long),
        printed(5, 2, None, "Nothing to report.".to_owned()),
    ];
    idle_with(rows, chrome, window, cx)
}

/// A summary carrying `background` tasks and a `goal`.
fn busy(
    n: u128,
    name: &str,
    state: SessionState,
    background: u16,
    goal: Option<GoalStatus>,
) -> SessionSummary {
    SessionSummary {
        activity: ActivityBrief {
            background,
            goal,
            stale: false,
        },
        ..session(n, name, state, 0)
    }
}

/// The strip with each combination of mark: tasks and a goal, a goal alone,
/// many tasks, a paused goal (no mark) and a long name beside a mark.
fn tabs(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let active = Some(GoalStatus::Active);
    let sessions = vec![
        busy(
            1,
            "Fix the dock height",
            SessionState::Idle,
            2,
            active.clone(),
        ),
        busy(2, "Review the diff", SessionState::Running, 0, None),
        busy(3, "Bench the switch time", SessionState::Idle, 12, None),
        busy(4, "Release notes", SessionState::Idle, 0, active.clone()),
        busy(
            5,
            "Paused goal shows nothing",
            SessionState::Idle,
            0,
            Some(GoalStatus::Paused),
        ),
        busy(
            6,
            "Snapshot harness at every size and both chromes",
            SessionState::Idle,
            3,
            active,
        ),
    ];
    let app = app_with(sessions, TabKey::Session(open_session()), None);
    let activity = with_goal(tasks(2, CLAUDE), GoalStatus::Active, true);
    chat_window(
        app,
        Some(SessionDetail {
            activity,
            ..SessionDetail::default()
        }),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}
