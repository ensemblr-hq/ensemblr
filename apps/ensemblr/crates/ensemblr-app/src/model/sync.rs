//! Phase 16 as plain data (Builder C's, from step 0): the sync overview
//! folded from the daemon's feed, what the commands' availability depends
//! on, and what each view shows of a Workspace's lease, worked out here so
//! the views only draw it.

use ensemblr_client::{
    LeaseView, MachineView, OrphanedRef, RemoteWorkspace, SyncOverview, SyncStatus,
    WorkspaceSyncView,
};
use ensemblr_core::WorkspaceId;

use crate::state::app::AppState;
use crate::strings::sync as words;

/// The sync overview as the daemon last sent it; `None` before the first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SyncModel {
    /// It.
    pub(crate) overview: Option<SyncOverview>,
}

impl SyncModel {
    /// `workspace`'s sync, if the daemon told it.
    pub(crate) fn workspace(&self, workspace: WorkspaceId) -> Option<&WorkspaceSyncView> {
        self.overview
            .as_ref()?
            .workspaces
            .iter()
            .find(|view| view.workspace == workspace)
    }

    /// `workspace`'s lease, if the daemon told it.
    pub(crate) fn lease(&self, workspace: WorkspaceId) -> Option<&LeaseView> {
        self.workspace(workspace).map(|view| &view.lease)
    }

    /// Where sync stands; signed out before the first overview.
    pub(crate) fn status(&self) -> SyncStatus {
        self.overview
            .as_ref()
            .map_or(SyncStatus::SignedOut, |overview| overview.status)
    }

    /// Whether this Machine is signed in.
    pub(crate) fn signed_in(&self) -> bool {
        self.overview
            .as_ref()
            .is_some_and(|overview| overview.account.is_some())
    }

    /// The Workspaces with no worktree here, with their records.
    pub(crate) fn remote(&self) -> Vec<(&WorkspaceSyncView, &RemoteWorkspace)> {
        self.overview
            .iter()
            .flat_map(|overview| &overview.workspaces)
            .filter_map(|view| view.remote.as_ref().map(|remote| (view, remote)))
            .collect()
    }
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

/// What a sidebar row's or a Board card's second line says instead of the
/// agent's last line while the Workspace isn't here: `None` while it is,
/// or nothing syncs.
pub(crate) fn line(lease: &LeaseView) -> Option<String> {
    match lease {
        LeaseView::Unsynced | LeaseView::Here => None,
        LeaseView::Elsewhere { machine } => Some(words::working_on(&words::machine_name(machine))),
        LeaseView::Asking { holder, .. } => Some(words::waiting_for(&words::machine_name(holder))),
        LeaseView::Moving { .. } => Some(words::MOVING_HERE.to_owned()),
        LeaseView::Releasing { to } => Some(words::moving_to(
            to.as_ref().map(words::machine_name).as_deref(),
        )),
        LeaseView::Free => Some(words::ON_NO_MACHINE.to_owned()),
    }
}

/// What the Workspace header shows of its lease: the pill's words, and
/// whether Move here is offered beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pill {
    /// The pill's words.
    pub(crate) words: String,
    /// The pill's tooltip: the whole sentence.
    pub(crate) detail: String,
    /// Whether Move here goes beside it.
    pub(crate) move_here: bool,
}

/// The header's pill for `lease`; `None` while the Workspace is here.
pub(crate) fn pill(lease: &LeaseView) -> Option<Pill> {
    let detail = line(lease)?;
    let (words, move_here) = match lease {
        LeaseView::Elsewhere { machine } => (words::pill_on(&short(machine)), true),
        LeaseView::Free => (words::PILL_FREE.to_owned(), true),
        LeaseView::Asking { .. } => (words::PILL_WAITING.to_owned(), false),
        LeaseView::Moving { .. } | LeaseView::Releasing { .. } => {
            (words::PILL_MOVING.to_owned(), false)
        }
        LeaseView::Unsynced | LeaseView::Here => return None,
    };
    Some(Pill {
        words,
        detail,
        move_here,
    })
}

/// A Machine's name without the app the server's name ends with: the pill
/// is short.
fn short(machine: &MachineView) -> String {
    let name = machine
        .name
        .strip_suffix(" (Ensemblr)")
        .unwrap_or(&machine.name);
    if name.is_empty() {
        words::ANOTHER_MACHINE.to_owned()
    } else {
        name.to_owned()
    }
}

/// What the composer's banner says and offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Banner {
    /// Another Machine has it: Move here.
    Elsewhere {
        /// The sentence.
        text: String,
    },
    /// This Machine waits: Stop it and move here, Keep it there.
    Waiting {
        /// The sentence.
        text: String,
        /// How many messages wait, in words.
        parked: Option<String>,
    },
    /// No Machine has it: Move here.
    Free,
    /// It comes here.
    Moving {
        /// The sentence.
        text: String,
    },
}

