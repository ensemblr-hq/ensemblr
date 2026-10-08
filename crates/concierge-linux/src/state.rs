//! The view models: GPUI entities that hold the `model` types, keep them
//! current from the daemon and run the user's requests through
//! `concierge-client`. They decide nothing the daemon should (ADR 0002).

pub(crate) mod app;
pub(crate) mod automation;
pub(crate) mod folder_chooser;
pub(crate) mod quick;
pub(crate) mod task;
