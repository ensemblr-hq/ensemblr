//! The chat tabs' scenes of part C (phase 8): the strip in overflow with every mark, and renaming (B1–B2);
//! and the Closed tabs button at rest and its list open (climb 3, round 12).

use ensemblr_client::{SessionDetail, SessionState, SessionSummary};
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::snapshots::{FROZEN_AT, SIZES};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::{Chromes, Scene};
use super::composer::{app_with, chat_window, open_session, session, session_id};
use crate::model::chat::TabKey;
use crate::state::app::AppState;
use crate::strings::chat::problems;

use super::fixtures;

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("tabs-running", running),
        scene("tabs-overflow", overflow),
        scene("tab-marks-failures", marks_failures),
        scene("tabs-rename", rename),
        scene("tabs-closed", closed),
        scene("tabs-closed-open", closed_open),
    ]
}

/// Fourteen tabs: every mark, unread ones in 600, long names cut short.
fn fourteen() -> Vec<SessionSummary> {
    let failed = |failure| SessionState::Failed { failure };
    let names: [(&str, SessionState, u32); 14] = [
        ("Fix the dock height", SessionState::Running, 0),
        ("Review the diff", SessionState::Idle, 4),
        (
            "Rate limit handling",
            failed(TurnFailure::RateLimit { resets_at: None }),
            1,
        ),
        ("Ask before git push", SessionState::AwaitingApproval, 1),
        (
            "Which layout for the Board",
            SessionState::AwaitingAnswer,
            1,
        ),
        ("Bench the switch time", SessionState::Idle, 0),
        (
            "Snapshot harness at every size and both chromes",
            SessionState::Running,
            0,
        ),
        (
            "Crash on resume",
            failed(TurnFailure::Crash { exit: Some(101) }),
            0,
        ),
        ("Release notes", SessionState::Idle, 2),
        ("Keyboard map", SessionState::Idle, 0),
        ("Tray icon on macOS", SessionState::Starting, 0),
        ("Settings search", SessionState::Idle, 0),
        ("Window frame on GNOME", SessionState::Idle, 3),
        ("Notification actions", SessionState::Idle, 0),
    ];
    names
        .into_iter()
        .zip(1u128..)
        .map(|((name, state, unread), n)| session(n, name, state, unread))
        .collect()
}

/// A running chat, Manager and Leaves side by side, one Leaf open, beside
/// an idle Leaf, one waiting on an approval and an idle chat.
fn running_tree() -> Vec<SessionSummary> {
    let tree = |n, name, state, depth, parent: Option<u128>| SessionSummary {
        depth,
        parent: parent.map(session_id),
        ..session(n, name, state, 0)
    };
    let busy = SessionState::Running;
    vec![
        tree(1, "Fix the dock height", busy, 0, None),
        tree(2, "Own the tab strip", busy, 1, Some(1)),
        tree(3, "Read the strip", busy, 2, Some(2)),
        tree(4, "Draw the badge", busy, 2, Some(2)),
        tree(5, "Check the menu", SessionState::Idle, 2, Some(2)),
        tree(
            6,
            "Ask before push",
            SessionState::AwaitingApproval,
            2,
            Some(2),
        ),
        tree(7, "Own the dock", busy, 1, Some(1)),
        tree(8, "Release notes", busy, 0, None),
        tree(9, "Keyboard map", SessionState::Idle, 0, None),
    ]
}

/// Running tabs keep their kind's icon under a spinner badge, in front and
/// behind.
fn running(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app_with(running_tree(), TabKey::Session(session_id(3)), None);
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}

/// B1: fourteen tabs, the open one the twelfth, "N more" open with the
/// tabs that didn't fit, each with its mark.
fn overflow(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let open = TabKey::Session(session_id(12));
    let app = app_with(fourteen(), open, None);
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |chat, _, window, cx| {
            if let Some(strip) = chat.read(cx).strip().cloned() {
                strip.update(cx, |strip, cx| strip.show_more(window, cx));
            }
        },
    )
}

/// One tab per kind of problem a Session can show: the failed turns, the
/// Harness that didn't start or resume, and a rate limit with a Continue
/// at reset armed.
fn failures() -> Vec<SessionSummary> {
    let failed = fixtures::errors::codes()
        .into_iter()
        .take(7)
        .map(|(failure, _)| {
            (
                problems::phrase(failure).to_owned(),
                SessionState::Failed { failure },
                None,
                None,
            )
        });
    let stuck = fixtures::errors::problems()
        .into_iter()
        .take(3)
        .map(|problem| {
            (
                problems::problem_phrase(problem.kind).to_owned(),
                SessionState::Idle,
                Some(problem),
                None,
            )
        });
    let armed = std::iter::once((
        "Waiting for the reset".to_owned(),
        SessionState::Failed {
            failure: TurnFailure::RateLimit { resets_at: None },
        },
        None,
        Some(fixtures::errors::armed(ContinueBy::User)),
    ));
    failed
        .chain(stuck)
        .chain(armed)
        .zip(1u128..)
        .map(|((name, state, problem, continue_at), n)| SessionSummary {
            problem,
            continue_at,
            ..session(n, &name, state, 0)
        })
        .collect()
}

/// The tab strip with a mark for every failure and start problem, the
/// armed one last.
fn marks_failures(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app_with(failures(), TabKey::Session(session_id(1)), None);
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |chat, _, window, cx| {
            if let Some(strip) = chat.read(cx).strip().cloned() {
                strip.update(cx, |strip, cx| strip.show_more(window, cx));
            }
        },
    )
}

/// B2: a tab's name edited in place.
fn rename(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app_with(
        fourteen().into_iter().take(4).collect(),
        TabKey::Session(open_session()),
        None,
    );
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |chat, _, window, cx| {
            if let Some(strip) = chat.read(cx).strip().cloned() {
                strip.update(cx, |strip, cx| {
                    strip.start_rename(session_id(2), window, cx);
                });
            }
        },
    )
}

/// Four open tabs, and seven closed ones, from four minutes to two days
/// ago, some with names too long for the list.
fn with_closed() -> AppState {
    let now = i64::try_from(FROZEN_AT).unwrap_or(i64::MAX);
    let closed = |n, name, ago: i64| SessionSummary {
        closed_at: Some(now - ago),
        ..session(n, name, SessionState::Closed, 0)
    };
    let sessions = fourteen()
        .into_iter()
        .take(4)
        .chain([
            closed(21, "Dataset sync rule", 2 * 86_400_000),
            closed(
                22,
                "Gated content UI (what the success redirect sends to HubSpot)",
                3 * 3_600_000,
            ),
            closed(23, "Bench the switch time", 4 * 60_000),
            closed(24, "Build plan: full product", 16 * 60_000),
            closed(25, "Resend: key, domain, DNS, Infisical", 23 * 60_000),
            closed(26, "Final DESIGN.md update", 56 * 60_000),
            closed(27, "Council code review r2: Codex", 95 * 60_000),
        ])
        .collect();
    app_with(sessions, TabKey::Session(open_session()), None)
}

/// The Closed tabs button at the strip's far right, at rest.
fn closed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    chat_window(
        with_closed(),
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}

/// Its list open: newest first, each with its icon, name, time and the
/// restore icon.
fn closed_open(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    chat_window(
        with_closed(),
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |chat, _, window, cx| {
            if let Some(strip) = chat.read(cx).strip().cloned() {
                strip.update(cx, |strip, cx| strip.show_closed(window, cx));
            }
        },
    )
}
