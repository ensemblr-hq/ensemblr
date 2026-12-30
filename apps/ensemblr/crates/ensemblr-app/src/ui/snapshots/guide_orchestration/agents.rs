//! The Agents tab with every Session closed, a row's menu, a working
//! sub-agent's tab menu and the worktree picker's menu.

use std::path::PathBuf;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::fixtures;
use super::super::review::agents::{
    agent_id, agents_app, agents_worktrees_placed, agents_worktrees_window, child_worktrees,
};
use super::super::surface::Surface;
use super::{guide, on};
use crate::model::chat::TabKey;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};

/// Returns the Agents tab's guide scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide("guide-orch-agents-all-closed", all_closed, None),
        guide(
            "guide-orch-agents-row-menu",
            with_folders,
            Some(|d| d.right_click("worktree-mark")),
        ),
        guide(
            "guide-orch-subagent-tab-menu",
            working_leaf,
            Some(|d| d.right_click("chat-tab-3")),
        ),
        guide(
            "guide-orch-worktree-picker-menu",
            on("changes-worktree-picker"),
            Some(|d| d.click("changes-worktree")),
        ),
    ]
}

/// Folds into `app` each of its selected Workspace's Sessions as `change`
/// leaves it.
pub(super) fn change_sessions(app: &mut AppState, change: impl Fn(&mut SessionSummary)) {
    let id = workspace_id(fixtures::SELECTED);
    let sessions = app
        .store()
        .sessions_of(id)
        .cloned()
        .map(|mut session| {
            change(&mut session);
            session
        })
        .collect();
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
}

/// The Agents tab with every Session closed and the closed ones hidden.
fn all_closed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = agents_app();
    change_sessions(&mut app, |session| {
        session.state = SessionState::Closed;
        session.closed_at = Some(1_700_000_000_000);
    });
    agents_worktrees_window(app, false, chrome, window, cx)
}

/// The Agents tab over two live children whose folders are on this computer.
fn with_folders(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let children = child_worktrees()
        .into_iter()
        .map(|mut child| {
            child.path = Some(PathBuf::from(format!(
                "/home/you/Ensemblr/worktrees/{}",
                child.name
            )));
            child
        })
        .collect();
    let app = agents_worktrees_placed(children, &[(2, 1), (3, 1), (6, 2), (5, 3)]);
    agents_worktrees_window(app, true, chrome, window, cx)
}

/// The Manager's Leaf working in the first child, its tab the open one.
fn working_leaf(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = agents_worktrees_placed(child_worktrees(), &[(2, 1), (3, 1), (6, 2)]);
    let leaf = agent_id(3);
    change_sessions(&mut app, |session| {
        if session.id == leaf {
            session.state = SessionState::Running;
            session.unread = 0;
        }
    });
    app.chat_mut()
        .workspaces
        .entry(workspace_id(fixtures::SELECTED))
        .or_default()
        .active = Some(TabKey::Session(leaf));
    agents_worktrees_window(app, false, chrome, window, cx)
}
