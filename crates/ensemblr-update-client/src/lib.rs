//! Local daemon subscriptions and coordination of desktop update actions.

mod controls;
mod model;

pub use controls::{RunningWork, UpdateEndpoint, UpdateSubscription, Updates};
pub use model::{Approval, Feedback, Model, NoticeKey};
