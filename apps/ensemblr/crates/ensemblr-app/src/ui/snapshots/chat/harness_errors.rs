//! The scenes of phase 23's U3: a Session whose Harness didn't start or
//! resume (the start block, each cause), a refused change in the composer's
//! strip, and the activity strip's live status (retrying, compacting, not
//! responding), each trigger alone and with its popover open.

use ensemblr_client::{LiveStatus, SessionActivity, SessionState, SessionSummary};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::activity_strip::window_with;
use super::composer::{
    MakeTimeline, app_with, chat_window, open_session, session, timeline_window,
};
use super::fixtures::errors;
use crate::model::chat::TabKey;
use crate::model::chat::echo::EchoState;
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::snapshots::{Chromes, Scene};

/// The open Session of a start-block scene: the `index`th problem of
/// [`errors::problems`] on its summary.
fn failed(index: usize) -> SessionSummary {
    SessionSummary {
        problem: errors::problems().into_iter().nth(index),
        ..session(1, "Fix the dock height", SessionState::Idle, 0)
    }
}

/// The Main window whose open Session is `summary`, over the crowded rows
/// or, with `rows` false, over none: a Session with no turns yet. With
/// `sent` the user's last send failed, so Retry has a message to send; with
/// it false nothing was sent and the block offers no Retry.
fn block(
    summary: SessionSummary,
    (rows, sent): (bool, bool),
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut app = app_with(vec![summary], TabKey::Session(open_session()), None);
    if sent {
        let chat = app.chat_mut();
        let prompt_id = crate::model::chat::echo::new_prompt_id();
        let id = chat.echo(
            TabKey::Session(open_session()),
            super::fixtures::echoed_message(),
            (prompt_id, EchoState::Sending),
        );
        chat.set_echo(
            id,
            EchoState::Failed("Claude Code didn't start.".to_owned()),
        );
    }
    let build: MakeTimeline = Box::new(move |session, cx| {
        let rows = if rows {
            super::fixtures::kinds()
        } else {
            Vec::new()
        };
        cx.new(|_| SessionTimeline::with_rows(session, rows, Vec::new(), None))
    });
    timeline_window(app, Some(build), chrome, window, cx, |_, _, _, _| {})
}

/// A scene function of the start block on problem `$index`.
macro_rules! block_scene {
    ($name:ident, $index:expr, $rows:expr, $sent:expr) => {
        fn $name(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
            block(failed($index), ($rows, $sent), chrome, window, cx)
        }
    };
}

block_scene!(start_signed_out, 0, true, true);
block_scene!(start_directory, 1, true, true);
block_scene!(start_program, 2, true, true);
block_scene!(start_exit, 3, true, true);
block_scene!(start_handshake, 4, true, true);
block_scene!(resume_not_found, 5, true, false);
block_scene!(resume_refused, 6, true, true);
block_scene!(start_no_turns, 3, false, false);

/// The composer after the Harness refused a model change: the strip names
/// it, carries the Harness's words as a tooltip and offers the picker.
fn change_refused(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app_with(
        vec![session(1, "Fix the dock height", SessionState::Idle, 0)],
        TabKey::Session(open_session()),
        None,
    );
    chat_window(app, None, chrome, window, cx, |_, composer, _, cx| {
        if let Some(composer) = composer {
            composer.read(cx).state().clone().update(cx, |state, cx| {
                state.show_refusal(
                    (
                        "Codex didn't take the model gpt-x.",
                        Some("The model gpt-x isn't offered on this account."),
                    ),
                    true,
                    cx,
                );
            });
        }
    })
}

/// The window with live `status` on its open Session, its popover open
/// when `open`.
fn status(
    status: LiveStatus,
    open: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let activity = SessionActivity {
        status: Some(status),
        ..SessionActivity::default()
    };
    window_with(activity, chrome, window, cx, move |timeline, cx| {
        if open {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(Some(ActivityPopover::Status), cx);
            });
        }
    })
}

/// The `index`th status of [`errors::statuses`].
fn nth(index: usize) -> LiveStatus {
    errors::statuses()
        .into_iter()
        .nth(index)
        .unwrap_or(LiveStatus::Compacting)
}

/// A scene function of the live status at `$index`, its popover open or not.
macro_rules! status_scene {
    ($name:ident, $index:expr, $open:expr) => {
        fn $name(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
            status(nth($index), $open, chrome, window, cx)
        }
    };
}

status_scene!(retrying, 0, false);
status_scene!(retrying_bare, 1, false);
status_scene!(compacting, 2, false);
status_scene!(unresponsive, 3, false);
status_scene!(retrying_popover, 0, true);
status_scene!(unresponsive_popover, 3, true);

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("chat-start-failed-signed-out", start_signed_out),
        scene("chat-start-failed-directory", start_directory),
        scene("chat-start-failed-program", start_program),
        scene("chat-start-failed-exit", start_exit),
        scene("chat-start-failed-handshake", start_handshake),
        scene("chat-start-failed-no-turns", start_no_turns),
        scene("chat-resume-not-found", resume_not_found),
        scene("chat-resume-refused", resume_refused),
        scene("composer-change-refused", change_refused),
        scene("activity-retrying", retrying),
        scene("activity-retrying-bare", retrying_bare),
        scene("activity-compacting", compacting),
        scene("activity-unresponsive", unresponsive),
        scene("activity-retrying-popover", retrying_popover),
        scene("activity-unresponsive-popover", unresponsive_popover),
    ]
}
