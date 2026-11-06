//! Open in's words (phase 15, Builder B).

/// The split button's label when no target was found.
pub(crate) const OPEN_IN: &str = "Open in";

/// The chevron's accessible name.
pub(crate) const MORE: &str = "Open in another app";

/// Copies the Workspace's folder.
pub(crate) const COPY_PATH: &str = "Copy Path";

/// Looks for the apps again.
pub(crate) const REFRESH: &str = "Look for Apps Again";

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
