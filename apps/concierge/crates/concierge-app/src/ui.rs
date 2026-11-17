//! The views. They render the view models in `state` and send the user's
//! clicks back to them.

mod access;
mod attachments;
pub(crate) mod automation_view;
mod collaborators;
mod composer;
pub(crate) mod computer_use;
pub(crate) mod conflicts;
pub(crate) mod connectors;
mod file_menu;
pub(crate) mod fix;
mod folder_mode;
mod folders;
mod harness_mark;
pub(crate) mod keyboard;
pub(crate) mod main_window;
mod never_ask;
mod outputs;
pub(crate) mod overlay;
mod parts;
mod paste;
mod placement;
pub(crate) mod project_view;
mod publishing;
mod question;
pub(crate) mod quick_panel;
pub(crate) mod settings;
pub(crate) mod share_picker;
#[cfg(any(test, feature = "ui-snapshots"))]
#[expect(
    clippy::unwrap_used,
    reason = "fixture scenes: a scene that can't be built should stop the run"
)]
pub(crate) mod snapshots;
#[cfg(test)]
mod source_scan;
pub(crate) mod task_view;

#[cfg(target_os = "macos")]
use ensemblr_ui::appkit;
pub(crate) use ensemblr_ui::{assets, theme};
use ensemblr_ui::{markdown, window_frame};
