//! Phase 16 as plain data (Builder C's, from step 0): the sync overview
//! folded from the daemon's feed, and what the commands' availability
//! depends on.

use ensemblr_client::{LeaseView, SyncOverview};

use crate::state::app::AppState;

/// The sync overview as the daemon last sent it; `None` before the first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SyncModel {
    /// It.
    pub(crate) overview: Option<SyncOverview>,
}

/// The selected Workspace's lease, as the commands see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum LeaseFact {
    /// This Machine holds it, or nothing syncs.
    #[default]
    Here,
    /// Another Machine holds it, or nobody does.
    Elsewhere,
    /// This Machine asked for it and waits.
    Asking,
}

impl LeaseFact {
    /// The fact `lease` makes.
    pub(crate) const fn of(lease: &LeaseView) -> Self {
        match lease {
            LeaseView::Unsynced
            | LeaseView::Here
            | LeaseView::Moving { .. }
            | LeaseView::Releasing { .. } => Self::Here,
            LeaseView::Free | LeaseView::Elsewhere { .. } => Self::Elsewhere,
            LeaseView::Asking { .. } => Self::Asking,
        }
    }
}

/// What phase 16's commands' availability depends on (`command::sync`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SyncCtx {
    /// This Machine is signed in.
    pub(crate) signed_in: bool,
    /// The selected Workspace's lease.
    pub(crate) lease: LeaseFact,
}

impl SyncCtx {
    /// The context `app`'s overview makes for its selected Workspace.
    pub(crate) fn of(app: &AppState) -> Self {
        let Some(overview) = &app.sync().overview else {
            return Self::default();
        };
        let lease = app
            .target()
            .and_then(|selected| {
                overview
                    .workspaces
                    .iter()
                    .find(|view| view.workspace == selected)
            })
            .map_or(LeaseFact::Here, |view| LeaseFact::of(&view.lease));
        Self {
            signed_in: overview.account.is_some(),
            lease,
        }
    }
}
