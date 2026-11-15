//! What a busy or missing Workspace says (`model::work_state`): on its
//! sidebar row, its Board card and its History row, over the open
//! Workspace, and why its commands wait.

use crate::model::work_state::Busy;

/// What a row or a card says while `busy` runs.
pub(crate) const fn doing(busy: Busy) -> &'static str {
    match busy {
        Busy::Creating => "Creating…",
        Busy::Archiving => "Archiving…",
        Busy::Restoring => "Restoring…",
        Busy::Deleting => "Deleting…",
        Busy::Moving => "Moving…",
        Busy::Continuing => "Continuing…",
    }
}

/// Why a command, or a message, waits while `busy` runs.
pub(crate) const fn waits(busy: Busy) -> &'static str {
    match busy {
        Busy::Creating => "Wait until this Workspace is created.",
        Busy::Archiving => "Wait until this Workspace is archived.",
        Busy::Restoring => "Wait until this Workspace is restored.",
        Busy::Deleting => "Wait until this Workspace is deleted.",
        Busy::Moving => "Wait until this Workspace is moved.",
        Busy::Continuing => "Wait until this Workspace is on its new branch.",
    }
}

/// The open Workspace's cover while `busy` runs: the line under
/// [`doing`].
pub(crate) const fn cover_line(busy: Busy) -> &'static str {
    match busy {
        Busy::Creating => "Making its worktree.",
        Busy::Archiving => "Stopping its agents and terminals, then removing its worktree.",
        Busy::Restoring => "Putting its worktree back.",
        Busy::Deleting => "Its worktree and archive go for good.",
        Busy::Moving => "Its files and Sessions are going to another Environment.",
        Busy::Continuing => "Fetching its base and starting a new branch from it.",
    }
}

/// A row's, a card's and the open Workspace's line while its worktree is
/// gone.
pub(crate) const MISSING: &str = "Worktree missing";
/// The banner's Restore, in its tooltip.
pub(crate) const RESTORE_TIP: &str = "Put the worktree back on its branch";
/// The banner's archive icon, in its tooltip.
pub(crate) const ARCHIVE_TIP: &str = "Archive… History keeps its work";
