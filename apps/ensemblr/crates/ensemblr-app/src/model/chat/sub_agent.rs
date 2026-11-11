//! A sub-agent's chat tab: a Session another agent started, a Manager at
//! depth 1 or a Leaf at depth 2 (`SessionSummary::depth`). The agent that
//! started it steers it, so its tab takes no message from the user: it
//! shows no composer, only a read-only strip of the model and the context
//! in the composer's place, until the user promotes it to an Orchestrator
//! (`Request::PromoteSession`), which answers its summary at depth 0.
//!
//! Its tab sits in its parent's group, and the Agents panel nests it under
//! its parent ([`in_trees`]).

use std::collections::{HashMap, HashSet};

use ensemblr_client::SessionSummary;
use ensemblr_core::SessionId;

use super::TabKey;
use crate::model::workspaces::Store;

/// What a Session is in its delegation tree, as its tab and its row in the
/// Agents panel draw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// A root: an Orchestrator, a chat the user opened, a peer or a review.
    Chat,
    /// A Manager, at depth 1.
    Manager,
    /// A Leaf, at depth 2.
    Leaf,
}

/// What `summary` is in its delegation tree.
pub(crate) const fn kind(summary: &SessionSummary) -> Kind {
    match summary.depth {
        0 => Kind::Chat,
        1 => Kind::Manager,
        _ => Kind::Leaf,
    }
}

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

/// How far up a tree a Session's ancestors are looked for: past the
/// deepest a tree goes, so a loop of parents ends.
const CLIMB: usize = 4;

/// `first` and the ancestors above it, nearest first, by `parent_of`, at
/// most [`CLIMB`] of them.
pub(crate) fn ancestors(
    first: Option<SessionId>,
    parent_of: impl Fn(SessionId) -> Option<SessionId>,
) -> impl Iterator<Item = SessionId> {
    std::iter::successors(first, move |at| parent_of(*at)).take(CLIMB)
}

/// `sessions` in their delegation trees' order, each with how deep it sits
/// in what is listed: every root by `(rank, id)`, then its sub-agents depth
/// first, a parent's own by `(rank, id)`. A sub-agent whose parent isn't
/// listed (closed, say) nests under its nearest listed ancestor, found by
/// `parent_of` (any Session's parent, listed or not), and stands as a root
/// of its own, at 0, when none is listed.
pub(crate) fn in_trees<'a>(
    sessions: &[&'a SessionSummary],
    parent_of: impl Fn(SessionId) -> Option<SessionId>,
) -> Vec<(&'a SessionSummary, u8)> {
    let listed: HashSet<SessionId> = sessions.iter().map(|summary| summary.id).collect();
    let mut roots = Vec::new();
    let mut children: HashMap<SessionId, Vec<&'a SessionSummary>> = HashMap::new();
    for &summary in sessions {
        match ancestors(summary.parent, &parent_of)
            .find(|parent| *parent != summary.id && listed.contains(parent))
        {
            Some(parent) => children.entry(parent).or_default().push(summary),
            None => roots.push(summary),
        }
    }
    let by_rank = |a: &&SessionSummary, b: &&SessionSummary| {
        (a.rank.as_str(), a.id).cmp(&(b.rank.as_str(), b.id))
    };
    roots.sort_unstable_by(by_rank);
    for siblings in children.values_mut() {
        siblings.sort_unstable_by(by_rank);
    }
    let mut ordered = Vec::with_capacity(sessions.len());
    let mut seen = HashSet::with_capacity(sessions.len());
    let mut stack: Vec<(&SessionSummary, u8)> =
        roots.into_iter().rev().map(|root| (root, 0)).collect();
    while let Some((summary, depth)) = stack.pop() {
        if !seen.insert(summary.id) {
            continue;
        }
        ordered.push((summary, depth));
        if let Some(own) = children.get(&summary.id) {
            stack.extend(
                own.iter()
                    .rev()
                    .map(|child| (*child, depth.saturating_add(1))),
            );
        }
    }
    // Parents that name each other have no root: each stands alone.
    let mut stranded: Vec<_> = sessions
        .iter()
        .filter(|summary| !seen.contains(&summary.id))
        .copied()
        .collect();
    stranded.sort_unstable_by(by_rank);
    ordered.extend(stranded.into_iter().map(|summary| (summary, 0)));
    ordered
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::{HarnessId, SessionId};

    use super::{Kind, in_trees, kind, shows_composer, takes_messages};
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

    fn child_of(n: u128, depth: u8, parent: u128, rank: &str) -> SessionSummary {
        SessionSummary {
            parent: Some(SessionId::from_uuid(uuid::Uuid::from_u128(parent))),
            rank: rank.to_owned(),
            ..at_depth(n, depth)
        }
    }

    fn listed(sessions: &[SessionSummary]) -> Vec<(u128, u8)> {
        let all: Vec<_> = sessions.iter().collect();
        in_trees(&all, |_| None)
            .into_iter()
            .map(|(summary, depth)| (summary.id.uuid().as_u128(), depth))
            .collect()
    }

    #[test]
    fn a_session_is_a_chat_a_manager_or_a_leaf_by_its_depth() {
        assert_eq!(kind(&at_depth(1, 0)), Kind::Chat);
        assert_eq!(kind(&at_depth(2, 1)), Kind::Manager);
        assert_eq!(kind(&at_depth(3, 2)), Kind::Leaf);
    }

    #[test]
    fn each_root_is_followed_by_its_sub_agents_depth_first_by_rank() {
        let first = SessionSummary {
            rank: "a".to_owned(),
            ..at_depth(1, 0)
        };
        let second = SessionSummary {
            rank: "b".to_owned(),
            ..at_depth(2, 0)
        };
        let sessions = [
            child_of(10, 1, 1, "z"),
            second,
            child_of(11, 1, 1, "c"),
            child_of(20, 2, 11, "a"),
            child_of(30, 1, 2, "a"),
            first,
        ];
        assert_eq!(
            listed(&sessions),
            vec![(1, 0), (11, 1), (20, 2), (10, 1), (2, 0), (30, 1)]
        );
    }

    #[test]
    fn a_sub_agent_whose_parent_is_not_listed_stands_as_a_root() {
        let sessions = [at_depth(1, 0), child_of(5, 2, 4, "")];
        assert_eq!(listed(&sessions), vec![(1, 0), (5, 0)]);
    }

    #[test]
    fn a_leaf_whose_manager_is_not_listed_nests_under_its_orchestrator() {
        let manager = child_of(2, 1, 1, "a");
        let sessions = [at_depth(1, 0), child_of(3, 2, 2, "a"), at_depth(4, 0)];
        let all: Vec<_> = sessions.iter().collect();
        let parent_of = |id: SessionId| (id == manager.id).then_some(manager.parent).flatten();
        let nested: Vec<_> = in_trees(&all, parent_of)
            .into_iter()
            .map(|(summary, depth)| (summary.id.uuid().as_u128(), depth))
            .collect();
        assert_eq!(nested, vec![(1, 0), (3, 1), (4, 0)]);
    }

    #[test]
    fn parents_that_name_each_other_still_list_both_once() {
        let sessions = [child_of(1, 1, 2, "a"), child_of(2, 1, 1, "b")];
        assert_eq!(listed(&sessions), vec![(1, 0), (2, 0)]);
    }
}
