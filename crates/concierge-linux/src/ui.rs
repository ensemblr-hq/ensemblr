//! The views. They render the view models in `state` and send the user's
//! clicks back to them.

pub(crate) mod automation_view;
mod folders;
pub(crate) mod main_window;
mod outputs;
pub(crate) mod overlay;
mod parts;
pub(crate) mod quick_panel;
#[cfg(test)]
mod snapshots;
pub(crate) mod task_view;
