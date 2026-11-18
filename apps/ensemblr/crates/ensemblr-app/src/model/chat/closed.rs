//! A Workspace's closed tabs, for the Closed tabs button and Reopen
//! Closed Tab (⌘⇧T): its Sessions the daemon closed, or that are closing
//! now, newest first. The daemon keeps them, with when each closed
//! (`SessionSummary::closed_at`), so the list outlives a restart. A
//! Session closed before the daemon timed its close isn't listed: the
//! list is of recent closes, and an old Workspace shouldn't show the
//! button for tabs closed long ago.

use ensemblr_client::SessionState;
use ensemblr_core::{SessionId, WorkspaceId};

use super::ChatTabs;
use crate::model::workspaces::Store;

/// The most closed tabs the list shows. Chats claim the room first:
/// sub-agents, which an Orchestrator closes by the dozen, take only what
/// the closed chats leave, so they never push out a chat the user opened.
pub(crate) const CLOSED_MAX: usize = 20;

/// One closed tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClosedTab {
    /// Its Session.
    pub(crate) session: SessionId,
    /// Its tab's name, once it had one.
    pub(crate) name: Option<String>,
    /// When it closed, in milliseconds since the Unix epoch; `None` while
    /// the daemon hasn't answered.
    pub(crate) closed_at: Option<i64>,
}

/// `workspace`'s closed tabs, newest first: those closing now, then the
/// closed by when they closed, at most [`CLOSED_MAX`], chats before
/// sub-agents.
pub(crate) fn closed(store: &Store, tabs: &ChatTabs, workspace: WorkspaceId) -> Vec<ClosedTab> {
    let closing = tabs
        .workspaces
        .get(&workspace)
        .map(|tabs| tabs.closing.as_slice())
        .unwrap_or_default();
    let mut found: Vec<(u8, i64, ClosedTab)> = store
        .sessions_of(workspace)
        .filter_map(|summary| {
            let now = closing.iter().position(|id| *id == summary.id);
            let newest = match (now, summary.state, summary.closed_at) {
                (Some(at), _, _) => (2, i64::try_from(at).unwrap_or(i64::MAX)),
                (None, SessionState::Closed, Some(at)) => (1, at),
                _ => return None,
            };
            let tab = ClosedTab {
                session: summary.id,
                name: summary.name.clone(),
                closed_at: summary.closed_at.filter(|_| now.is_none()),
            };
            Some((newest.0, newest.1, tab))
        })
        .collect();
    found.sort_unstable_by(|(a, at, tab), (b, bt, other)| {
        (b, bt, other.session).cmp(&(a, at, tab.session))
    });
    let sub_agent = |tab: &ClosedTab| {
        store
            .sessions
            .get(&tab.session)
            .is_some_and(|summary| summary.parent.is_some())
    };
    let chats = found.iter().filter(|(_, _, tab)| !sub_agent(tab)).count();
    // The newest keeps its place whatever it is: Reopen Closed Tab takes it.
    let newest_sub_agent = found.first().is_some_and(|(_, _, tab)| sub_agent(tab));
    let sub_agents = CLOSED_MAX
        .saturating_sub(chats)
        .max(usize::from(newest_sub_agent));
    let mut room = (CLOSED_MAX - sub_agents, sub_agents);
    found
        .into_iter()
        .filter(|(_, _, tab)| {
            let left = if sub_agent(tab) {
                &mut room.1
            } else {
                &mut room.0
            };
            let kept = *left > 0;
            *left = left.saturating_sub(1);
            kept
        })
        .map(|(_, _, tab)| tab)
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
    use ensemblr_core::{HarnessId, SessionId};

    use super::{CLOSED_MAX, closed};
    use crate::model::chat::ChatTabs;
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::workspace_id;

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn session(n: u128, state: SessionState, closed_at: Option<i64>) -> SessionSummary {
        SessionSummary {
            closed_at,
            ..SessionSummary::new(id(n), workspace_id(1), HarnessId::Codex, None, state)
        }
    }

    fn ids(store: &Store, tabs: &ChatTabs) -> Vec<SessionId> {
        closed(store, tabs, workspace_id(1))
            .into_iter()
            .map(|tab| tab.session)
            .collect()
    }

    #[test]
    fn the_closing_come_first_then_the_timed_closes_newest_first_and_the_open_never() {
        let mut store = Store::default();
        store.apply(WorkspacesEvent::SessionsChanged(vec![
            session(1, SessionState::Closed, Some(100)),
            session(2, SessionState::Closed, None),
            session(3, SessionState::Closed, Some(300)),
            session(4, SessionState::Idle, None),
            session(5, SessionState::Running, None),
        ]));
        let mut tabs = ChatTabs::default();
        // Closed before closes were timed: not listed.
        assert_eq!(ids(&store, &tabs), vec![id(3), id(1)]);
        assert_eq!(closed(&store, &tabs, workspace_id(2)), Vec::new());

        // Closed just now, before the daemon answers: newest of all.
        tabs.closing(workspace_id(1), id(4));
        tabs.closing(workspace_id(1), id(5));
        assert_eq!(ids(&store, &tabs), vec![id(5), id(4), id(3), id(1)]);
    }

    #[test]
    fn the_list_keeps_the_newest_few() {
        let mut store = Store::default();
        store.apply(WorkspacesEvent::SessionsChanged(
            (1..=30)
                .map(|n| session(n, SessionState::Closed, Some(i64::try_from(n).unwrap())))
                .collect(),
        ));
        let shown = ids(&store, &ChatTabs::default());
        assert_eq!(shown.len(), CLOSED_MAX);
        assert_eq!(shown.first(), Some(&id(30)));
    }

    #[test]
    fn closed_sub_agents_never_push_a_closed_chat_out() {
        let chat = session(1, SessionState::Closed, Some(1));
        let sub_agents = (2..=40).map(|n| SessionSummary {
            parent: Some(id(1)),
            depth: 1,
            ..session(n, SessionState::Closed, Some(i64::try_from(n).unwrap()))
        });
        let mut store = Store::default();
        store.apply(WorkspacesEvent::SessionsChanged(
            std::iter::once(chat).chain(sub_agents).collect(),
        ));
        let shown = ids(&store, &ChatTabs::default());
        assert_eq!(shown.len(), CLOSED_MAX);
        assert_eq!(
            shown.first(),
            Some(&id(40)),
            "the newest sub-agent fills room"
        );
        assert_eq!(shown.last(), Some(&id(1)), "the chat stays");
    }

    #[test]
    fn the_newest_closed_tab_stays_first_even_a_sub_agent_among_many_chats() {
        let chats =
            (1..=25).map(|n| session(n, SessionState::Closed, Some(i64::try_from(n).unwrap())));
        let sub_agent = SessionSummary {
            parent: Some(id(1)),
            depth: 1,
            ..session(26, SessionState::Closed, Some(26))
        };
        let mut store = Store::default();
        store.apply(WorkspacesEvent::SessionsChanged(
            chats.chain(std::iter::once(sub_agent)).collect(),
        ));
        let shown = ids(&store, &ChatTabs::default());
        assert_eq!(shown.len(), CLOSED_MAX);
        assert_eq!(shown.first(), Some(&id(26)), "what Reopen Closed Tab takes");
    }
}
