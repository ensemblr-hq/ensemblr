//! The Agents rows' marks of phase 22 (U2): background work and an active
//! goal, before the worktree mark (ADR 0208).

use ensemblr_client::{ActivityBrief, GoalStatus, SessionSummary, WorkspacesEvent};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::{
    Chromes, Scene, agent_id, agents_worktrees_app, agents_worktrees_window, fixtures, workspace_id,
};
use crate::state::app::Feed;

/// This part's scenes.
pub(in crate::ui::snapshots) fn scenes() -> Vec<Scene> {
    vec![Scene {
        name: "activity-marks-agents",
        sizes: &SIZES,
        chromes: Chromes::Both,
        build: agents,
    }]
}

/// The Agents tab on the worktree fixtures, four rows carrying marks: tasks
/// and a goal beside a worktree mark, tasks alone, a goal alone, and twelve
/// tasks.
fn agents(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = agents_worktrees_app();
    let id = workspace_id(fixtures::SELECTED);
    let marks = [
        (1, 2, Some(GoalStatus::Active)),
        (2, 1, None),
        (3, 0, Some(GoalStatus::Active)),
        (4, 12, None),
    ];
    let sessions: Vec<SessionSummary> = app
        .store()
        .sessions_of(id)
        .cloned()
        .map(|mut summary| {
            if let Some((_, background, goal)) =
                marks.iter().find(|(n, ..)| agent_id(*n) == summary.id)
            {
                summary.activity = ActivityBrief {
                    background: *background,
                    goal: goal.clone(),
                    stale: false,
                };
            }
            summary
        })
        .collect();
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
    agents_worktrees_window(app, true, chrome, window, cx)
}
