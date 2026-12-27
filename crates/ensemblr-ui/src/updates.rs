//! Shared update controls for desktop clients.

mod copy;
#[cfg(feature = "test-support")]
pub mod fixtures;
mod view;

pub use copy::{
    CHECK_COMMAND, busy_label, check_label, check_off_label, check_unavailable_label,
    edit_paused_label, reopen_label, restart_label, send_paused_label, unavailable_label,
};
pub use ensemblr_update_client::{
    RequestFailure, RunningWork, UpdateEndpoint, UpdateSubscription, Updates, local_endpoint,
};
pub use view::{confirm, reopen_toast, settings, settings_with, toast};

#[cfg(test)]
mod tests;
