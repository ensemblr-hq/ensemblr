//! The Agents tab's rows: a Workspace's Sessions, the open ones and those it
//! closed lately, as delegation trees (`model::chat::sub_agent::in_trees`),
//! each row carrying what the tab draws: its kind, how deep it sits, its
//! name, its mark, what it runs on, how full its context is, its last line,
//! whether it is closed, whether its tab is the open one and its tree's hue
//! (`hue`). Closed ones are listed only when the tab shows them. No GPUI.

mod hue;
pub(crate) mod worktrees;

use std::collections::HashMap;

use ensemblr_client::{SessionState, SessionSummary};
use ensemblr_core::activity::Mark;
use ensemblr_core::{HarnessId, SessionId, ThinkingLevel, WorkspaceId, WorktreeId};

use crate::model::chat::closed::closed as recently_closed;
use crate::model::chat::composer::fullness;
use crate::model::chat::sub_agent::{Kind, in_trees, kind};
use crate::model::chat::tabs::mark;
use crate::model::chat::{ChatTabs, TabKey};
use crate::model::workspaces::Store;
use crate::strings::chat::tabs::label;

/// One Session's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentRow {
    /// Its Session.
    pub(crate) session: SessionId,
    /// What it is in its tree: a chat, a Manager or a Leaf.
    pub(crate) kind: Kind,
    /// How deep it sits in what is listed; a root, and a sub-agent whose
    /// parent isn't listed, are 0.
    pub(crate) depth: u8,
    /// Its tab's name, or what an unnamed tab says.
    pub(crate) name: String,
    /// What it is doing, as its tab's mark says it; a closed one is idle.
    pub(crate) mark: Mark,
    /// Its Harness.
    pub(crate) harness: HarnessId,
    /// The model id it runs on; `None` for its Harness's default.
    pub(crate) model: Option<String>,
    /// Its thinking level; `None` for its model's default.
    pub(crate) thinking: Option<ThinkingLevel>,
    /// How full its context window is, in whole percent, where its Harness
    /// says; a closed one keeps its last reading.
    pub(crate) context: Option<u8>,
    /// The last line of what it said.
    pub(crate) last_line: String,
    /// Its tab is closed, or closing.
    pub(crate) closed: bool,
    /// Its tab is the open one.
    pub(crate) open_tab: bool,
    /// Its delegation tree's hue, one of [`hue::HUES`]; `None` for a chat
    /// with no sub-agent.
    pub(crate) hue: Option<u8>,
    /// The Child worktree it runs in; `None` is the root worktree.
    pub(crate) worktree: Option<WorktreeId>,
    /// What its row's worktree mark says, when it runs in a child the
    /// Workspace lists; set by [`worktrees::rows`], `None` here.
    pub(crate) child: Option<worktrees::Child>,
    /// Its parent Session, when it is a sub-agent.
    pub(crate) parent: Option<SessionId>,
    /// What its live work says (phase 22).
    pub(crate) activity: Option<crate::model::activity_marks::Marks>,
}

/// `workspace`'s rows: its open Sessions and, with `show_closed`, those it
/// closed lately ([`recently_closed`]), in their delegation trees' order.
/// A row's hue is the same either way.
pub(crate) fn rows(
    store: &Store,
    tabs: &ChatTabs,
    workspace: WorkspaceId,
    show_closed: bool,
) -> Vec<AgentRow> {
    let mine = tabs.workspaces.get(&workspace);
    let closing = mine.map(|tabs| tabs.closing.as_slice()).unwrap_or_default();
    let open_tab = mine.and_then(|tabs| tabs.active);
    let is_closed =
        |id: SessionId, state: SessionState| state == SessionState::Closed || closing.contains(&id);
    let everyone = listed(store, tabs, workspace);
    let hues = hue::hues(&everyone, parent_in(store));
    let shown: Vec<_> = everyone
        .into_iter()
        .filter(|summary| show_closed || !is_closed(summary.id, summary.state))
        .collect();
    in_trees(&shown, parent_in(store))
        .into_iter()
        .map(|(summary, depth)| {
            let closed = is_closed(summary.id, summary.state);
            AgentRow {
                session: summary.id,
                kind: kind(summary),
                depth,
                name: label(Some(summary)).to_owned(),
                mark: if closed {
                    Mark::Idle
                } else {
                    mark(summary.state, summary.shows_unread())
                },
                harness: summary.harness,
                model: summary.model.clone(),
                thinking: summary.thinking,
                context: summary.context.map(percent),
                last_line: summary.last_line.trim().to_owned(),
                closed,
                open_tab: open_tab == Some(TabKey::Session(summary.id)),
                hue: hues.get(&summary.id).copied(),
                worktree: summary.worktree,
                child: None,
                parent: summary.parent,
                activity: crate::model::activity_marks::Marks::of(&summary.activity),
            }
        })
        .collect()
}

