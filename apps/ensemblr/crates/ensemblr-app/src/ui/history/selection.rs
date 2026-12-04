//! Which archived Workspaces History has ticked for Delete N: plain data,
//! kept by id, so a tick holds while the rows around it change. Only a
//! row that can be ticked counts: one locked against bulk deletion, or
//! being restored or deleted, can't.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_core::WorkspaceId;

use super::Row;
use crate::model::work_state::Busy;

/// Whether `row`'s box can be ticked: it isn't locked, and nothing in `busy`
/// restores or deletes it.
pub(super) fn can_tick(row: &Row, busy: &BTreeMap<WorkspaceId, Busy>) -> bool {
    !row.locked && !busy.contains_key(&row.id)
}

/// The Workspaces of `rows` whose boxes can be ticked, in the rows' order.
pub(super) fn tickable(rows: &[Row], busy: &BTreeMap<WorkspaceId, Busy>) -> Vec<WorkspaceId> {
    rows.iter()
        .filter(|row| can_tick(row, busy))
        .map(|row| row.id)
        .collect()
}

/// The select-all box over the rows that can be ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum All {
    /// None ticked, or nothing to tick.
    None,
    /// Some ticked, not all.
    Some,
    /// Every row that can be ticked is.
    Every,
}

/// The ticked Workspaces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Selection(BTreeSet<WorkspaceId>);

impl Selection {
    /// Whether `workspace` is ticked.
    pub(crate) fn contains(&self, workspace: WorkspaceId) -> bool {
        self.0.contains(&workspace)
    }

    /// How many are ticked.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether none is.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The ticked Workspaces, oldest first.
    pub(crate) fn ids(&self) -> impl Iterator<Item = WorkspaceId> + '_ {
        self.0.iter().copied()
    }

    /// This one with `workspace` ticked if it wasn't, and not if it was.
    #[must_use]
    pub(crate) fn toggled(&self, workspace: WorkspaceId) -> Self {
        let mut ticked = self.0.clone();
        if !ticked.remove(&workspace) {
            ticked.insert(workspace);
        }
        Self(ticked)
    }

    /// This one with only the Workspaces still in `tickable`: a row that
    /// was locked, restored, deleted or started being either drops out.
    #[must_use]
    pub(crate) fn pruned(&self, tickable: &[WorkspaceId]) -> Self {
        Self(
            tickable
                .iter()
                .copied()
                .filter(|workspace| self.0.contains(workspace))
                .collect(),
        )
    }

    /// The select-all box's state over `tickable`.
    pub(crate) fn all(&self, tickable: &[WorkspaceId]) -> All {
        let ticked = tickable
            .iter()
            .filter(|workspace| self.0.contains(workspace))
            .count();
        match ticked {
            0 => All::None,
            ticked if ticked == tickable.len() => All::Every,
            _ => All::Some,
        }
    }

    /// What a click on the select-all box leaves: none when every row was
    /// ticked, otherwise every row of `tickable`.
    #[must_use]
    pub(crate) fn select_all_clicked(&self, tickable: &[WorkspaceId]) -> Self {
        match self.all(tickable) {
            All::Every => Self::default(),
            All::None | All::Some => Self(tickable.iter().copied().collect()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ensemblr_core::{Lifecycle, WorkspaceId};

    use super::{All, Selection, tickable};
    use crate::model::work_state::Busy;
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::{workspace, workspace_id};
    use crate::ui::history::{Row, rows};

    fn ids(ns: &[u128]) -> Vec<WorkspaceId> {
        ns.iter().map(|n| workspace_id(*n)).collect()
    }

    fn ticked(ns: &[u128]) -> Selection {
        ns.iter().fold(Selection::default(), |selection, n| {
            selection.toggled(workspace_id(*n))
        })
    }

    #[test]
    fn a_click_ticks_a_row_and_a_second_click_unticks_it() {
        let once = Selection::default().toggled(workspace_id(1));
        assert!(once.contains(workspace_id(1)));
        assert_eq!(once.len(), 1);
        let twice = once.toggled(workspace_id(1));
        assert!(twice.is_empty());
        // The first is left as it was.
        assert!(once.contains(workspace_id(1)));
    }

    #[test]
    fn restored_deleted_and_busy_rows_drop_out() {
        let selection = ticked(&[1, 2, 3]);
        let pruned = selection.pruned(&ids(&[1, 3, 4]));
        assert_eq!(pruned.ids().collect::<Vec<_>>(), ids(&[1, 3]));
        assert!(selection.pruned(&[]).is_empty());
    }

    #[test]
    fn the_select_all_box_is_ticked_only_when_every_row_is() {
        let tickable = ids(&[1, 2, 3]);
        assert_eq!(Selection::default().all(&tickable), All::None);
        assert_eq!(ticked(&[2]).all(&tickable), All::Some);
        assert_eq!(ticked(&[1, 2, 3]).all(&tickable), All::Every);
        // A tick on a row that has gone doesn't count.
        assert_eq!(ticked(&[9]).all(&tickable), All::None);
        assert_eq!(Selection::default().all(&[]), All::None);
    }

    #[test]
    fn select_all_ticks_every_row_unless_every_row_is_ticked() {
        let tickable = ids(&[1, 2, 3]);
        let from_none = Selection::default().select_all_clicked(&tickable);
        assert_eq!(from_none.ids().collect::<Vec<_>>(), tickable);
        let from_some = ticked(&[2]).select_all_clicked(&tickable);
        assert_eq!(from_some.ids().collect::<Vec<_>>(), tickable);
        assert!(from_none.select_all_clicked(&tickable).is_empty());
    }

    /// The rows of archived Workspaces 1 to 3, those numbered in `locked`
    /// locked.
    fn archived(locked: &[u128]) -> Vec<Row> {
        let mut store = Store::default();
        for n in 1..=3 {
            let mut summary = workspace(n, 1, "Old work");
            summary.lifecycle = Lifecycle::Archived;
            summary.locked = locked.contains(&n);
            store.workspaces.insert(workspace_id(n), summary);
        }
        rows(&store, None)
    }

    #[test]
    fn locked_and_busy_rows_cannot_be_ticked() {
        let busy = BTreeMap::from([(workspace_id(1), Busy::Deleting)]);
        assert_eq!(tickable(&archived(&[2]), &busy), ids(&[3]));
        assert_eq!(tickable(&archived(&[]), &BTreeMap::new()), ids(&[3, 2, 1]));
    }

    #[test]
    fn select_all_skips_locked_rows_and_is_ticked_without_them() {
        let tickable = tickable(&archived(&[2]), &BTreeMap::new());
        let every = Selection::default().select_all_clicked(&tickable);
        assert_eq!(every.ids().collect::<Vec<_>>(), ids(&[1, 3]));
        assert_eq!(every.all(&tickable), All::Every);
    }

    #[test]
    fn locking_a_ticked_row_unticks_it() {
        let pruned = ticked(&[1, 2]).pruned(&tickable(&archived(&[2]), &BTreeMap::new()));
        assert_eq!(pruned.ids().collect::<Vec<_>>(), ids(&[1]));
    }
}
