//! The view models: GPUI entities that hold the `model` types, keep them
//! current from the daemon and run the user's requests through
//! `concierge-client`. They decide nothing the daemon should (ADR 0002).
//!
//! `fake_daemon` (tests only) stands in for the daemon where a test needs to
//! see what the UI asks of it.

use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) mod account;
pub(crate) mod app;
pub(crate) mod automation;
pub(crate) mod composer;
pub(crate) mod computer_use;
pub(crate) mod connectors;
pub(crate) mod defaults;
pub(crate) mod diagnostics;
pub(crate) mod dictation;
pub(crate) mod ensemblr_links;
#[cfg(test)]
pub(crate) mod fake_daemon;
pub(crate) mod folder_chooser;
pub(crate) mod loading;
pub(crate) mod media;
pub(crate) mod motion;
pub(crate) mod network;
pub(crate) mod open_at_login;
pub(crate) mod pictures;
pub(crate) mod placement;
pub(crate) mod presence;
pub(crate) mod previews;
pub(crate) mod project;
pub(crate) mod quick;
pub(crate) mod share;
pub(crate) mod shortcuts;
pub(crate) mod skills;
pub(crate) mod storage;
pub(crate) mod task;
pub(crate) mod transcript;
pub(crate) mod value;

/// The time now, in milliseconds since the Unix epoch, as the daemon counts
/// it.
pub(crate) fn now_ms() -> u64 {
    #[cfg(any(test, feature = "ui-snapshots"))]
    if FROZEN.load(std::sync::atomic::Ordering::Relaxed) {
        return ensemblr_ui::snapshots::FROZEN_AT;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Whether [`now_ms`] answers the snapshots' frozen instant.
#[cfg(any(test, feature = "ui-snapshots"))]
static FROZEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Stops [`now_ms`] at `ensemblr_ui::snapshots::FROZEN_AT` for the rest of
/// the process, so two renders of a scene read the same times.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn freeze_now() {
    FROZEN.store(true, std::sync::atomic::Ordering::Relaxed);
}
