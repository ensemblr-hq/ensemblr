//! The right click menu of a file in the timeline: a tool line's and an
//! opened picture's.

use ensemblr_lang::Msg;

use crate::strings::msg;

/// A file's right click menu: Open in Tab.
pub(crate) const OPEN_IN_TAB: Msg = msg("chat-timeline-open-in-tab");
/// A tool line's menu: the file's change in a tab.
pub(crate) const OPEN_DIFF_IN_TAB: Msg = msg("chat-timeline-open-diff-in-tab");
/// An opened picture's menu: the system's viewer.
pub(crate) const OPEN_IN_IMAGE_VIEWER: Msg = msg("chat-timeline-open-in-image-viewer");
/// A file menu's row that shows the file in the file manager.
pub(crate) const SHOW_IN_FOLDER: Msg = msg("chat-timeline-show-in-folder");
