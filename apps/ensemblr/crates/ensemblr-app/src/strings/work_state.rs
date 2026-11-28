//! What a busy or missing Workspace says (`model::work_state`): on its
//! sidebar row, its Board card and its History row, over the open
//! Workspace, and why its commands wait. The words are in the catalogue's
//! `work_state.ftl`.

use ensemblr_lang::Msg;

use crate::model::work_state::Busy;
use crate::strings::{msg, tr};

/// What a row or a card says while `busy` runs.
pub(crate) fn doing(busy: Busy) -> &'static str {
    match busy {
        Busy::Creating => tr("work-state-doing-creating"),
        Busy::Archiving => tr("work-state-doing-archiving"),
        Busy::Restoring => tr("work-state-doing-restoring"),
        Busy::Deleting => tr("work-state-doing-deleting"),
        Busy::Moving => tr("work-state-doing-moving"),
        Busy::Continuing => tr("work-state-doing-continuing"),
    }
}

/// Why a command, or a message, waits while `busy` runs.
pub(crate) fn waits(busy: Busy) -> &'static str {
    match busy {
        Busy::Creating => tr("work-state-waits-creating"),
        Busy::Archiving => tr("work-state-waits-archiving"),
        Busy::Restoring => tr("work-state-waits-restoring"),
        Busy::Deleting => tr("work-state-waits-deleting"),
        Busy::Moving => tr("work-state-waits-moving"),
        Busy::Continuing => tr("work-state-waits-continuing"),
    }
}

/// The open Workspace's cover while `busy` runs: the line under
/// [`doing`].
pub(crate) fn cover_line(busy: Busy) -> &'static str {
    match busy {
        Busy::Creating => tr("work-state-cover-creating"),
        Busy::Archiving => tr("work-state-cover-archiving"),
        Busy::Restoring => tr("work-state-cover-restoring"),
        Busy::Deleting => tr("work-state-cover-deleting"),
        Busy::Moving => tr("work-state-cover-moving"),
        Busy::Continuing => tr("work-state-cover-continuing"),
    }
}

/// A row's, a card's and the open Workspace's line while its worktree is
/// gone.
pub(crate) const MISSING: Msg = msg("work-state-missing");
/// The banner's Restore, in its tooltip.
pub(crate) const RESTORE_TIP: Msg = msg("work-state-restore-tip");
/// The banner's archive icon, in its tooltip.
pub(crate) const ARCHIVE_TIP: Msg = msg("work-state-archive-tip");
