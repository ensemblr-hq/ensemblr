//! The view models: GPUI entities that hold the `model` types, keep them
//! current from the daemon and run the user's requests through
//! `concierge-client`. They decide nothing the daemon should (ADR 0002).
//!
//! `fake_daemon` (tests only) stands in for the daemon where a test needs to
//! see what the UI asks of it.

pub(crate) mod app;
pub(crate) mod automation;
pub(crate) mod composer;
pub(crate) mod computer_use;
pub(crate) mod defaults;
pub(crate) mod diagnostics;
pub(crate) mod dictation;
#[cfg(test)]
pub(crate) mod fake_daemon;
pub(crate) mod folder_chooser;
pub(crate) mod loading;
pub(crate) mod motion;
pub(crate) mod network;
pub(crate) mod previews;
pub(crate) mod quick;
pub(crate) mod share;
pub(crate) mod shortcuts;
pub(crate) mod storage;
pub(crate) mod task;
pub(crate) mod transcript;
