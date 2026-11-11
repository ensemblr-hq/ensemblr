//! The Agents tab's rows: a Workspace's Sessions, the open ones and those it
//! closed lately, as delegation trees (`model::chat::sub_agent::in_trees`),
//! each row carrying what the tab draws: its kind, how deep it sits, its
//! name, its mark, what it runs on, how full its context is, its last line,
//! whether it is closed and whether its tab is the open one. No GPUI.

use ensemblr_client::SessionState;
use ensemblr_core::activity::Mark;
use ensemblr_core::{HarnessId, SessionId, ThinkingLevel, WorkspaceId};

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
}

/// `workspace`'s rows: its open Sessions and those it closed lately
/// ([`recently_closed`]), in their delegation trees' order.
pub(crate) fn rows(store: &Store, tabs: &ChatTabs, workspace: WorkspaceId) -> Vec<AgentRow> {
    let mine = tabs.workspaces.get(&workspace);
    let closing = mine.map(|tabs| tabs.closing.as_slice()).unwrap_or_default();
    let open_tab = mine.and_then(|tabs| tabs.active);
    let recent = recently_closed(store, tabs, workspace);
    let is_closed =
        |id: SessionId, state: SessionState| state == SessionState::Closed || closing.contains(&id);
    let listed: Vec<_> = store
        .sessions_of(workspace)
        .filter(|summary| {
            !is_closed(summary.id, summary.state)
                || recent.iter().any(|tab| tab.session == summary.id)
        })
        .collect();
    in_trees(&listed, |id| {
        store.sessions.get(&id).and_then(|summary| summary.parent)
    })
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
                mark(summary.state, summary.unread > 0)
            },
            harness: summary.harness,
            model: summary.model.clone(),
            thinking: summary.thinking,
            context: summary.context.map(percent),
            last_line: summary.last_line.trim().to_owned(),
            closed,
            open_tab: open_tab == Some(TabKey::Session(summary.id)),
        }
    })
    .collect()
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
        rows(store, tabs, workspace_id(1))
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
        let kinds: Vec<Kind> = rows(&store, &tabs, workspace_id(1))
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
            rows(&store, &ChatTabs::default(), workspace_id(2))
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
        let rows = rows(&store, &ChatTabs::default(), workspace_id(1));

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
        let rows = rows(&store, &tabs, workspace_id(1));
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
        let open: Vec<u128> = rows(&store, &tabs, workspace_id(1))
            .iter()
            .filter(|row| row.open_tab)
            .map(|row| row.session.uuid().as_u128())
            .collect();
        assert_eq!(open, [3]);

        // A draft tab in front flags no Session.
        tabs.workspaces.entry(workspace_id(1)).or_default().active = Some(TabKey::Draft(1));
        assert!(
            rows(&store, &tabs, workspace_id(1))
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
        let rows = rows(&store, &ChatTabs::default(), workspace_id(1));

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
    fn a_context_reading_is_a_whole_percent_clamped_to_its_window() {
        let at = |used, window| SessionSummary {
            context: Some(ContextUsage { used, window }),
            ..session(1, 0, None, SessionState::Idle)
        };
        let reading =
            |summary| rows(&store(vec![summary]), &ChatTabs::default(), workspace_id(1))[0].context;
        assert_eq!(reading(at(10, 0)), Some(0));
        assert_eq!(reading(at(300_000, 200_000)), Some(100));
    }

    #[test]
    fn a_workspace_without_sessions_has_no_rows() {
        assert_eq!(
            rows(&Store::default(), &ChatTabs::default(), workspace_id(1)),
            Vec::new()
        );
        assert_eq!(open_count(&[]), 0);
    }
}
