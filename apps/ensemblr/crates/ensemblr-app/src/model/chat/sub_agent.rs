//! A sub-agent's chat tab: a Session another agent started, a Manager at
//! depth 1 or a Leaf at depth 2 (`SessionSummary::depth`). The agent that
//! started it steers it, so its tab takes no message from the user: it
//! shows no composer, only a read-only strip of the model and the context
//! in the composer's place, until the user promotes it to an Orchestrator
//! (`Request::PromoteSession`), which answers its summary at depth 0.

use ensemblr_client::SessionSummary;

use super::TabKey;
use crate::model::workspaces::Store;

/// Whether `summary`'s tab takes messages from the user: a root's does
/// (an Orchestrator, a chat the user opened, a peer or a review), a
/// sub-agent's doesn't.
pub(crate) const fn takes_messages(summary: &SessionSummary) -> bool {
    summary.depth == 0
}

/// Whether `tab` shows a composer: a draft tab's always, a Session's while
/// it takes messages. A Session whose summary hasn't arrived yet shows one,
/// as a draft tab's first message makes it before its summary lands.
pub(crate) fn shows_composer(tab: TabKey, store: &Store) -> bool {
    match tab {
        TabKey::Draft(_) => true,
        TabKey::Session(session) => store.sessions.get(&session).is_none_or(takes_messages),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::{HarnessId, SessionId};

    use super::{shows_composer, takes_messages};
    use crate::model::chat::TabKey;
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::workspace_id;

    fn at_depth(n: u128, depth: u8) -> SessionSummary {
        SessionSummary {
            depth,
            ..SessionSummary::new(
                SessionId::from_uuid(uuid::Uuid::from_u128(n)),
                workspace_id(1),
                HarnessId::ClaudeCode,
                None,
                SessionState::Idle,
            )
        }
    }

    #[test]
    fn a_root_takes_messages_and_a_manager_or_a_leaf_does_not() {
        assert!(takes_messages(&at_depth(1, 0)));
        assert!(!takes_messages(&at_depth(2, 1)));
        assert!(!takes_messages(&at_depth(3, 2)));
    }

    #[test]
    fn a_sub_agents_tab_shows_no_composer_and_a_draft_or_an_unknown_session_does() {
        let mut store = Store::default();
        for summary in [at_depth(1, 0), at_depth(2, 1), at_depth(3, 2)] {
            store.sessions.insert(summary.id, summary);
        }
        let tab = |n: u128| TabKey::Session(SessionId::from_uuid(uuid::Uuid::from_u128(n)));

        assert!(shows_composer(tab(1), &store), "a root");
        assert!(!shows_composer(tab(2), &store), "a Manager");
        assert!(!shows_composer(tab(3), &store), "a Leaf");
        assert!(shows_composer(tab(9), &store), "its summary not here yet");
        assert!(shows_composer(TabKey::Draft(1), &store), "a draft tab");
    }

    #[test]
    fn a_promoted_sub_agent_shows_its_composer() {
        let mut store = Store::default();
        let manager = at_depth(2, 1);
        let id = manager.id;
        store.sessions.insert(id, manager);
        assert!(!shows_composer(TabKey::Session(id), &store));

        store.sessions.insert(id, at_depth(2, 0));
        assert!(shows_composer(TabKey::Session(id), &store));
    }
}
