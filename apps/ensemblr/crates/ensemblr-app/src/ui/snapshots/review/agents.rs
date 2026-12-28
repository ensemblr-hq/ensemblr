//! The Agents scenes: the delegation tree, its closed Leaf, and the
//! worktree marks over the root and its children.

use ensemblr_client::{ContextUsage, SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::{HarnessId, SessionId, ThinkingLevel};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::{data, fixtures, window_of, workspace_id};
use crate::model::chat::TabKey;
use crate::model::review::PanelTab;
use crate::state::app::{AppState, Feed};
use crate::state::prefs::Prefs;

/// Session `n` of the Agents scene.
pub(in crate::ui::snapshots) fn agent_id(n: u128) -> SessionId {
    SessionId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0a00 + n,
    ))
}

/// A Session of the selected Workspace in the Agents scene's delegation:
/// ranked `n`th, at `depth`, started by `parent`.
pub(super) fn agent(
    n: u128,
    name: &str,
    (depth, parent): (u8, Option<u128>),
    state: SessionState,
    (used, said): (u64, &str),
) -> SessionSummary {
    SessionSummary {
        name: Some(name.to_owned()),
        rank: format!("{n:0>4}"),
        depth,
        parent: parent.map(agent_id),
        thinking: Some(ThinkingLevel::High),
        last_line: said.to_owned(),
        context: Some(ContextUsage {
            used,
            window: 200_000,
        }),
        ..SessionSummary::new(
            agent_id(n),
            workspace_id(fixtures::SELECTED),
            HarnessId::ClaudeCode,
            Some("claude-opus-4-1".to_owned()),
            state,
        )
    }
}

/// The selected Workspace's Orchestrator, its Manager with two Leaves and a
/// third that closed, a second chat, and a second Orchestrator with a
/// Manager of its own, its tree in another hue; the Manager's tab is open.
pub(in crate::ui::snapshots) fn agents_app() -> AppState {
    let mut app = fixtures::idle_selected();
    let sessions = vec![
        agent(
            1,
            "Ship the Agents panel",
            (0, None),
            SessionState::Running,
            (128_400, "Waiting on the Manager's two Leaves."),
        ),
        agent(
            2,
            "Build the Agents tab",
            (1, Some(1)),
            SessionState::Running,
            (74_000, "Splitting the work between two Leaves."),
        ),
        SessionSummary {
            unread: 3,
            ..agent(
                3,
                "Write the model tests",
                (2, Some(2)),
                SessionState::Idle,
                (24_000, "Added six tests for the row order."),
            )
        },
        agent(
            4,
            "Wire the strip",
            (2, Some(2)),
            SessionState::AwaitingApproval,
            (41_500, "Wants to run cargo fmt."),
        ),
        SessionSummary {
            closed_at: Some(1_700_000_000_000),
            ..agent(
                5,
                "Check the narrow strip",
                (2, Some(2)),
                SessionState::Closed,
                (62_000, "The strip fits at 320 px."),
            )
        },
        agent(
            6,
            "Review the diff",
            (0, None),
            SessionState::Idle,
            (9_800, "Nothing else to review."),
        ),
        agent(
            7,
            "Triage the backlog",
            (0, None),
            SessionState::Idle,
            (31_000, "Two issues left to sort."),
        ),
        agent(
            8,
            "Sort the Linear issues",
            (1, Some(7)),
            SessionState::Running,
            (18_200, "Labelling the bugs."),
        ),
    ];
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
    app.chat_mut()
        .workspaces
        .entry(workspace_id(fixtures::SELECTED))
        .or_default()
        .active = Some(TabKey::Session(agent_id(2)));
    app
}

/// The Agents tab over two Orchestrators' trees, each in its hue, the
/// closed Leaf hidden, its models named from the catalogue.
pub(super) fn agents(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    agents_window(false, chrome, w, cx)
}

/// The same with the closed agents shown by the tab's toggle.
pub(super) fn agents_closed(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    agents_window(true, chrome, w, cx)
}

/// The Agents scene, the closed agents shown or not.
pub(super) fn agents_window(
    show_closed: bool,
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (main, review) = window_of(agents_app(), chrome, true, PanelTab::Agents, w, cx);
    let app = review.read(cx).app().clone();
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        let catalogue = super::super::chat::composer::catalogue();
        config.update(cx, |config, cx| config.set_catalogue(catalogue, cx));
    }
    review.update(cx, |review, cx| {
        review.update_view(
            workspace_id(fixtures::SELECTED),
            |view| view.show_closed_agents = show_closed,
            cx,
        );
    });
    main.into()
}

/// The Agents tab of a Workspace with no Session.
pub(super) fn agents_empty(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    window_of(
        fixtures::idle_selected(),
        chrome,
        true,
        PanelTab::Agents,
        w,
        cx,
    )
    .0
    .into()
}

/// Child worktree `n` of the selected Workspace in the worktree scenes.
pub(in crate::ui::snapshots) fn child_id(n: u128) -> ensemblr_core::WorktreeId {
    ensemblr_core::WorktreeId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0b00 + n,
    ))
}

