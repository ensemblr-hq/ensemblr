//! The dock's steps (phase 9, Builder C): open or close the visible
//! Workspace's dock on its Run tab, where the bench's printer prints; and
//! count the terminal frames the app receives while the dock is closed,
//! which must be none (ADR 0108: a hidden terminal costs the app nothing).

use std::time::{Duration, Instant};

use ensemblr_core::WorkspaceId;
use gpui::AsyncApp;

use super::report::{DockTabName, Phase};
use super::{Ensemblr, Frames, monotonic_ns, wait};
use crate::model::dock::DockTab;
use crate::state::terminal;

/// How long a closed dock gets before its terminals' frames are counted: one
/// the daemon had sent before it heard of the close is still on its way.
const SETTLE: Duration = Duration::from_millis(250);

/// Opens or closes `workspace`'s dock on `tab`.
pub(super) fn show(workspace: WorkspaceId, open: bool, tab: DockTabName, cx: &mut AsyncApp) {
    let tab = match tab {
        DockTabName::Run => DockTab::Run,
    };
    cx.update(|cx| {
        let layout = cx.global::<Ensemblr>().layout.clone();
        layout.update(cx, |layout, cx| {
            layout.update(
                |saved| {
                    saved.set_dock_open(workspace, open);
                    saved.dock_tabs.insert(workspace, tab);
                },
                cx,
            );
        });
    });
}

/// Counts the terminal frames received over `ms`, once the dock closed just
/// before has settled. The window draws into `frames` meanwhile, through `cx`.
pub(super) async fn hidden(ms: u64, frames: &mut Frames, cx: &mut AsyncApp) -> Phase {
    wait(SETTLE, frames, cx).await;
    let from = Instant::now();
    let before = terminal::frames_received();
    wait(Duration::from_millis(ms), frames, cx).await;
    let to = Instant::now();
    Phase::TerminalsHidden {
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(to),
        terminal_frames: terminal::frames_received().saturating_sub(before),
    }
}
