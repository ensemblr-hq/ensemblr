//! Local daemon subscriptions and coordination of desktop update actions.

mod controls;
mod model;

pub use controls::{RequestFailure, RunningWork, UpdateEndpoint, UpdateSubscription, Updates};
pub use model::{Approval, Checked, Feedback, Model, NoticeKey};
