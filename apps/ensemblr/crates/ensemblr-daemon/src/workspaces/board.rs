//! The Board's column and order (ADR 0105: the daemon's). A move records
//! `ColumnChanged` with the card's new rank, a key between its new
//! neighbours' (`ensemblr_core::board`), so nothing else is renumbered
//! (phase 7).
//!
//! Nothing sorts below the empty rank every Workspace starts with, so a
//! card moved before one that was never moved gives that one, and any
//! never-moved card between them, a rank of its own first, in the order
//! they already had. The same goes for two cards that share a rank, as two
//! Machines moving at once can leave them. Those cards don't move.

use std::sync::Arc;

use ensemblr_core::board::rank_between;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::{BoardColumn, Lifecycle, WorkspaceId};
use ensemblr_protocol::{Failure, Response};

use super::{answer, record};
use crate::shared::Shared;
use crate::state::Records;

/// `SetColumn`: moves `workspace` to `column`, before the card `before`
/// there, or to its end. Each card that takes a rank is held as it is ranked,
/// so nothing else moves it meanwhile.
///
/// # Errors
///
/// [`Failure::UnknownWorkspace`], [`Failure::WorkspaceBusy`] when it or a
/// card that needs a rank is busy, and [`Failure::InvalidRequest`] when
/// `before` isn't a live card in `column`.
pub(crate) fn set_column(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    column: BoardColumn,
    before: Option<WorkspaceId>,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let planned = plan_in(&shared.state.records(), workspace, column, before)?;
    let _others = planned
        .renumber
        .iter()
        .map(|(card, _)| shared.state.workspace_lock(*card))
        .collect::<Result<Vec<_>, _>>()?;
    for (card, rank) in planned.renumber {
        record(
            shared,
            card,
            &WorkspaceEvent::ColumnChanged { column, rank },
            |_| Ok(()),
        )?;
    }
    if let Some(rank) = planned.rank {
        record(
            shared,
            workspace,
            &WorkspaceEvent::ColumnChanged { column, rank },
            |_| Ok(()),
        )?;
    }
    answer(shared, workspace, Vec::new())
}

/// What one move of a ranked thing, a card or a chat tab named by `I`,
/// records.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Move<I> {
    /// Its new rank; `None` when it is where it was asked to go.
    pub(crate) rank: Option<String>,
    /// Those after it that take a rank first, with it.
    pub(crate) renumber: Vec<(I, String)>,
}

impl<I> Default for Move<I> {
    /// A move that records nothing.
    fn default() -> Self {
        Self {
            rank: None,
            renumber: Vec::new(),
        }
    }
}

/// The move of `workspace` to `column` before `before`, from `records`.
///
/// # Errors
///
/// `UnknownWorkspace`, and `InvalidRequest` for a `before` that isn't a card
/// of that column.
fn plan_in(
    records: &Records,
    workspace: WorkspaceId,
    column: BoardColumn,
    before: Option<WorkspaceId>,
) -> Result<Move<WorkspaceId>, Failure> {
    let moving = &records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?
        .workspace;
    let mut cards: Vec<(WorkspaceId, String)> = records
        .workspaces
        .values()
        .map(|entry| &entry.workspace)
        .filter(|card| card.id != workspace)
        .filter(|card| card.column == column && card.lifecycle == Lifecycle::Live)
        .map(|card| (card.id, card.rank.clone()))
        .collect();
    cards.sort_by(|one, two| (&one.1, one.0).cmp(&(&two.1, two.0)));
    let current = (moving.column == column).then_some((moving.rank.as_str(), workspace));
    let at = match before {
        None => cards.len(),
        Some(card) if card == workspace => match current {
            Some(_) => return Ok(Move::default()),
            None => cards.len(),
        },
        Some(card) => cards
            .iter()
            .position(|(id, _)| *id == card)
            .ok_or_else(|| Failure::InvalidRequest {
                field: "before".to_owned(),
            })?,
    };
    Ok(plan(&cards, current, at))
}

