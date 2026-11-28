//! Phase 23's failure rows: every code in groups, with the Harness's words
//! open, signed out with the Sign-in controls, the Harness's notices, the
//! refused tools and a rate limit's Continue at reset.

use std::sync::Arc;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::HarnessId;
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::setup::{FixKind, Program, RunState};
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::composer::{MakeTimeline, timeline_window};
use super::super::fixtures;
use super::{as_made, scene, timeline};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::model::fix_row::testing::{claude_sign_in, harness, run, signed_out, with};
use crate::model::onboarding::testing::none_ready;
use crate::state::app::{AppState, Feed};
use crate::state::prefs::Prefs;

/// The Main window on an idle Session whose timeline is `rows`, the
/// entries `open` toggled open.
fn idle(
    rows: Vec<Row>,
    open: &'static [TimelineSeq],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let built = move |cx: &mut App| timeline(rows, Vec::new(), fixtures::idle_detail(), open, cx);
    scene(SessionState::Idle, chrome, window, cx, built, as_made)
}

/// Codes one to five of the table.
pub(super) fn codes_one(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle(fixtures::codes_rows(0), &[], chrome, window, cx)
}

/// Codes six to ten.
pub(super) fn codes_two(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle(fixtures::codes_rows(1), &[], chrome, window, cx)
}

/// Codes eleven to fifteen.
pub(super) fn codes_three(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle(fixtures::codes_rows(2), &[], chrome, window, cx)
}

/// The first rows with Details open: the Harness's words and the status.
pub(super) fn details(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle(
        fixtures::codes_rows(0),
        &fixtures::DETAIL_OPEN,
        chrome,
        window,
        cx,
    )
}

/// A signed-out failure with the Harness's Sign-in running under it.
pub(super) fn signing_in(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut rows = vec![fixtures::prompt(1, 1, "Try again.")];
    rows.extend(
        fixtures::errors::failure_entries()
            .into_iter()
            .take(1)
            .map(|entry| {
                Row::Entry(Arc::new(EntryRow {
                    entry,
                    followers: Vec::new(),
                    steps: Vec::new(),
                }))
            }),
    );
    let view = idle(rows, &[], chrome, window, cx);
    if let Some(app) = crate::ui::chat::timeline::row::app(cx) {
        Prefs::offline(&app, cx);
    }
    if let Some(onboarding) = Prefs::get(cx).map(|prefs| prefs.onboarding.clone()) {
        let claude = HarnessId::ClaudeCode;
        let signing = run(Program::Harness(claude), FixKind::SignIn, RunState::Running);
        let checks = vec![harness(claude, signed_out(), vec![claude_sign_in()])];
        let report = with(none_ready(), checks, vec![signing]);
        onboarding.update(cx, |onboarding, cx| onboarding.set_report(report, cx));
    }
    view
}

/// The Harness's notices with their Details, one open.
pub(super) fn notices(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle(
        fixtures::notice_rows(),
        &[TimelineSeq(2)],
        chrome,
        window,
        cx,
    )
}

/// Eight claude.ai Connectors signed out as the Harness starts: one notice
/// for them all at the last one's row, its names open.
pub(super) fn notices_connectors(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle(
        fixtures::signed_out_connector_rows(),
        &[TimelineSeq(9)],
        chrome,
        window,
        cx,
    )
}

/// The tools refused, each with the buttons its reason earns.
pub(super) fn refused(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    refused_scene(
        SessionModes {
            plan: true,
            afk: true,
        },
        chrome,
        window,
        cx,
    )
}

/// The same refusals once the Session's Plan Mode and AFK are off: the
/// rows offer no Turn off.
pub(super) fn refused_modes_off(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    refused_scene(SessionModes::default(), chrome, window, cx)
}

/// The refused tools of an idle Session whose `modes` are as given, so the
/// Turn off buttons show only for a mode that is on.
fn refused_scene(
    modes: SessionModes,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut app = super::app(SessionState::Idle);
    update_session(&mut app, |summary| summary.modes = modes);
    let built: MakeTimeline = Box::new(move |_, cx| {
        timeline(
            fixtures::refused_rows(),
            Vec::new(),
            fixtures::idle_detail(),
            &[],
            cx,
        )
    });
    timeline_window(app, Some(built), chrome, window, cx, |_, _, _, _| {})
}

/// A rate limit's row with its Continue at reset switch off.
pub(super) fn continue_off(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    continue_scene(None, false, chrome, window, cx)
}

/// The switch on, armed by the user.
pub(super) fn continue_user(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    continue_scene(Some(ContinueBy::User), false, chrome, window, cx)
}

/// The switch on, armed by AFK.
pub(super) fn continue_afk(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    continue_scene(Some(ContinueBy::Afk), false, chrome, window, cx)
}

/// The prompt the daemon sent at the reset, with its note under it.
pub(super) fn continue_sent(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    continue_scene(Some(ContinueBy::Afk), true, chrome, window, cx)
}

/// A rate limit's rows with the Session's continue `armed`; `sent` adds the
/// prompt the daemon sent at the reset, by whoever `armed` names, and
/// leaves the switch off as it is after a send.
fn continue_scene(
    armed: Option<ContinueBy>,
    sent: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let rows = fixtures::continue_rows(armed.filter(|_| sent));
    let mut app = super::app(SessionState::Idle);
    arm(&mut app, armed.filter(|_| !sent));
    let built: MakeTimeline =
        Box::new(move |_, cx| timeline(rows, Vec::new(), fixtures::idle_detail(), &[], cx));
    timeline_window(app, Some(built), chrome, window, cx, |_, _, _, _| {})
}

/// `app` with the open Session's continue armed by `by`.
fn arm(app: &mut AppState, by: Option<ContinueBy>) {
    update_session(app, |summary| {
        summary.continue_at = by.map(|by| ensemblr_client::ContinueAt {
            by,
            ..fixtures::errors::armed(by)
        });
    });
}

/// Applies `change` to the fixture Session's summary and tells `app`.
fn update_session(app: &mut AppState, change: impl Fn(&mut SessionSummary)) {
    let workspace =
        crate::model::workspaces::testing::workspace_id(super::super::super::fixtures::SELECTED);
    let sessions: Vec<SessionSummary> = app
        .store()
        .sessions_of(workspace)
        .cloned()
        .map(|mut summary| {
            if summary.id == fixtures::session() {
                change(&mut summary);
            }
            summary
        })
        .collect();
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
}
