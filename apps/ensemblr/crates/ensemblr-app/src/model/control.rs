//! Which of the control layer's confirmations a Workspace shows (phase 12,
//! Builder B), as plain data: the daemon holds every confirmation an
//! agent's call waits on, and the app shows one at a time in the Workspace
//! it acts in, the tab in front's own first, then the oldest.

use ensemblr_client::PendingConfirmation;
use ensemblr_core::{SessionId, WorkspaceId};

/// The confirmation a Workspace shows, and how many wait there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown<'a> {
    /// The one shown.
    pub(crate) confirmation: &'a PendingConfirmation,
    /// How many wait in the Workspace, it included.
    pub(crate) of: usize,
    /// A tab other than the one in front asked it.
    pub(crate) elsewhere: bool,
}

/// The confirmation `workspace` shows with `front`'s tab in front, from
/// `pending`, oldest first: the tab in front's own, else the oldest. A
/// Workspace's terminal asks with no Session, so it shows whichever tab is
/// in front; so does another tab's, rather than wait unseen.
pub(crate) fn shown(
    pending: &[PendingConfirmation],
    workspace: WorkspaceId,
    front: Option<SessionId>,
) -> Option<Shown<'_>> {
    let mut here = pending
        .iter()
        .filter(|held| held.workspace == Some(workspace));
    let of = here.clone().count();
    let own = here
        .clone()
        .find(|held| held.session.is_some() && held.session == front);
    let confirmation = own.or_else(|| here.next())?;
    Some(Shown {
        confirmation,
        of,
        elsewhere: confirmation.session.is_some() && confirmation.session != front,
    })
}

/// The oldest confirmation of `pending` that names no Workspace, a Concierge
/// Task's creating one. It shows whichever Workspace is open, and when none is.
pub(crate) fn global(pending: &[PendingConfirmation]) -> Option<&PendingConfirmation> {
    pending.iter().find(|held| held.workspace.is_none())
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ConfirmationKind, PendingConfirmation};
    use ensemblr_core::control::ConfirmationId;
    use ensemblr_core::{SessionId, WorkspaceId};

    use super::{global, shown};

    fn uuid(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(0x0197_0000_0000_7000_8000_0000_0000_0000 + n)
    }

    fn confirmation(n: u128) -> ConfirmationId {
        ConfirmationId::from_uuid(uuid(n))
    }

    fn workspace(n: u128) -> WorkspaceId {
        WorkspaceId::from_uuid(uuid(n))
    }

    fn session(n: u128) -> SessionId {
        SessionId::from_uuid(uuid(n))
    }

    /// Confirmation `n` in Workspace `workspace_n`, asked by the tab
    /// `session_n`, or by a terminal when `None`.
    fn pending(n: u128, workspace_n: u128, session_n: Option<u128>) -> PendingConfirmation {
        PendingConfirmation {
            id: confirmation(n),
            workspace: Some(workspace(workspace_n)),
            session: session_n.map(session),
            kind: ConfirmationKind::ControlWrite {
                op: "setWorkspaceStatus".to_owned(),
            },
        }
    }

    #[test]
    fn the_tab_in_front_shows_its_own_first_then_the_oldest() {
        let all = [
            pending(1, 1, Some(10)),
            pending(2, 2, Some(20)),
            pending(3, 1, None),
            pending(4, 1, Some(11)),
        ];
        let seen = |front: Option<u128>| {
            shown(&all, workspace(1), front.map(session))
                .map(|shown| (shown.confirmation.id, shown.of, shown.elsewhere))
        };
        assert_eq!(seen(Some(11)), Some((confirmation(4), 3, false)));
        assert_eq!(
            seen(Some(12)),
            Some((confirmation(1), 3, true)),
            "another tab's waits in view"
        );

        let terminal = shown(&all[2..3], workspace(1), None).map(|shown| shown.elsewhere);
        assert_eq!(terminal, Some(false), "a terminal's is the Workspace's own");
        assert_eq!(shown(&all, workspace(3), None), None);
    }

    #[test]
    fn a_card_without_a_workspace_is_global_and_the_oldest_shows() {
        let creating = |n| PendingConfirmation {
            workspace: None,
            session: None,
            ..pending(n, 1, None)
        };
        let all = [pending(1, 1, None), creating(2), creating(3)];
        assert_eq!(global(&all).map(|held| held.id), Some(confirmation(2)));
        assert_eq!(global(&all[..1]), None);
        assert_eq!(
            shown(&all, workspace(1), None).map(|shown| shown.of),
            Some(1),
            "a global card is in no Workspace's count"
        );
    }
}