/// The selected Workspace with three children: one working with commits
/// ahead and files uncommitted, one that conflicted, and one merged whose
/// closed Session is still listed.
#[expect(clippy::unwrap_used, reason = "fixture names and ids are valid")]
pub(in crate::ui::snapshots) fn child_worktrees() -> Vec<ensemblr_client::WorktreeSummary> {
    use ensemblr_core::{BranchName, WorktreeName, WorktreeState};
    let child = |n: u128, name: &str, state| ensemblr_client::WorktreeSummary {
        id: child_id(n),
        name: WorktreeName::new(name).unwrap(),
        branch: BranchName::new(format!("you/alpha--{name}")).unwrap(),
        state,
        ahead: None,
        behind: None,
        dirty: None,
        sessions: 0,
        working: 0,
        path: None,
    };
    vec![
        ensemblr_client::WorktreeSummary {
            ahead: Some(3),
            behind: Some(1),
            dirty: Some(2),
            sessions: 2,
            working: 1,
            ..child(1, "agents-panel", WorktreeState::Live)
        },
        ensemblr_client::WorktreeSummary {
            ahead: Some(2),
            behind: Some(0),
            dirty: Some(0),
            sessions: 1,
            ..child(2, "model-tests", WorktreeState::Live)
        },
        ensemblr_client::WorktreeSummary {
            ahead: Some(4),
            ..child(
                3,
                "old-spike",
                WorktreeState::Merged {
                    commit: ensemblr_core::bundle::GitOid::parse(&"b".repeat(40)).unwrap(),
                },
            )
        },
    ]
}

/// The Agents scene's delegation spread over the root and the children:
/// the Orchestrator in the root, its Manager in a child, a Leaf of that
/// Manager back in the root, another chat in the second child and a closed
/// one in the merged child.
pub(in crate::ui::snapshots) fn agents_worktrees_app() -> AppState {
    agents_worktrees_placed(child_worktrees(), &[(2, 1), (3, 1), (6, 2), (5, 3)])
}

/// The Agents scene with `children` on the Workspace and each `(session,
/// child)` of `places` running in its child.
pub(in crate::ui::snapshots) fn agents_worktrees_placed(
    children: Vec<ensemblr_client::WorktreeSummary>,
    places: &[(u128, u128)],
) -> AppState {
    let mut app = agents_app();
    let id = workspace_id(fixtures::SELECTED);
    if let Some(mut summary) = app.store().workspace(id).cloned() {
        summary.children = children;
        app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)));
    }
    let mut sessions: Vec<SessionSummary> = app.store().sessions_of(id).cloned().collect();
    for (session, worktree) in places
        .iter()
        .map(|(session, child)| (agent_id(*session), Some(child_id(*child))))
    {
        if let Some(found) = sessions.iter_mut().find(|found| found.id == session) {
            found.worktree = worktree;
        }
    }
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
    app
}

/// The Agents tab with its rows marked by worktree: two live children and
/// a merged one, a delegation tree running across the root and the first
/// child, and the last merge back of the second child refused for
/// conflicts, its mark in the failed ink.
pub(super) fn agents_worktrees(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    agents_worktrees_window(agents_worktrees_app(), true, chrome, w, cx)
}

/// The Agents tab with one child: the Manager and a Leaf of its tree work
/// in it, the rest in the root.
pub(super) fn agents_worktree_one(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let one = child_worktrees().into_iter().take(1).collect();
    agents_worktrees_window(
        agents_worktrees_placed(one, &[(2, 1), (3, 1)]),
        false,
        chrome,
        w,
        cx,
    )
}

/// The Agents tab over `app`, the models named, a refused merge back on the
/// second child and the closed agents shown as `show_closed` says.
pub(in crate::ui::snapshots) fn agents_worktrees_window(
    app: AppState,
    show_closed: bool,
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (main, review) = window_of(app, chrome, true, PanelTab::Agents, w, cx);
    let app = review.read(cx).app().clone();
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        let catalogue = super::super::chat::composer::catalogue();
        config.update(cx, |config, cx| config.set_catalogue(catalogue, cx));
    }
    review.update(cx, |review, cx| {
        review.set_merge_refusal(
            child_id(2),
            ensemblr_core::worktree::MergeRefusal::Conflicts {
                files: (1..=7)
                    .map(|n| format!("crates/app/src/file{n}.rs"))
                    .collect(),
            },
            cx,
        );
        review.update_view(
            workspace_id(fixtures::SELECTED),
            |view| view.show_closed_agents = show_closed,
            cx,
        );
    });
    main.into()
}

/// Changes with a child worktree picked: the picker names it and the rows
/// carry no Viewed marks.
pub(super) fn changes_worktree_picker(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window_of(
        agents_worktrees_app(),
        chrome,
        true,
        PanelTab::Changes,
        w,
        cx,
    );
    review.update(cx, |review, cx| {
        review.pick_worktree(workspace_id(fixtures::SELECTED), Some(child_id(1)), cx);
    });
    main.into()
}

/// All files with a child worktree picked: the picker names it, and the tree
/// lists again as the child's.
pub(super) fn files_worktree_picker(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window_of(
        agents_worktrees_app(),
        chrome,
        true,
        PanelTab::AllFiles,
        w,
        cx,
    );
    review.update(cx, |review, cx| {
        let workspace = workspace_id(fixtures::SELECTED);
        review.pick_worktree(workspace, Some(child_id(1)), cx);
        for listing in data::listings() {
            review.receive_listing(workspace, listing, 0, cx);
        }
    });
    main.into()
}
