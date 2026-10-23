//! Where a pinned Task sits among the others (ADR 0028), and the ranks
//! Projects and unpinned Tasks are placed by too (ADR 0030).
//!
//! Each pinned Task has a rank, and the lowest comes first. A Task placed
//! between two neighbours takes the rank halfway between theirs, so moving
//! one Task changes one rank. Only when two neighbours' ranks are adjacent
//! does every pinned Task get a new rank, spaced [`GAP`] apart again.

use concierge_core::TaskId;
use concierge_protocol::Failure;
use concierge_store::Reader;

use crate::registry::{Registry, internal};

/// How far apart ranks start, so a Task fits between the same two
/// neighbours sixteen times before they need new ranks.
const GAP: i64 = 1 << 16;

/// The ranks that put `item` just above `before` among `ranked`, the
/// others with their ranks, lowest first. Without `before`, or with one
/// that isn't among them, `item` goes below every one.
///
/// Usually that's one rank, for `item`. When its neighbours have no room
/// between them, it's a new rank for every one, `item` included, in their
/// order. Pinned Tasks and Projects are ranked this way (ADR 0028, 0030).
pub(crate) fn place<Id: Copy + PartialEq>(
    ranked: &[(Id, i64)],
    item: Id,
    before: Option<Id>,
) -> Vec<(Id, i64)> {
    let index = before
        .and_then(|before| ranked.iter().position(|(id, _)| *id == before))
        .unwrap_or(ranked.len());
    let above = index
        .checked_sub(1)
        .and_then(|above| ranked.get(above))
        .map(|(_, rank)| *rank);
    let below = ranked.get(index).map(|(_, rank)| *rank);
    let rank = match (above, below) {
        (None, None) => Some(0),
        (Some(above), None) => above.checked_add(GAP),
        (None, Some(below)) => below.checked_sub(GAP),
        (Some(above), Some(below)) => below
            .checked_sub(above)
            .filter(|room| *room > 1)
            .map(|room| above + room / 2),
    };
    if let Some(rank) = rank {
        return vec![(item, rank)];
    }
    renumber(ranked.iter().map(|(id, _)| *id), item, index)
}

/// New ranks, spaced [`GAP`] apart from 0, for `order` with `item`
/// inserted at `index`.
pub(crate) fn renumber<Id>(
    order: impl IntoIterator<Item = Id>,
    item: Id,
    index: usize,
) -> Vec<(Id, i64)> {
    let mut order: Vec<Id> = order.into_iter().collect();
    order.insert(index.min(order.len()), item);
    order
        .into_iter()
        .zip((0_i64..).map(|place| place * GAP))
        .collect()
}

impl Registry {
    /// Pins `task`, or moves it among the pinned Tasks, so it sits just
    /// above `before`, or below every pinned Task when `before` is `None`
    /// or isn't pinned. A pinned Task placed above itself stays where it
    /// is.
    pub(crate) async fn pin(&self, task: TaskId, before: Option<TaskId>) -> Result<(), Failure> {
        let _pins = self.pins.lock().await;
        // Fails for a Task the store doesn't know.
        let handle = self.task(task).await?;
        let summaries = self
            .shared
            .store
            .read(Reader::tasks)
            .await
            .map_err(|error| internal(&error))?;
        let already = summaries
            .iter()
            .any(|summary| summary.task.id() == task && summary.pinned.is_some());
        if already && before == Some(task) {
            return Ok(());
        }
        let mut pinned: Vec<(TaskId, i64)> = summaries
            .iter()
            .filter(|summary| summary.task.id() != task)
            .filter_map(|summary| Some((summary.task.id(), summary.pinned?)))
            .collect();
        pinned.sort_by_key(|&(id, rank)| (rank, id));
        // Every new rank is given even when one fails, so new ranks never
        // sit among old ones out of order; the first failure is reported.
        let mut failed = None;
        for (id, rank) in place(&pinned, task, before) {
            let moved = if id == task {
                Ok(handle.clone())
            } else {
                self.task(id).await
            };
            let given = match moved {
                Ok(moved) => moved.set_pinned(Some(rank)).reply().await,
                Err(failure) => Err(failure),
            };
            if let Err(failure) = given {
                tracing::warn!(task = %id, %failure, "couldn't give a pinned Task its new place");
                failed.get_or_insert(failure);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// Unpins `task`. A Task that isn't pinned stays as it is.
    pub(crate) async fn unpin(&self, task: TaskId) -> Result<(), Failure> {
        let _pins = self.pins.lock().await;
        self.task(task).await?.set_pinned(None).reply().await
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::TaskId;
    use uuid::Uuid;

    use super::{GAP, place};

    fn task(n: u128) -> TaskId {
        TaskId::from_uuid(Uuid::from_u128(n))
    }

    #[test]
    fn the_first_pinned_task_starts_at_zero() {
        assert_eq!(place(&[], task(1), None), [(task(1), 0)]);
    }

    #[test]
    fn a_task_goes_below_the_others_without_a_place() {
        let pinned = [(task(1), 0), (task(2), GAP)];

        assert_eq!(place(&pinned, task(3), None), [(task(3), 2 * GAP)]);
        // A `before` that isn't pinned counts as none.
        assert_eq!(place(&pinned, task(3), Some(task(9))), [(task(3), 2 * GAP)]);
    }

    #[test]
    fn a_task_goes_halfway_between_its_neighbours_or_above_the_first() {
        let pinned = [(task(1), 0), (task(2), GAP)];

        assert_eq!(place(&pinned, task(3), Some(task(2))), [(task(3), GAP / 2)]);
        assert_eq!(place(&pinned, task(3), Some(task(1))), [(task(3), -GAP)]);
    }

    #[test]
    fn neighbours_with_no_room_between_them_get_new_ranks_for_everyone() {
        let pinned = [(task(1), 0), (task(2), 1), (task(3), 9)];

        assert_eq!(
            place(&pinned, task(4), Some(task(2))),
            [
                (task(1), 0),
                (task(4), GAP),
                (task(2), 2 * GAP),
                (task(3), 3 * GAP)
            ]
        );
    }

    #[test]
    fn ranks_at_the_ends_of_the_range_renumber_instead_of_overflowing() {
        let pinned = [(task(1), i64::MIN), (task(2), i64::MAX)];

        let above = place(&pinned, task(3), Some(task(1)));
        let below = place(&pinned, task(3), None);

        assert_eq!(above[0], (task(3), 0));
        assert_eq!(below.last(), Some(&(task(3), 2 * GAP)));
    }
}
