//! Desktop notifications (phase 7 §2.8; phase 8 §1.7): each Session that
//! finished, needs the user or failed, its tab's name over its
//! Workspace's, while the Main window isn't the one the user is in or the
//! Session's tab isn't the one on screen; a script that waits for a
//! password; that the app stays in the tray, and how many agents keep
//! working after Quit. config.json's `desktopNotifications` turns the
//! Sessions' off and `notificationSound` asks the server for its sound.
//! Linux raises them over `org.freedesktop.Notifications`, and a click on
//! one opens its Workspace and tab; macOS only logs them until phase 18
//! bundles the app, as Concierge does (Concierge ADR 0063; phase 7 Q8).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod sessions;

#[cfg(target_os = "linux")]
pub(super) use linux::Notifier;
#[cfg(target_os = "macos")]
pub(super) use macos::Notifier;

use ensemblr_client::SessionSummary;
use ensemblr_core::activity::NeedsYou;
use ensemblr_core::{SessionId, WorkspaceId};
use gpui::{App, Global};

use super::Ensemblr;
use crate::command::OpenWorkspaceById;
use crate::model::View;
use crate::model::chat::TabKey;
use crate::model::tray as tray_model;
use crate::runtime::Io;
use crate::state::app::AppState;
use crate::strings;
use crate::strings::chat::tabs as words;
use sessions::{Happened, Seen};

/// One notification: what it says, and what a click on it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Notice {
    /// Its first line.
    pub(super) summary: String,
    /// What it says under that.
    pub(super) body: String,
    /// What a click opens; `None` opens nothing.
    pub(super) opens: Option<Opens>,
}

/// What a click on a notification opens: a Workspace, and a Session's tab
/// in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Opens {
    /// The Workspace.
    pub(super) workspace: WorkspaceId,
    /// The tab to open there, a Session's.
    pub(super) session: Option<SessionId>,
}

/// Each Session's state when the summaries last changed.
#[derive(Default)]
struct Sessions(Seen);

impl Global for Sessions {}

/// Starts the notifier, and opens what a click on one names.
pub(super) fn start(io: &Io, cx: &mut App) {
    let (notifier, mut clicks) = Notifier::start(io);
    cx.global_mut::<Ensemblr>().notifier = Some(notifier);
    cx.spawn(async move |cx| {
        while let Some(opens) = clicks.recv().await {
            cx.update(|cx| open(opens, cx));
        }
    })
    .detach();
}

/// Opens `opens`: its Session's tab first, so the Workspace shows it.
fn open(opens: Opens, cx: &mut App) {
    if let Some(session) = opens.session {
        let app = cx.global::<Ensemblr>().app.clone();
        app.update(cx, |app, cx| {
            let tabs = app
                .chat_mut()
                .workspaces
                .entry(opens.workspace)
                .or_default();
            tabs.active = Some(TabKey::Session(session));
            cx.notify();
        });
    }
    // `command::handlers::app_actions` handles it, as for the tray.
    cx.dispatch_action(&OpenWorkspaceById {
        workspace: opens.workspace,
    });
}

/// Posts what the summaries' change says: each Session that finished,
/// needs the user or failed, and each Workspace whose script newly waits
/// for a password.
pub(super) fn announce(cx: &mut App) {
    announce_passwords(cx);
    announce_sessions(cx);
}

/// Posts a notification for each Workspace whose script newly waits for a
/// password while the Main window is hidden or in the background (a
/// Session's approvals and Questions come per Session).
fn announce_passwords(cx: &mut App) {
    let ensemblr = cx.global::<Ensemblr>();
    let store = ensemblr.app.read(cx).store();
    if store.revision() == 0 {
        return;
    }
    let now = tray_model::needing_you(store);
    let newly = ensemblr
        .needing
        .as_ref()
        .map(|before| tray_model::newly_needing(before, &now))
        .unwrap_or_default();
    let notices: Vec<Notice> = newly
        .into_iter()
        .filter(|(_, why)| *why == NeedsYou::Password)
        .filter_map(|(workspace, why)| {
            Some(Notice {
                summary: store.workspace(workspace)?.name.to_string(),
                body: strings::tray::needs_you(why).to_owned(),
                opens: Some(Opens {
                    workspace,
                    session: None,
                }),
            })
        })
        .collect();
    cx.global_mut::<Ensemblr>().needing = Some(now);
    if notices.is_empty() || main_in_front(cx) {
        return;
    }
    post(notices, false, cx);
}

/// Posts a notification for each Session that finished, needs the user or
/// failed, unless the user is looking at its tab.
fn announce_sessions(cx: &mut App) {
    let app = cx.global::<Ensemblr>().app.clone();
    if app.read(cx).store().revision() == 0 {
        return;
    }
    let mut seen = std::mem::take(&mut cx.default_global::<Sessions>().0);
    let changes = seen.changes(app.read(cx).store().sessions.values());
    cx.default_global::<Sessions>().0 = seen;
    let notifications = app.read(cx).chat().preferences.notifications;
    if changes.is_empty() || !notifications.desktop {
        return;
    }
    let in_front = main_in_front(cx);
    let state = app.read(cx);
    let notices: Vec<Notice> = changes
        .into_iter()
        .filter_map(|(session, happened)| {
            let summary = state.store().sessions.get(&session)?;
            if in_front && on_screen(state, summary) {
                return None;
            }
            notice(state, summary, happened)
        })
        .collect();
    post(notices, notifications.sound, cx);
}

/// Whether `summary`'s tab is the one the Main window shows.
fn on_screen(state: &AppState, summary: &SessionSummary) -> bool {
    state.view() == View::Workspace
        && state.selected() == Some(summary.workspace)
        && state
            .chat()
            .workspaces
            .get(&summary.workspace)
            .and_then(|tabs| tabs.active)
            == Some(TabKey::Session(summary.id))
}

/// The notification for what happened to `summary`'s Session.
fn notice(state: &AppState, summary: &SessionSummary, happened: Happened) -> Option<Notice> {
    let workspace = state.store().workspace(summary.workspace)?.name.to_string();
    let body = match happened {
        Happened::Finished => words::finished(&workspace),
        Happened::NeedsYou { question } => words::needs_you(&workspace, question),
        Happened::Failed(failure) => words::failed(&workspace, failure),
    };
    Some(Notice {
        summary: words::label(Some(summary)).to_owned(),
        body,
        opens: Some(Opens {
            workspace: summary.workspace,
            session: Some(summary.id),
        }),
    })
}

/// Raises `notices`, each with the sound when `sound`.
fn post(notices: Vec<Notice>, sound: bool, cx: &App) {
    if let Some(notifier) = &cx.global::<Ensemblr>().notifier {
        for notice in notices {
            // Raised on the I/O runtime; nothing waits for it here.
            drop(notifier.post_with(notice, sound));
        }
    }
}

/// Whether the Main window is open and the one the user is in.
fn main_in_front(cx: &mut App) -> bool {
    cx.global::<Ensemblr>().main.is_some_and(|main| {
        main.update(cx, |_, window, _| window.is_window_active())
            .unwrap_or(false)
    })
}
