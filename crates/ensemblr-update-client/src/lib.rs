//! Local daemon subscriptions and coordination of desktop update actions.

mod controls;
mod local;
mod model;

pub use controls::{RequestFailure, RunningWork, UpdateEndpoint, UpdateSubscription, Updates};
pub use model::{Approval, Checked, Feedback, Model, NoticeKey};

/// What [`local_endpoint!`] expands to, so an app needs no name for it.
#[doc(hidden)]
pub mod __private {
    pub use tokio::sync::OnceCell;
}
