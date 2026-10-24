//! The diagnostics bundle and compacting the store (phase 15 §1.11, §2.4,
//! Builder B). The bundle is built here in each code's English fallback
//! (ADR 0115): the app's facts, the daemon's, the places with home as `~`,
//! the config's state with which keys are set and from where, never their
//! values, the setup checks with their trimmed output, the Harnesses,
//! counts by state with no names, the watcher, and the last 200 lines of
//! `daemon.log`. Then it is redacted (phase 14's secrets, live control
//! tokens, `$HOME`, the user's name, account ids), saved under
//! `<data>/diagnostics/`, and returned.

use std::sync::Arc;

use ensemblr_protocol::settings::AppFacts;
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// Builds, redacts and saves the bundle → `Bundle`.
///
/// # Errors
///
/// `write_failed`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder B reads the log and writes the bundle"
)]
pub(crate) async fn bundle(shared: &Arc<Shared>, app: AppFacts) -> Result<Response, Failure> {
    let _ = (shared, app);
    Err(Failure::Unsupported)
}

/// Reclaims the store's free pages under its write lock, through
/// `ensemblr-log`'s `compact` → `Compacted`.
///
/// # Errors
///
/// `internal` when the store refuses.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder B compacts off the runtime's workers"
)]
pub(crate) async fn compact(shared: &Arc<Shared>) -> Result<Response, Failure> {
    let _ = shared;
    Err(Failure::Unsupported)
}
