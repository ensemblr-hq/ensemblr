//! The views. They render the view models in `state` and send the user's
//! clicks back to them.

mod access;
pub(crate) mod assets;
mod attachments;
pub(crate) mod automation_view;
mod background_blur;
mod composer;
pub(crate) mod computer_use;
mod folders;
pub(crate) mod main_window;
mod outputs;
pub(crate) mod overlay;
mod parts;
mod paste;
mod previews;
mod question;
pub(crate) mod quick_panel;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the Settings screen mounts the Hotkeys pane")
)]
pub(crate) mod settings;
pub(crate) mod share_picker;
#[cfg(test)]
mod snapshots;
pub(crate) mod task_view;
pub(crate) mod theme;
mod window_frame;
