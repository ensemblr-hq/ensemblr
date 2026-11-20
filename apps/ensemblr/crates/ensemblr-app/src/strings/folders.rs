//! The folder browser's words (phase 19, ADR 0193).

/// The dialog's title: what it asks for.
pub(crate) const fn title(folders: bool, files: bool) -> &'static str {
    match (folders, files) {
        (true, false) => "Choose a folder",
        (false, true) => "Choose a file",
        _ => "Choose a folder or file",
    }
}

/// Closes the dialog and chooses nothing.
pub(crate) const CANCEL: &str = "Cancel";
/// Goes to the folder that holds this one.
pub(crate) const UP: &str = "Up one folder";
/// Lists names that start with a dot.
pub(crate) const SHOW_HIDDEN: &str = "Show hidden files";
/// Stops listing them.
pub(crate) const HIDE_HIDDEN: &str = "Hide hidden files";
/// While the daemon lists a folder.
pub(crate) const LOADING: &str = "Reading the folder…";
/// A folder with nothing to show.
pub(crate) const EMPTY: &str = "Nothing in this folder.";
/// A folder chip clicked for a Workspace on another computer.
pub(crate) const REVEAL_REMOTE: &str =
    "That folder is on another computer, so it can't be shown in this one's file manager.";
/// A folder picked on another computer that dropped out before it was added.
pub(crate) const NOT_CONNECTED: &str =
    "That folder is on another computer that isn't connected now, so it wasn't added.";
/// The label over the choice of Environment in the flows that add a Project.
pub(crate) const ENVIRONMENT: &str = "Environment";
