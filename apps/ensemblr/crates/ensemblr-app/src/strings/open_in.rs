//! Open in's words (phase 15, Builder B), from the catalogue's `open_in.ftl`.

use ensemblr_lang::Msg;

use crate::strings::{msg, tr_with};

/// The split button's label when no target was found.
pub(crate) const OPEN_IN: Msg = msg("open-in-open-in");

/// The chevron's accessible name.
pub(crate) const MORE: Msg = msg("open-in-more");

/// Copies the Workspace's folder.
pub(crate) const COPY_PATH: Msg = msg("open-in-copy-path");

/// Looks for the apps again.
pub(crate) const REFRESH: Msg = msg("open-in-refresh");

/// When no editor, terminal or file manager was found.
pub(crate) const NONE_FOUND: Msg = msg("open-in-none-found");
/// When the Workspace is on a computer the app has no SSH details for.
pub(crate) const NO_SSH: Msg = msg("open-in-no-ssh");
/// When no editor here can open the Workspace over SSH.
pub(crate) const NO_REMOTE_EDITOR: Msg = msg("open-in-no-remote-editor");

/// The toast after Copy path.
pub(crate) const COPIED: Msg = msg("open-in-copied");

/// Copy path for a Workspace whose folder the app hasn't heard yet.
pub(crate) const OPEN_FIRST: Msg = msg("open-in-open-first");

/// The primary's tooltip.
pub(crate) fn open_in(name: &str) -> String {
    tr_with("open-in-open-in-target", &[("name", name.into())])
}