/// The hue of each of `workspace`'s Sessions whose delegation tree has one,
/// as the Agents tab gives it: what the chat tab strip tints its tabs with.
pub(crate) fn tree_hues(
    store: &Store,
    tabs: &ChatTabs,
    workspace: WorkspaceId,
) -> HashMap<SessionId, u8> {
    hue::hues(&listed(store, tabs, workspace), parent_in(store))
}

/// `workspace`'s Sessions the Agents tab can list: the open ones and those
/// it closed lately ([`recently_closed`]). Hues are worked out over these
/// alone, so hiding the closed ones changes none.
fn listed<'a>(
    store: &'a Store,
    tabs: &ChatTabs,
    workspace: WorkspaceId,
) -> Vec<&'a SessionSummary> {
    let closing = tabs
        .workspaces
        .get(&workspace)
        .map(|tabs| tabs.closing.as_slice())
        .unwrap_or_default();
    let recent = recently_closed(store, tabs, workspace);
    store
        .sessions_of(workspace)
        .filter(|summary| {
            let closed = summary.state == SessionState::Closed || closing.contains(&summary.id);
            !closed || recent.iter().any(|tab| tab.session == summary.id)
        })
        .collect()
}

/// Any Session's parent, as `store` knows it.
fn parent_in(store: &Store) -> impl Fn(SessionId) -> Option<SessionId> + '_ {
    |id| store.sessions.get(&id).and_then(|summary| summary.parent)
}

/// How many of `rows` are open: the tab's count.
pub(crate) fn open_count(rows: &[AgentRow]) -> usize {
    rows.iter().filter(|row| !row.closed).count()
}