/// The move into `others`, the column's live cards or the open tabs but the
/// moving one sorted by `(rank, id)`, at `at` (before `others[at]`, or last).
/// `current` is the moving one's rank and id when it is among them already.
pub(crate) fn plan<I: Copy + Ord>(
    others: &[(I, String)],
    current: Option<(&str, I)>,
    at: usize,
) -> Move<I> {
    if let Some((rank, id)) = current {
        let now = others.partition_point(|(other, held)| (held.as_str(), *other) < (rank, id));
        if now == at {
            return Move::default();
        }
    }
    let below = at
        .checked_sub(1)
        .and_then(|index| others.get(index))
        .map(|(_, rank)| rank.as_str());
    let above = others
        .iter()
        .skip(at)
        .position(|(_, rank)| rank.as_str() > below.unwrap_or_default())
        .map_or(others.len(), |offset| at + offset);
    let ceiling = others.get(above).map(|(_, rank)| rank.as_str());
    let rank = rank_between(below, ceiling);
    let mut last = rank.clone();
    let renumber = others
        .get(at..above)
        .unwrap_or_default()
        .iter()
        .map(|(other, _)| {
            last = rank_between(Some(&last), ceiling);
            (*other, last.clone())
        })
        .collect();
    Move {
        rank: Some(rank),
        renumber,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::WorkspaceId;

    use super::{Move, plan};

    fn ids(count: u128) -> Vec<WorkspaceId> {
        (1..=count)
            .map(|n| WorkspaceId::from_uuid(uuid::Uuid::from_u128(n)))
            .collect()
    }

    /// `cards` with `moved` put in, sorted by `(rank, id)`.
    fn order(
        cards: &[(WorkspaceId, String)],
        moved: WorkspaceId,
        plan: &Move<WorkspaceId>,
    ) -> Vec<WorkspaceId> {
        let mut all: Vec<(WorkspaceId, String)> = cards
            .iter()
            .map(|(card, rank)| {
                let renumbered = plan.renumber.iter().find(|(one, _)| one == card);
                (
                    *card,
                    renumbered.map_or_else(|| rank.clone(), |(_, rank)| rank.clone()),
                )
            })
            .collect();
        all.push((moved, plan.rank.clone().unwrap()));
        all.sort_by(|one, two| (&one.1, one.0).cmp(&(&two.1, two.0)));
        all.into_iter().map(|(card, _)| card).collect()
    }

    #[test]
    fn a_card_takes_a_rank_between_its_neighbours_and_nothing_else_moves() {
        let id = ids(4);
        let cards = vec![
            (id[0], "F".to_owned()),
            (id[1], "V".to_owned()),
            (id[2], "k".to_owned()),
        ];

        let planned = plan(&cards, None, 1);

        assert!(planned.renumber.is_empty(), "{planned:?}");
        assert_eq!(order(&cards, id[3], &planned), [id[0], id[3], id[1], id[2]]);
    }

    #[test]
    fn going_last_ranks_past_the_last_card() {
        let id = ids(3);
        let cards = vec![(id[0], "F".to_owned()), (id[1], "V".to_owned())];

        let planned = plan(&cards, None, 2);

        assert_eq!(order(&cards, id[2], &planned), [id[0], id[1], id[2]]);
        assert!(planned.renumber.is_empty(), "{planned:?}");
    }

    #[test]
    fn going_before_a_card_never_moved_ranks_it_and_those_before_it() {
        let id = ids(4);
        // Never moved: they sort by id, so by creation.
        let cards = vec![
            (id[0], String::new()),
            (id[1], String::new()),
            (id[2], "V".to_owned()),
        ];

        let first = plan(&cards, None, 0);
        assert_eq!(first.renumber.len(), 2);
        assert_eq!(order(&cards, id[3], &first), [id[3], id[0], id[1], id[2]]);

        let between = plan(&cards, None, 1);
        assert_eq!(between.renumber.len(), 1, "only the card after it");
        assert_eq!(order(&cards, id[3], &between), [id[0], id[3], id[1], id[2]]);
    }

    #[test]
    fn two_cards_sharing_a_rank_are_split_by_a_card_between_them() {
        let id = ids(3);
        let cards = vec![(id[0], "V".to_owned()), (id[1], "V".to_owned())];

        let planned = plan(&cards, None, 1);

        assert_eq!(order(&cards, id[2], &planned), [id[0], id[2], id[1]]);
    }

    #[test]
    fn a_card_already_in_place_records_nothing() {
        let id = ids(3);
        let cards = vec![(id[0], "F".to_owned()), (id[2], "k".to_owned())];

        assert_eq!(plan(&cards, Some(("V", id[1])), 1), Move::default());
        assert_ne!(plan(&cards, Some(("V", id[1])), 0), Move::default());
    }
}
