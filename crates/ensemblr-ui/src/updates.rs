//! Shared update controls for desktop clients.

mod controls;
mod copy;
#[cfg(feature = "test-support")]
pub mod fixtures;
mod model;
mod view;

pub use controls::{RunningWork, UpdateEndpoint, UpdateSubscription, Updates};
pub use copy::{restart_label, unavailable_label};
pub use view::{notice, settings};

#[cfg(test)]
mod tests;