/// `usage` as a whole percent of its window.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share from 0 to 1, as a whole percent"
)]
fn percent(usage: ensemblr_client::ContextUsage) -> u8 {
    (fullness(usage) * 100.).round() as u8
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ContextUsage, SessionState, SessionSummary, WorkspacesEvent};
    use ensemblr_core::activity::Mark;
    use ensemblr_core::{HarnessId, SessionId};

    use super::{open_count, rows};
    use crate::model::chat::sub_agent::Kind;
    use crate::model::chat::{ChatTabs, TabKey};
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::workspace_id;

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn session(n: u128, depth: u8, parent: Option<u128>, state: SessionState) -> SessionSummary {
        SessionSummary {
            depth,
            parent: parent.map(id),
            rank: format!("{n:04}"),
            ..SessionSummary::new(id(n), workspace_id(1), HarnessId::ClaudeCode, None, state)
        }
    }

    fn closed_at(mut summary: SessionSummary, at: Option<i64>) -> SessionSummary {
        summary.state = SessionState::Closed;
        summary.closed_at = at;
        summary
    }

    fn store(sessions: Vec<SessionSummary>) -> Store {
        let mut store = Store::default();
        store.apply(WorkspacesEvent::SessionsChanged(sessions));
        store
    }

    /// `(session, depth)` of each row.
    fn listed(store: &Store, tabs: &ChatTabs) -> Vec<(u128, u8)> {
        rows(store, tabs, workspace_id(1), true)
            .into_iter()
            .map(|row| (row.session.uuid().as_u128(), row.depth))
            .collect()
    }

    /// An Orchestrator (1) with a Manager (2) that has two Leaves (3, 4),
    /// and a second chat (5).
    fn delegation() -> Vec<SessionSummary> {
        vec![
            session(1, 0, None, SessionState::Running),
            session(2, 1, Some(1), SessionState::Running),
            session(4, 2, Some(2), SessionState::Idle),
            session(3, 2, Some(2), SessionState::Running),
            session(5, 0, None, SessionState::Idle),
        ]
    }

    #[test]
    fn the_rows_follow_the_delegation_trees_with_their_depth_and_kind() {
        let store = store(delegation());
        let tabs = ChatTabs::default();
        assert_eq!(
            listed(&store, &tabs),
            vec![(1, 0), (2, 1), (3, 2), (4, 2), (5, 0)]
        );
        let kinds: Vec<Kind> = rows(&store, &tabs, workspace_id(1), true)
            .iter()
            .map(|row| row.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                Kind::Chat,
                Kind::Manager,
                Kind::Leaf,
                Kind::Leaf,
                Kind::Chat
            ]
        );
    }

    #[test]
    fn a_workspace_lists_only_its_own_sessions() {
        let mut other = session(9, 0, None, SessionState::Idle);
        other.workspace = workspace_id(2);
        let mut sessions = delegation();
        sessions.push(other);
        let store = store(sessions);
        assert_eq!(listed(&store, &ChatTabs::default()).len(), 5);
        assert_eq!(
            rows(&store, &ChatTabs::default(), workspace_id(2), true)
                .iter()
                .map(|row| row.session)
                .collect::<Vec<_>>(),
            [id(9)]
        );
    }

    #[test]
    fn recently_closed_sessions_are_listed_flagged_and_idle_and_older_ones_are_not() {
        let mut sessions = delegation();
        sessions.push(closed_at(
            session(6, 2, Some(2), SessionState::Idle),
            Some(500),
        ));
        sessions.push(closed_at(session(7, 0, None, SessionState::Idle), None));
        let store = store(sessions);
        let rows = rows(&store, &ChatTabs::default(), workspace_id(1), true);

        let closed: Vec<(u128, bool)> = rows
            .iter()
            .map(|row| (row.session.uuid().as_u128(), row.closed))
            .collect();
        // The closed Leaf sits in its Manager's tree; the one closed before
        // closes were timed isn't listed.
        assert_eq!(
            closed,
            vec![
                (1, false),
                (2, false),
                (3, false),
                (4, false),
                (6, true),
                (5, false)
            ]
        );
        let leaf = rows.iter().find(|row| row.session == id(6)).unwrap();
        assert_eq!(leaf.mark, Mark::Idle);
        assert_eq!((leaf.kind, leaf.depth), (Kind::Leaf, 2));
        assert_eq!(open_count(&rows), 5);
    }

    #[test]
    fn a_session_closing_now_is_flagged_closed_before_the_daemon_answers() {
        let store = store(delegation());
        let mut tabs = ChatTabs::default();
        tabs.closing(workspace_id(1), id(3));
        let rows = rows(&store, &tabs, workspace_id(1), true);
        let flags: Vec<(u128, bool)> = rows
            .iter()
            .map(|row| (row.session.uuid().as_u128(), row.closed))
            .collect();
        assert!(flags.contains(&(3, true)));
        assert!(flags.contains(&(4, false)));
        assert_eq!(open_count(&rows), 4);
    }

    #[test]
    fn a_closed_leaf_whose_manager_is_not_listed_stands_as_a_root() {
        let store = store(vec![
            closed_at(session(2, 1, Some(1), SessionState::Idle), None),
            closed_at(session(3, 2, Some(2), SessionState::Idle), Some(10)),
        ]);
        assert_eq!(listed(&store, &ChatTabs::default()), vec![(3, 0)]);
    }

    #[test]
    fn only_the_open_tab_is_flagged() {
        let store = store(delegation());
        let mut tabs = ChatTabs::default();
        tabs.workspaces.entry(workspace_id(1)).or_default().active = Some(TabKey::Session(id(3)));
        let open: Vec<u128> = rows(&store, &tabs, workspace_id(1), true)
            .iter()
            .filter(|row| row.open_tab)
            .map(|row| row.session.uuid().as_u128())
            .collect();
        assert_eq!(open, [3]);

        // A draft tab in front flags no Session.
        tabs.workspaces.entry(workspace_id(1)).or_default().active = Some(TabKey::Draft(1));
        assert!(
            rows(&store, &tabs, workspace_id(1), true)
                .iter()
                .all(|row| !row.open_tab)
        );
    }

    #[test]
    fn a_row_says_what_its_session_says() {
        let named = SessionSummary {
            name: Some("Fix the login redirect".to_owned()),
            context: Some(ContextUsage {
                used: 74_000,
                window: 200_000,
            }),
            last_line: "  Running the tests.  ".to_owned(),
            model: Some("claude-opus-5-5".to_owned()),
            ..session(1, 0, None, SessionState::Running)
        };
        let unnamed = SessionSummary {
            name: Some("   ".to_owned()),
            unread: 2,
            ..session(2, 0, None, SessionState::Idle)
        };
        let store = store(vec![named, unnamed]);
        let rows = rows(&store, &ChatTabs::default(), workspace_id(1), true);

        assert_eq!(rows[0].name, "Fix the login redirect");
        assert_eq!(rows[0].mark, Mark::Working);
        assert_eq!(rows[0].context, Some(37));
        assert_eq!(rows[0].last_line, "Running the tests.");
        assert_eq!(rows[0].model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(rows[1].name, "New chat", "an unnamed tab's name");
        assert_eq!(rows[1].mark, Mark::Finished, "unread and idle");
        assert_eq!(rows[1].context, None);
    }

    #[test]
    fn a_sub_agent_with_unread_entries_is_never_finished() {
        let root = session(1, 0, None, SessionState::Idle);
        let leaf = SessionSummary {
            unread: 3,
            ..session(2, 1, Some(1), SessionState::Idle)
        };
        let store = store(vec![root, leaf]);
        let rows = rows(&store, &ChatTabs::default(), workspace_id(1), true);

        assert_eq!(rows[1].session, id(2));
        assert_eq!(rows[1].mark, Mark::Idle, "ADR 0158: no Finished check");
    }

    #[test]
    fn a_context_reading_is_a_whole_percent_clamped_to_its_window() {
        let at = |used, window| SessionSummary {
            context: Some(ContextUsage { used, window }),
            ..session(1, 0, None, SessionState::Idle)
        };
        let reading = |summary| {
            rows(
                &store(vec![summary]),
                &ChatTabs::default(),
                workspace_id(1),
                true,
            )[0]
            .context
        };
        assert_eq!(reading(at(10, 0)), Some(0));
        assert_eq!(reading(at(300_000, 200_000)), Some(100));
    }

    #[test]
    fn a_workspace_without_sessions_has_no_rows() {
        assert_eq!(
            rows(
                &Store::default(),
                &ChatTabs::default(),
                workspace_id(1),
                true
            ),
            Vec::new()
        );
        assert_eq!(open_count(&[]), 0);
    }

    /// The delegation, its Leaf 6 closed lately and its chat 5 closing now.
    fn with_closed() -> (Store, ChatTabs) {
        let mut sessions = delegation();
        sessions.push(closed_at(
            session(6, 2, Some(2), SessionState::Idle),
            Some(500),
        ));
        let mut tabs = ChatTabs::default();
        tabs.closing(workspace_id(1), id(5));
        (store(sessions), tabs)
    }

    #[test]
    fn closed_sessions_are_left_out_unless_the_tab_shows_them() {
        let (store, tabs) = with_closed();
        let ids = |show_closed| -> Vec<u128> {
            rows(&store, &tabs, workspace_id(1), show_closed)
                .iter()
                .map(|row| row.session.uuid().as_u128())
                .collect()
        };
        assert_eq!(ids(false), [1, 2, 3, 4]);
        assert_eq!(ids(true), [1, 2, 3, 4, 6, 5]);
    }

    #[test]
    fn hiding_closed_sessions_changes_neither_the_open_count_nor_a_hue() {
        let (store, tabs) = with_closed();
        let shown = rows(&store, &tabs, workspace_id(1), true);
        let hidden = rows(&store, &tabs, workspace_id(1), false);
        assert_eq!(open_count(&shown), open_count(&hidden));
        for row in &hidden {
            let same = shown.iter().find(|other| other.session == row.session);
            assert_eq!(same.map(|other| other.hue), Some(row.hue));
        }
    }

    #[test]
    fn a_tree_shares_one_hue_and_a_chat_without_sub_agents_has_none() {
        let store = store(delegation());
        let tabs = ChatTabs::default();
        let hues: Vec<Option<u8>> = rows(&store, &tabs, workspace_id(1), true)
            .iter()
            .map(|row| row.hue)
            .collect();
        assert!(hues[0].is_some());
        assert_eq!(hues[..4], [hues[0]; 4]);
        assert_eq!(hues[4], None);
        assert_eq!(
            super::tree_hues(&store, &tabs, workspace_id(1)).get(&id(3)),
            hues[2].as_ref()
        );
    }
}
