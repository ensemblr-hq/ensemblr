//! The chat tabs' scenes of part C (phase 8): the strip in overflow with every mark, and renaming (B1–B2).

use ensemblr_client::{SessionDetail, SessionState, SessionSummary};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::{Chromes, Scene};
use super::composer::{app_with, chat_window, open_session, session, session_id};
use crate::model::chat::TabKey;

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("tabs-overflow", overflow),
        scene("tabs-rename", rename),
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
