//! Phase 22's timeline and mark scenes (U2): the rows background work, a
//! goal and a command's output leave in the timeline (`activity-timeline-*`),
//! and the marks on the chat tabs and the Agents rows (`activity-marks-*`).

use std::sync::Arc;

use ensemblr_client::{ActivityBrief, GoalStatus, SessionDetail, SessionState, SessionSummary};
use ensemblr_core::harness_activity::{BackgroundKind, BackgroundOutcome};
use ensemblr_core::timeline::{BackgroundPhase, EntryKind, SessionNotice};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::{Chromes, Scene};
use super::activity_strip::{CLAUDE, tasks, with_goal};
use super::composer::{app_with, chat_window, open_session, session};
use super::fixtures::{self, prompt, text};
use super::timeline::idle_with;
use crate::model::chat::TabKey;
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;

/// A scene rendered at every size in both chromes.
///
/// # Arguments
/// `name` is the scene's name; `build` builds its view.
///
/// # Returns
/// The scene.
fn both_sizes_scene(
    name: &'static str,
    build: fn(Chrome, &mut Window, &mut App) -> AnyView,
) -> Scene {
    Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    }
}

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let mut scenes = vec![
        both_sizes_scene("activity-timeline-background", background),
        both_sizes_scene("activity-timeline-goal", goal),
        both_sizes_scene("activity-timeline-command-output", command_output),
        both_sizes_scene("activity-marks-tabs", tabs),
    ];
    scenes.extend(super::super::review::activity::scenes());
    scenes
}

/// One entry as a row of its own.
fn row(seq: u64, kind: EntryKind) -> Row {
    Row::Entry(Arc::new(EntryRow {
        entry: fixtures::entry(seq, 1, kind),
        followers: Vec::new(),
        steps: Vec::new(),
    }))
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

/// A background task's Ended row.
fn ended(seq: u64, id: &str, kind: BackgroundKind, outcome: BackgroundOutcome, said: &str) -> Row {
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
            },
        },
    )
}

/// Every kind started, and each outcome an end can have.
fn background(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = vec![
        prompt(1, 1, "Run the suite in the background and watch the build."),
        started(2, "b1", BackgroundKind::Shell),
        started(3, "b2", BackgroundKind::Monitor),
        started(4, "b3", BackgroundKind::Workflow),
        started(5, "b4", BackgroundKind::Other("remote".to_owned())),
        started(6, "b5", BackgroundKind::McpTask),
        ended(
            7,
            "b1",
            BackgroundKind::Shell,
            BackgroundOutcome::Completed,
            "cargo nextest: 765 passed, 1 skipped",
        ),
        ended(
            8,
            "b2",
            BackgroundKind::Monitor,
            BackgroundOutcome::Stopped,
            "",
        ),
        ended(
            9,
            "b3",
            BackgroundKind::Workflow,
            BackgroundOutcome::Failed,
            "Step 3 of 5 exited with status 101 after the lint gate rejected the change",
        ),
        ended(
            10,
            "b4",
            BackgroundKind::Other("remote".to_owned()),
            BackgroundOutcome::Other("ended".to_owned()),
            "",
        ),
        text(
            11,
            1,
            "The suite passed; the workflow failed at the lint gate.",
        ),
    ];
    idle_with(rows, chrome, window, cx)
}

/// What the background scene's tasks were called.
const BACKGROUND_TITLES: &[(&str, &str)] = &[
    ("b1", "Run the parser tests"),
    ("b2", "Watch the build log"),
    ("b3", "Deploy the preview"),
    ("b4", "Sync the cache"),
    ("b5", "Index the repository"),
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
/// command named.
fn command_output(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let long = (1..=40)
        .map(|n| format!("- `crates/app/src/file{n}.rs`: {n} lines changed"))
        .collect::<Vec<_>>()
        .join("\n");
    let printed = |seq, turn, command: Option<&str>, markdown: String| {
        Row::Entry(Arc::new(EntryRow {
            entry: fixtures::entry(
                seq,
                turn,
                EntryKind::CommandOutput {
                    command: command.map(str::to_owned),
                    markdown,
                },
            ),
            followers: Vec::new(),
            steps: Vec::new(),
        }))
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