/// The composer's banner for `lease`; `None` while the Workspace is here.
pub(crate) fn banner(lease: &LeaseView) -> Option<Banner> {
    match lease {
        LeaseView::Unsynced | LeaseView::Here | LeaseView::Releasing { .. } => None,
        LeaseView::Elsewhere { machine } => Some(Banner::Elsewhere {
            text: words::banner_elsewhere(&words::machine_name(machine)),
        }),
        LeaseView::Asking {
            holder,
            busy,
            parked,
        } => Some(Banner::Waiting {
            text: words::banner_waiting(&words::machine_name(holder), busy),
            parked: words::parked(*parked),
        }),
        LeaseView::Free => Some(Banner::Free),
        LeaseView::Moving { from } => Some(Banner::Moving {
            text: words::banner_moving(from.as_ref().map(words::machine_name).as_deref()),
        }),
    }
}

/// What the Orphaned-ref notice says, for refs this Machine hasn't
/// dismissed: `None` with none.
pub(crate) fn orphaned_notice(orphaned: &[OrphanedRef], dismissed: usize) -> Option<String> {
    let shown = orphaned.get(dismissed..).filter(|left| !left.is_empty())?;
    let machine = words::machine_name(&shown.last()?.machine);
    Some(words::orphaned(shown.len(), &machine))
}

/// How the sidebar footer marks sync's status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Synced: the finished dot.
    Fine,
    /// A round runs: the working mark.
    Busy,
    /// Signed out or offline: the idle ring.
    Quiet,
    /// Something to fix: the failed triangle.
    Problem,
}

/// The footer's tone for `status`.
pub(crate) const fn tone(status: SyncStatus) -> Tone {
    match status {
        SyncStatus::Synced { .. } => Tone::Fine,
        SyncStatus::Syncing => Tone::Busy,
        SyncStatus::SignedOut | SyncStatus::Offline { .. } => Tone::Quiet,
        SyncStatus::ClockAhead
        | SyncStatus::ServerTooOld
        | SyncStatus::RestoredFromBackup
        | SyncStatus::SignedOutElsewhere => Tone::Problem,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{Busy, LeaseView, MachineApp, MachineView, OrphanedRef, SyncStatus};

    use super::{Banner, Tone, banner, line, orphaned_notice, pill, tone};

    fn brahms() -> MachineView {
        MachineView {
            id: "00000000-0000-0000-0000-000000000002".parse().unwrap(),
            name: "brahms (Ensemblr)".to_owned(),
            app: MachineApp::Ensemblr,
            email: None,
        }
    }

    #[test]
    fn a_lease_here_draws_nothing_and_one_elsewhere_names_the_machine() {
        assert_eq!(line(&LeaseView::Here), None);
        assert_eq!(line(&LeaseView::Unsynced), None);
        assert_eq!(pill(&LeaseView::Here), None);
        let elsewhere = LeaseView::Elsewhere { machine: brahms() };
        assert_eq!(line(&elsewhere).as_deref(), Some("Working on brahms"));
        let pill = pill(&elsewhere).unwrap();
        assert_eq!(pill.words, "On brahms");
        assert!(pill.move_here);
        assert!(matches!(banner(&elsewhere), Some(Banner::Elsewhere { .. })));
    }

    #[test]
    fn waiting_says_why_and_how_many_messages_wait() {
        let asking = LeaseView::Asking {
            holder: brahms(),
            busy: vec![Busy::RunScript {
                name: "dev".to_owned(),
            }],
            parked: 2,
        };
        assert_eq!(
            banner(&asking),
            Some(Banner::Waiting {
                text: "Waiting for brahms (dev is running)".to_owned(),
                parked: Some("2 messages wait to be sent here".to_owned()),
            })
        );
        assert!(!pill(&asking).unwrap().move_here);
    }

    #[test]
    fn an_orphaned_notice_shows_until_dismissed_and_the_status_has_a_tone() {
        let orphan = OrphanedRef {
            name: "refs/ensemblr/orphaned/w/m/t".to_owned(),
            machine: brahms(),
            at: 0,
        };
        assert!(orphaned_notice(std::slice::from_ref(&orphan), 0).is_some());
        assert_eq!(orphaned_notice(&[orphan], 1), None);
        assert_eq!(tone(SyncStatus::Synced { at: 0 }), Tone::Fine);
        assert_eq!(tone(SyncStatus::ServerTooOld), Tone::Problem);
        assert_eq!(tone(SyncStatus::SignedOut), Tone::Quiet);
    }
}
