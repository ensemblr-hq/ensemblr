//! Waiting for a deadline that may not be set, as a `select!` arm does.

use std::future::pending;

use tokio::time::{Instant, sleep_until};

/// Resolves at `deadline`, and never without one. Cancel safe.
pub async fn wait_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => sleep_until(deadline).await,
        None => pending().await,
    }
}
