//! Phase 16's commands (Builder C's, from step 0): Move here, Stop and
//! move here, Keep it there, inviting a Collaborator, showing Orphaned
//! changes, and the Account's Sign In, Sign Out and Sync Now, and mapping
//! or cloning a Project another Machine opened. Phase 7's table gets them
//! through one [`CommandId::Sync`], so this file is their table,
//! availability and actions, and [`super::all`] lays them out with the
//! rest; each is in a menu, so the macOS menu bar stays complete.

pub(crate) mod handlers;

use gpui::{Action, actions};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::model::sync::LeaseFact;

actions!(
    ensemblr,
    [
        /// Asks the Machine that holds the selected Workspace for it.
        MoveWorkspaceHere,
        /// Asks for it, stopping the holder's turns and run scripts first.
        StopAndMoveWorkspaceHere,
        /// Stops asking, and drops the messages that waited.
        KeepWorkspaceThere,
        /// Invites another Account to the selected Workspace.
        InviteCollaborator,
        /// Shows the changes an Orphaned ref keeps.
        ShowOrphanedChanges,
        /// Runs a sync round now.
        SyncNow,
        /// Signs this Machine in to a Sync server.
        SignInToSync,
        /// Signs this Machine out.
        SignOutOfSync,
        /// Maps a Project another Machine opened to a clone here, or
        /// clones it.
        MapOrCloneProject,
    ]
);

/// Every phase 16 command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum SyncCommand {
    MoveHere,
    StopAndMoveHere,
    KeepItThere,
    InviteCollaborator,
    ShowOrphaned,
    SyncNow,
    SignIn,
    SignOut,
    MapOrCloneProject,
}

impl SyncCommand {
    /// Every one, in the table's order: what the tests hold the table to.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 9] = [
        Self::MoveHere,
        Self::StopAndMoveHere,
        Self::KeepItThere,
        Self::InviteCollaborator,
        Self::ShowOrphaned,
        Self::MapOrCloneProject,
        Self::SignIn,
        Self::SignOut,
        Self::SyncNow,
    ];
}

/// Why a phase 16 command can't run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum SyncReason {
    /// This Machine isn't signed in.
    NotSignedIn,
    /// This Machine is signed in already.
    SignedIn,
    /// This Machine holds the selected Workspace already.
    HeldHere,
    /// This Machine isn't asking for the selected Workspace.
    NotAsking,
}

/// A phase 16 command's entry.
const fn command(id: SyncCommand, places: &'static [(MenuPlace, u8)]) -> Command {
    Command {
        id: CommandId::Sync(id),
        places,
        keys: Keys::None,
        scope: Scope::Window,
    }
}

/// Phase 16's table: the lease's commands in File's group 2 and at the end
/// of a Workspace's own menu's group 2, before Archive; the Account's in
/// the app menu's group 2.
pub(crate) const COMMANDS: &[Command] = &[
    command(
        SyncCommand::MoveHere,
        &[(MenuPlace::File, 2), (MenuPlace::Workspace, 2)],
    ),
    command(
        SyncCommand::StopAndMoveHere,
        &[(MenuPlace::File, 2), (MenuPlace::Workspace, 2)],
    ),
    command(
        SyncCommand::KeepItThere,
        &[(MenuPlace::File, 2), (MenuPlace::Workspace, 2)],
    ),
    command(
        SyncCommand::InviteCollaborator,
        &[(MenuPlace::File, 2), (MenuPlace::Workspace, 2)],
    ),
    command(SyncCommand::ShowOrphaned, &[(MenuPlace::File, 2)]),
    command(SyncCommand::MapOrCloneProject, &[(MenuPlace::File, 2)]),
    command(SyncCommand::SignIn, &[(MenuPlace::App, 2)]),
    command(SyncCommand::SignOut, &[(MenuPlace::App, 2)]),
    command(SyncCommand::SyncNow, &[(MenuPlace::App, 2)]),
];

/// Whether `id` can run in `ctx`: with the window open and the daemon
/// connected; the Account's by whether this Machine is signed in; the
/// lease's on a selected Workspace, by its lease.
pub(crate) fn availability(id: SyncCommand, ctx: &Ctx) -> Availability {
    use Availability::{Disabled, Live};
    let open = if !ctx.window_open {
        Disabled(DisabledReason::NoWindow)
    } else if !ctx.connected {
        Disabled(DisabledReason::Disconnected)
    } else {
        Live
    };
    let signed_in = match open {
        Live if !ctx.sync.signed_in => Disabled(DisabledReason::Sync(SyncReason::NotSignedIn)),
        open => open,
    };
    let selected = match signed_in {
        Live if ctx.selected.is_none() => Disabled(DisabledReason::NothingSelected),
        live => live,
    };
    match id {
        SyncCommand::SignIn => match open {
            Live if ctx.sync.signed_in => Disabled(DisabledReason::Sync(SyncReason::SignedIn)),
            open => open,
        },
        SyncCommand::SignOut | SyncCommand::SyncNow | SyncCommand::MapOrCloneProject => signed_in,
        SyncCommand::MoveHere | SyncCommand::StopAndMoveHere => match selected {
            Live if ctx.sync.lease == LeaseFact::Here => {
                Disabled(DisabledReason::Sync(SyncReason::HeldHere))
            }
            live => live,
        },
        SyncCommand::KeepItThere => match selected {
            Live if ctx.sync.lease != LeaseFact::Asking => {
                Disabled(DisabledReason::Sync(SyncReason::NotAsking))
            }
            live => live,
        },
        SyncCommand::InviteCollaborator | SyncCommand::ShowOrphaned => selected,
    }
}

