//! The views. They render the view models in `state` and send the user's
//! clicks back to them.

pub(crate) mod main_window;
mod parts;
#[cfg(test)]
mod snapshots;
pub(crate) mod task_view;
