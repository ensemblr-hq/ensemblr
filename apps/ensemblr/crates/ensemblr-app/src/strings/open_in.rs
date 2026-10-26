//! Open in's words (phase 15, Builder B).

use ensemblr_core::desktop_entry::TargetKind;

/// The split button's label when no target was found.
pub(crate) const OPEN_IN: &str = "Open in";

/// The chevron's accessible name.
pub(crate) const MORE: &str = "Open in another app";

/// Copies the Workspace's folder.
pub(crate) const COPY_PATH: &str = "Copy path";

/// Looks for the apps again.
pub(crate) const REFRESH: &str = "Look for apps again";

/// When no editor, terminal or file manager was found.
pub(crate) const NONE_FOUND: &str = "No editor, terminal or file manager found";

/// The toast after Copy path.
pub(crate) const COPIED: &str = "Copied the workspace's path.";

/// Copy path for a Workspace whose folder the app hasn't heard yet.
pub(crate) const OPEN_FIRST: &str = "Open the workspace once, then copy its path.";

/// The primary's tooltip.
pub(crate) fn open_in(name: &str) -> String {
    format!("Open in {name}")
}

/// A kind of target, for its group's accessible name.
pub(crate) const fn kind(kind: TargetKind) -> &'static str {
    match kind {
        TargetKind::Editor => "Editors",
        TargetKind::Terminal => "Terminals",
        TargetKind::FileManager => "File managers",
    }
}
