//! The folder browser's words (phase 19, ADR 0193), from the catalogue's
//! `folders.ftl`.

use ensemblr_lang::Msg;

use crate::strings::{msg, tr};

/// The dialog's title: what it asks for.
pub(crate) fn title(folders: bool, files: bool) -> &'static str {
    match (folders, files) {
        (true, false) => tr("folders-title-folder"),
        (false, true) => tr("folders-title-file"),
        _ => tr("folders-title-either"),
    }
}

/// Closes the dialog and chooses nothing.
pub(crate) const CANCEL: Msg = msg("folders-cancel");
/// Goes to the folder that holds this one.
pub(crate) const UP: Msg = msg("folders-up");
/// Lists names that start with a dot.
pub(crate) const SHOW_HIDDEN: Msg = msg("folders-show-hidden");
/// Stops listing them.
pub(crate) const HIDE_HIDDEN: Msg = msg("folders-hide-hidden");
/// While the daemon lists a folder.
pub(crate) const LOADING: Msg = msg("folders-loading");
/// A folder with nothing to show.
pub(crate) const EMPTY: Msg = msg("folders-empty");
/// A folder chip clicked for a Workspace on another computer.
pub(crate) const REVEAL_REMOTE: Msg = msg("folders-reveal-remote");
/// A folder picked on another computer that dropped out before it was added.
pub(crate) const NOT_CONNECTED: Msg = msg("folders-not-connected");
/// The label over the choice of Environment in the flows that add a Project.
pub(crate) const ENVIRONMENT: Msg = msg("folders-environment");