/// The action `id` dispatches.
pub(crate) fn action(id: SyncCommand) -> Box<dyn Action> {
    match id {
        SyncCommand::MoveHere => Box::new(MoveWorkspaceHere),
        SyncCommand::StopAndMoveHere => Box::new(StopAndMoveWorkspaceHere),
        SyncCommand::KeepItThere => Box::new(KeepWorkspaceThere),
        SyncCommand::InviteCollaborator => Box::new(InviteCollaborator),
        SyncCommand::ShowOrphaned => Box::new(ShowOrphanedChanges),
        SyncCommand::SyncNow => Box::new(SyncNow),
        SyncCommand::SignIn => Box::new(SignInToSync),
        SyncCommand::SignOut => Box::new(SignOutOfSync),
        SyncCommand::MapOrCloneProject => Box::new(MapOrCloneProject),
    }
}

#[cfg(test)]
mod tests {
    use super::{COMMANDS, SyncCommand, action, availability};
    use crate::command::tests::contexts;
    use crate::command::{CommandId, Ctx};
    use crate::model::sync::{LeaseFact, SyncCtx};
    use crate::strings::commands::{label, reason};

    #[test]
    fn every_phase_16_command_is_in_the_table_once_with_its_words_and_action() {
        let mut listed: Vec<SyncCommand> = COMMANDS
            .iter()
            .map(|command| match command.id {
                CommandId::Sync(id) => id,
                other => panic!("{other:?} isn't a phase 16 command"),
            })
            .collect();
        listed.sort_unstable();
        let mut all = SyncCommand::ALL.to_vec();
        all.sort_unstable();
        assert_eq!(listed, all);
        for id in SyncCommand::ALL {
            assert!(!label(CommandId::Sync(id)).trim().is_empty(), "{id:?}");
            assert!(!gpui::is_no_action(action(id).as_ref()), "{id:?}");
        }
    }

    #[test]
    fn each_phase_16_command_is_live_once_signed_in_with_its_lease() {
        let contexts = contexts();
        let selected = &contexts[3].1;
        let elsewhere = Ctx {
            sync: SyncCtx {
                signed_in: true,
                lease: LeaseFact::Elsewhere,
            },
            ..selected.clone()
        };
        let asking = Ctx {
            sync: SyncCtx {
                signed_in: true,
                lease: LeaseFact::Asking,
            },
            ..selected.clone()
        };
        for id in SyncCommand::ALL {
            for ctx in [selected, &elsewhere, &asking] {
                if let crate::command::Availability::Disabled(why) = availability(id, ctx) {
                    assert!(!reason(why).trim().is_empty(), "{id:?}");
                }
            }
            let live = [selected, &elsewhere, &asking]
                .iter()
                .any(|ctx| availability(id, ctx).is_live());
            assert!(live, "{id:?} is never live");
        }
        assert!(!availability(SyncCommand::KeepItThere, &elsewhere).is_live());
        assert!(availability(SyncCommand::KeepItThere, &asking).is_live());
        assert!(!availability(SyncCommand::SignIn, &asking).is_live());
    }

    #[test]
    fn move_here_is_offered_only_where_another_machine_has_the_workspace() {
        use crate::command::{Availability, DisabledReason};

        use super::SyncReason;

        let contexts = contexts();
        let selected = &contexts[3].1;
        let with = |signed_in, lease| Ctx {
            sync: SyncCtx { signed_in, lease },
            ..selected.clone()
        };
        let here = with(true, LeaseFact::Here);
        let signed_out = with(false, LeaseFact::Elsewhere);
        assert_eq!(
            availability(SyncCommand::MoveHere, &here),
            Availability::Disabled(DisabledReason::Sync(SyncReason::HeldHere))
        );
        assert!(
            availability(
                SyncCommand::StopAndMoveHere,
                &with(true, LeaseFact::Elsewhere)
            )
            .is_live()
        );
        for id in [
            SyncCommand::MoveHere,
            SyncCommand::SignOut,
            SyncCommand::SyncNow,
            SyncCommand::InviteCollaborator,
        ] {
            assert_eq!(
                availability(id, &signed_out),
                Availability::Disabled(DisabledReason::Sync(SyncReason::NotSignedIn)),
                "{id:?}"
            );
        }
        assert!(availability(SyncCommand::SignIn, &signed_out).is_live());
        assert_eq!(
            availability(SyncCommand::SignIn, &here),
            Availability::Disabled(DisabledReason::Sync(SyncReason::SignedIn))
        );
        let nothing = Ctx {
            selected: None,
            ..here
        };
        assert_eq!(
            availability(SyncCommand::InviteCollaborator, &nothing),
            Availability::Disabled(DisabledReason::NothingSelected)
        );
    }
}
