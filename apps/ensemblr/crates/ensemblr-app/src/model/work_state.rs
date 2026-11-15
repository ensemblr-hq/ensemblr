//! What is happening to a Workspace that the user has to wait out, as
//! plain data: the daemon's `WorkState`, and the archive, restore, delete
//! or continue the user confirmed a moment ago whose answer hasn't come
//! back. While it
//! is busy its rows and card say so with a spinner, the open Workspace is
//! covered, and its commands wait; with its worktree gone, it offers
//! Restore and Archive.

use std::collections::BTreeMap;

use crate::model::environment::WsKey;
use ensemblr_client::WorkState;

/// Work on a Workspace the user waits out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Busy {
    /// Its worktree is being made.
    Creating,
    /// It is being archived.
    Archiving,
    /// It is being restored.
    Restoring,
    /// It is being deleted.
    Deleting,
    /// It is held for a Move to another Environment (ADR 0194).
    Moving,
    /// Its pull request merged, and it is moving onto a new branch from
    /// its updated base (ADR 0156).
    Continuing,
}

/// Where a Workspace stands for the views that show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    /// Nothing is happening to it; it is usable.
    Ready,
    /// It waits for `Busy`.
    Busy(Busy),
    /// It is live, but its worktree is gone.
    Missing,
}

impl Standing {
    /// What it waits for, while it is busy.
    pub(crate) const fn busy(self) -> Option<Busy> {
        match self {
            Self::Busy(busy) => Some(busy),
            Self::Ready | Self::Missing => None,
        }
    }
}

/// Where a Workspace in `state` stands, `pending` being what the user just
/// asked of it: the daemon's word while it says something is happening,
/// else the request still on its way, so there is no gap between the
/// confirmation and the daemon's first event.
pub(crate) const fn standing(state: WorkState, pending: Option<Busy>) -> Standing {
    match (state, pending) {
        (WorkState::Creating, _) => Standing::Busy(Busy::Creating),
        (WorkState::Archiving, _) => Standing::Busy(Busy::Archiving),
        (WorkState::Restoring, _) => Standing::Busy(Busy::Restoring),
        (WorkState::Deleting, _) => Standing::Busy(Busy::Deleting),
        (WorkState::Moving, _) => Standing::Busy(Busy::Moving),
        (WorkState::Ready | WorkState::Missing, Some(busy)) => Standing::Busy(busy),
        (WorkState::Missing, None) => Standing::Missing,
        (WorkState::Ready, None) => Standing::Ready,
    }
}

/// The Workspaces the user confirmed an archive, a restore or a delete of,
/// each until its request is answered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Pending(BTreeMap<WsKey, Busy>);

impl Pending {
    /// `workspace` waits for `busy` from now on.
    pub(crate) fn hold(&mut self, workspace: WsKey, busy: Busy) {
        self.0.insert(workspace, busy);
    }

    /// `workspace`'s request was answered; whether it was held.
    pub(crate) fn settle(&mut self, workspace: WsKey) -> bool {
        self.0.remove(&workspace).is_some()
    }

    /// What `workspace` waits for, if the user asked for something.
    pub(crate) fn get(&self, workspace: WsKey) -> Option<Busy> {
        self.0.get(&workspace).copied()
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkState;

    use super::{Busy, Pending, Standing, standing};
    use crate::model::environment::{At, UNKNOWN};
    use crate::model::workspaces::testing::workspace_id;

    #[test]
    fn the_daemon_s_work_makes_a_workspace_busy() {
        for (state, busy) in [
            (WorkState::Creating, Busy::Creating),
            (WorkState::Archiving, Busy::Archiving),
            (WorkState::Restoring, Busy::Restoring),
            (WorkState::Deleting, Busy::Deleting),
            (WorkState::Moving, Busy::Moving),
        ] {
            assert_eq!(standing(state, None), Standing::Busy(busy));
            // The daemon's word wins over what the user asked.
            assert_eq!(standing(state, Some(Busy::Archiving)), Standing::Busy(busy));
        }
    }

    #[test]
    fn a_ready_or_missing_workspace_is_busy_while_the_user_s_request_is_on_its_way() {
        assert_eq!(standing(WorkState::Ready, None), Standing::Ready);
        assert_eq!(standing(WorkState::Missing, None), Standing::Missing);
        assert_eq!(
            standing(WorkState::Ready, Some(Busy::Archiving)),
            Standing::Busy(Busy::Archiving)
        );
        assert_eq!(
            standing(WorkState::Missing, Some(Busy::Restoring)),
            Standing::Busy(Busy::Restoring)
        );
        assert_eq!(Standing::Missing.busy(), None);
        assert_eq!(Standing::Busy(Busy::Deleting).busy(), Some(Busy::Deleting));
    }

    #[test]
    fn a_held_workspace_settles_once_its_request_is_answered() {
        let mut pending = Pending::default();
        let key = |n| At::new(UNKNOWN, workspace_id(n));
        let (one, two) = (key(1), key(2));
        pending.hold(one, Busy::Archiving);
        assert_eq!(pending.get(one), Some(Busy::Archiving));
        assert_eq!(pending.get(two), None);
        assert!(pending.settle(one));
        assert!(!pending.settle(one), "settles once");
        assert_eq!(pending, Pending::default());
    }
}
