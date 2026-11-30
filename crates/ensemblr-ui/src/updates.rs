//! Shared update controls for desktop clients.

mod copy;
#[cfg(feature = "test-support")]
pub mod fixtures;
mod view;

pub use copy::{
    busy_label, edit_paused_label, reopen_label, restart_label, send_paused_label,
    unavailable_label,
};
pub use ensemblr_update_client::{
    RequestFailure, RunningWork, UpdateEndpoint, UpdateSubscription, Updates,
};
pub use view::{confirm, notice, notice_with, settings, settings_with};

#[cfg(test)]
mod tests;
