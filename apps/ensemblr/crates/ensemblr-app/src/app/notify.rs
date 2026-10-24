//! Desktop notifications (phase 7 §2.8): that a Workspace needs the user
//! while the Main window is hidden or in the background, that the app
//! stays in the tray, and how many agents keep working after Quit. Linux
//! raises them over `org.freedesktop.Notifications`, and a click on one
//! that names a Workspace opens it; macOS only logs them until phase 18
//! bundles the app, as Concierge does (Concierge ADR 0063; phase 7 Q8).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
pub(super) use linux::Notifier;
#[cfg(target_os = "macos")]
pub(super) use macos::Notifier;

use ensemblr_core::WorkspaceId;
use gpui::App;

use super::Ensemblr;
use crate::command::OpenWorkspaceById;
use crate::model::tray as tray_model;
use crate::runtime::Io;
use crate::strings;

/// One notification: what it says, from `strings::tray`, and the Workspace
/// a click on it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Notice {
    /// Its first line.
    pub(super) summary: String,
    /// What it says under that.
    pub(super) body: String,
    /// The Workspace a click opens; `None` opens nothing.
    pub(super) opens: Option<WorkspaceId>,
}

/// Starts the notifier, and opens the Workspace a click on one names.
pub(super) fn start(io: &Io, cx: &mut App) {
    let (notifier, mut clicks) = Notifier::start(io);
    cx.global_mut::<Ensemblr>().notifier = Some(notifier);
    cx.spawn(async move |cx| {
        while let Some(workspace) = clicks.recv().await {
            // `command::handlers::app_actions` handles it, as for the tray.
            cx.update(|cx| cx.dispatch_action(&OpenWorkspaceById { workspace }));
        }
    })
    .detach();
}

/// Posts a notification for each Workspace that newly needs the user while
/// the Main window is hidden or in the background.
pub(super) fn announce_needs(cx: &mut App) {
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
        .filter_map(|(workspace, why)| {
            Some(Notice {
                summary: store.workspace(workspace)?.name.to_string(),
                body: strings::tray::needs_you(why).to_owned(),
                opens: Some(workspace),
            })
        })
        .collect();
    cx.global_mut::<Ensemblr>().needing = Some(now);
    if notices.is_empty() || main_in_front(cx) {
        return;
    }
    if let Some(notifier) = &cx.global::<Ensemblr>().notifier {
        for notice in notices {
            // Raised on the I/O runtime; nothing waits for it here.
            drop(notifier.post(notice));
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
