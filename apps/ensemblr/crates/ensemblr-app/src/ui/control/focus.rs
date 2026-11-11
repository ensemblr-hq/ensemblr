//! What an agent's focus request brings forward (phase 12 Q17: the daemon
//! broadcasts `open_tab` and the focus ops to every app): the chat tab, the
//! dock's terminal, the right panel's tab, or a file or diff as a preview
//! tab. The Agents panel has no view of its own yet, so it shows the
//! Workspace's chat tabs; a comment shows Checks, where the comments are
//! listed.
//!
//! A request never moves the user: one for a Workspace that isn't on screen
//! is dropped, as is one for a Workspace the app doesn't know live. Only
//! the Concierge Bridge's request for a Workspace itself selects it.

use ensemblr_client::{FileRef, FocusPanel, FocusTarget, OpenView};
use ensemblr_core::review::DiffSource;
use ensemblr_core::{RepoPath, WorkspaceId};
use gpui::base::Root;
use gpui::{App, Entity, Pixels};

use crate::model::View;
use crate::model::chat::TabKey;
use crate::model::dock::DockTab;
use crate::model::review::PanelTab;
use crate::state::app::AppState;
use crate::state::control::Focus;
use crate::state::layout::Layout;
use crate::state::review::{Preview, ReviewState};
use crate::ui::main_window::MainWindow;

/// Brings forward what `request` names.
pub(super) fn bring(
    app: &Entity<AppState>,
    layout: &Entity<Layout>,
    request: &Focus,
    cx: &mut App,
) {
    let workspace = request.workspace;
    let state = app.read(cx);
    if !state.store().live().any(|summary| summary.id == workspace) {
        tracing::debug!(%workspace, "a focus request for a Workspace that isn't live");
        return;
    }
    let on_screen = state.view() == View::Workspace && state.selected() == Some(workspace);
    // The user may be typing elsewhere: an agent never switches them away.
    if !on_screen && !matches!(request.target, FocusTarget::Workspace) {
        tracing::debug!(%workspace, "a focus request for a Workspace that isn't on screen");
        return;
    }
    match &request.target {
        FocusTarget::Tab { session } => app.update(cx, |app, cx| {
            let tabs = app.chat_mut().workspaces.entry(workspace).or_default();
            tabs.active = Some(TabKey::Session(*session));
            cx.notify();
        }),
        FocusTarget::DockTab { terminal } => layout.update(cx, |layout, cx| {
            layout.update(
                |saved| {
                    saved.open.dock = true;
                    saved.dock_tabs.insert(
                        workspace,
                        DockTab::Terminal {
                            terminal: *terminal,
                        },
                    );
                },
                cx,
            );
        }),
        FocusTarget::Panel { .. } | FocusTarget::Workspace | FocusTarget::OpenView { .. } => {}
    }
    if !on_screen {
        app.update(cx, |app, cx| app.select(workspace, cx));
    }
    let review = match &request.target {
        FocusTarget::Panel { panel } => panel_tab(*panel).map(Review::Show),
        FocusTarget::OpenView { view } => Some(open(workspace, view)),
        FocusTarget::Tab { .. } | FocusTarget::DockTab { .. } | FocusTarget::Workspace => None,
    };
    if let Some(review) = review {
        cx.defer(move |cx| in_review(workspace, review, cx));
    }
}

/// What the review side does for a request.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Review {
    /// Shows a tab of the right panel.
    Show(PanelTab),
    /// Opens a preview tab.
    Open(Preview),
}

/// The right panel's tab a panel names; none for the Agents panel.
const fn panel_tab(panel: FocusPanel) -> Option<PanelTab> {
    match panel {
        FocusPanel::Agents => None,
        FocusPanel::Files => Some(PanelTab::AllFiles),
        FocusPanel::Changes => Some(PanelTab::Changes),
        FocusPanel::Checks => Some(PanelTab::Checks),
    }
}

/// What `view` opens in `workspace`: a file or a diff as a preview tab, a
/// comment's list in Checks. A path that isn't the Workspace's shows
/// Changes instead.
fn open(workspace: WorkspaceId, view: &OpenView) -> Review {
    let path = |path: &std::path::Path| path.to_str().and_then(|path| RepoPath::parse(path).ok());
    match view {
        OpenView::File { path: file, .. } => {
            path(file).map_or(Review::Show(PanelTab::Changes), |path| {
                Review::Open(Preview::File {
                    workspace,
                    file: FileRef::Workspace { path },
                })
            })
        }
        OpenView::Diff { path: file, .. } => {
            path(file).map_or(Review::Show(PanelTab::Changes), |path| {
                Review::Open(Preview::Diff {
                    workspace,
                    source: DiffSource::AllChanges,
                    path,
                })
            })
        }
        OpenView::Comment { .. } => Review::Show(PanelTab::Checks),
    }
}

/// Does `review` on the Main window's review side, if the window is open
/// and still shows `workspace`.
fn in_review(workspace: WorkspaceId, review: Review, cx: &mut App) {
    let Some((state, width)) = main_review(cx) else {
        return;
    };
    if state.read(cx).shown().workspace != Some(workspace) {
        return;
    }
    state.update(cx, |state, cx| match review {
        Review::Show(tab) => state.show_tab(tab, width, cx),
        Review::Open(preview) => state.open(preview, cx),
    });
}

/// The Main window's review state and its width.
fn main_review(cx: &mut App) -> Option<(Entity<ReviewState>, Pixels)> {
    cx.windows().into_iter().find_map(|handle| {
        handle
            .update(cx, |root, window, cx| {
                let main = root.downcast::<Root>().ok()?.read(cx).view().clone();
                let main = main.downcast::<MainWindow>().ok()?;
                Some((main.read(cx).review().clone(), window.viewport_size().width))
            })
            .ok()
            .flatten()
    })
}
