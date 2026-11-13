//! Which hue each delegation tree takes, so an Orchestrator and the
//! sub-agents it started read as one wherever agents are listed: the Agents
//! tab and the chat tab strip. A tree with a sub-agent takes one of
//! [`HUES`], the theme's chart colours, picked from its root's id, and no
//! two trees of what is listed share one while there are hues to spare. A
//! chat with no sub-agent takes none. The hue only repeats what the nesting
//! already says. No GPUI.

use std::collections::{BTreeSet, HashMap};

use ensemblr_client::SessionSummary;
use ensemblr_core::SessionId;

use crate::model::chat::sub_agent::ancestors;

/// How many hues there are: the theme's five chart colours.
pub(crate) const HUES: u8 = 5;

/// The hue of each of `sessions` whose tree has a sub-agent among them, by
/// Session. A tree is its root's: the topmost ancestor `parent_of` (any
/// Session's parent, listed or not) reaches, so a tree keeps its hue while
/// its root is closed or not listed. Trees take their hues in their roots'
/// id order, each the first free one from its own, so a tree's hue hangs
/// only on the trees before it.
pub(crate) fn hues(
    sessions: &[&SessionSummary],
    parent_of: impl Fn(SessionId) -> Option<SessionId>,
) -> HashMap<SessionId, u8> {
    let rooted: Vec<(SessionId, SessionId)> = sessions
        .iter()
        .map(|summary| {
            let root = ancestors(summary.parent, &parent_of)
                .last()
                .unwrap_or(summary.id);
            (summary.id, root)
        })
        .collect();
    let trees: BTreeSet<SessionId> = rooted
        .iter()
        .filter(|(session, root)| session != root)
        .map(|(_, root)| *root)
        .collect();
    // One bit a hue, set once a tree takes it.
    let mut taken: u8 = 0;
    let by_root: HashMap<SessionId, u8> = trees
        .into_iter()
        .map(|root| {
            let hue = free_hue(own_hue(root), taken);
            taken |= 1 << hue;
            (root, hue)
        })
        .collect();
    rooted
        .into_iter()
        .filter_map(|(session, root)| by_root.get(&root).map(|hue| (session, *hue)))
        .collect()
}

/// The hue `root`'s tree asks for first: its id's.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a remainder below HUES, which fits a u8"
)]
fn own_hue(root: SessionId) -> u8 {
    (root.uuid().as_u128() % u128::from(HUES)) as u8
}

/// The first hue from `wanted` on whose bit isn't set in `taken`; `wanted`
/// itself once every hue is.
fn free_hue(wanted: u8, taken: u8) -> u8 {
    (0..HUES)
        .map(|step| (wanted + step) % HUES)
        .find(|hue| taken & (1 << hue) == 0)
        .unwrap_or(wanted)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::{HarnessId, SessionId};

    use super::{HUES, hues};
    use crate::model::workspaces::testing::workspace_id;

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn session(n: u128, parent: Option<u128>) -> SessionSummary {
        SessionSummary {
            parent: parent.map(id),
            ..SessionSummary::new(
                id(n),
                workspace_id(1),
                HarnessId::ClaudeCode,
                None,
                SessionState::Idle,
            )
        }
    }

    /// `sessions`' hues, every Session's parent read from them.
    fn hued(sessions: &[SessionSummary]) -> HashMap<SessionId, u8> {
        let parents: HashMap<SessionId, SessionId> = sessions
            .iter()
            .filter_map(|summary| summary.parent.map(|parent| (summary.id, parent)))
            .collect();
        let listed: Vec<&SessionSummary> = sessions.iter().collect();
        hues(&listed, |at| parents.get(&at).copied())
    }

    /// An Orchestrator (1) with a Manager (2) that has a Leaf (3); a second
    /// Orchestrator (6) with a Leaf (7); and a chat with no sub-agent (9).
    fn two_trees() -> Vec<SessionSummary> {
        vec![
            session(1, None),
            session(2, Some(1)),
            session(3, Some(2)),
            session(6, None),
            session(7, Some(6)),
            session(9, None),
        ]
    }

    #[test]
    fn an_orchestrator_and_every_sub_agent_it_started_share_one_hue() {
        let hues = hued(&two_trees());
        assert_eq!(hues[&id(1)], hues[&id(2)]);
        assert_eq!(hues[&id(1)], hues[&id(3)]);
        assert_eq!(hues[&id(6)], hues[&id(7)]);
    }

    #[test]
    fn each_tree_takes_a_hue_of_its_own() {
        let hues = hued(&two_trees());
        assert_ne!(hues[&id(1)], hues[&id(6)]);
    }

    #[test]
    fn trees_differ_while_there_are_hues_to_spare_even_when_their_ids_ask_for_one() {
        // Roots 5, 10, 15, 20 and 25 all ask for hue 0.
        let sessions: Vec<SessionSummary> = (1..=u128::from(HUES))
            .flat_map(|n| [session(n * 5, None), session(n * 5 + 1, Some(n * 5))])
            .collect();
        let hues = hued(&sessions);
        let mut roots: Vec<u8> = (1..=u128::from(HUES)).map(|n| hues[&id(n * 5)]).collect();
        roots.sort_unstable();
        assert_eq!(roots, (0..HUES).collect::<Vec<_>>());
    }

    #[test]
    fn a_chat_with_no_sub_agent_takes_no_hue() {
        assert!(!hued(&two_trees()).contains_key(&id(9)));
    }

    #[test]
    fn a_tree_keeps_its_hue_when_a_later_tree_comes_or_goes() {
        let before = hued(&two_trees());
        let mut more = two_trees();
        more.extend([session(40, None), session(41, Some(40))]);
        let after = hued(&more);
        assert_eq!(before[&id(1)], after[&id(1)]);
        assert_eq!(before[&id(6)], after[&id(6)]);
        // And the same Sessions in another order hue alike.
        more.reverse();
        assert_eq!(hued(&more), after);
    }

    #[test]
    fn a_leaf_whose_orchestrator_is_not_listed_keeps_its_trees_hue() {
        let all = hued(&two_trees());
        // Only the Leaf is listed; its parents are still known.
        let parents: HashMap<SessionId, SessionId> = [(id(3), id(2)), (id(2), id(1))].into();
        let leaf = session(3, Some(2));
        let alone = hues(&[&leaf], |at| parents.get(&at).copied());
        assert_eq!(alone[&id(3)], all[&id(1)]);
    }
}
