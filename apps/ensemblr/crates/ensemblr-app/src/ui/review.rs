//! Builder C: the review views (plan §3.2, §3.3): the right panel and its
//! Agents, All files, Changes and Checks tabs, Go to File (⌘P), the code surface
//! (virtualized rows, highlighting off the UI thread, split, wrap, File
//! mode, gaps, words, inline threads and the composer), the Markdown
//! preview, the merge and discard dialogs, and the conflict view.
//!
//! The Main window shows [`RightPanel`] where phase 7's placeholder tabs
//! were, with the window's `ReviewState` and its activation hook
//! (`Client::app_focused`). Phase 8's tab strip hosts a
//! [`code_surface::CodeSurface`] for each preview tab.

pub(crate) mod agents;
pub(crate) mod changes;
pub(crate) mod checks;
pub(crate) mod code_surface;
pub(crate) mod commands;
pub(crate) mod dialogs;
pub(crate) mod file_search;
pub(crate) mod files;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod fixtures;
mod list_keys;
pub(crate) mod markdown_preview;
pub(crate) mod menus;
pub(crate) mod palette;
pub(crate) mod parts;
pub(crate) mod pr_band;
mod right_panel;
#[cfg(test)]
mod tests;
pub(crate) mod worktree_picker;

pub(crate) use right_panel::RightPanel;
