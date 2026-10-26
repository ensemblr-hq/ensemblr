//! Phase 16's words (ADR 0115; Builder C's, from step 0): the commands'
//! labels, why one can't run, and what each `sync` failure code says.

use ensemblr_client::SyncFailure;

use crate::command::sync::{SyncCommand, SyncReason};

/// What a phase 16 command is called in every menu.
pub(crate) const fn label(id: SyncCommand) -> &'static str {
    match id {
        SyncCommand::MoveHere => "Move Here",
        SyncCommand::StopAndMoveHere => "Stop It and Move Here",
        SyncCommand::KeepItThere => "Keep It There",
        SyncCommand::InviteCollaborator => "Invite Collaborator…",
        SyncCommand::ShowOrphaned => "Show Orphaned Changes",
        SyncCommand::SyncNow => "Sync Now",
        SyncCommand::SignIn => "Sign In to Sync…",
        SyncCommand::SignOut => "Sign Out of Sync…",
        SyncCommand::MapOrCloneProject => "Map or Clone Project…",
    }
}

/// Why a phase 16 command can't run, as a menu's tooltip says it.
pub(crate) const fn reason(why: SyncReason) -> &'static str {
    match why {
        SyncReason::NotSignedIn => "This Machine isn't signed in to a Sync server.",
        SyncReason::SignedIn => "This Machine is signed in already.",
        SyncReason::HeldHere => "This Machine has the Workspace already.",
        SyncReason::NotAsking => "This Machine isn't waiting for the Workspace.",
    }
}

/// What a phase 16 request's failure says, in a toast: the code's English
/// fallback until C words each.
pub(crate) fn failure(failure: &SyncFailure) -> String {
    failure.to_string()
}
