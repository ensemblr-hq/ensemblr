//! The sleep inhibitor (phase 11, Builder B; Q16): while any Session runs
//! a turn and `app.general.caffeinateWhileRunning` is on, or any AFK
//! Session runs a turn, the daemon holds one logind inhibitor,
//! `org.freedesktop.login1.Manager.Inhibit("sleep:idle", "Ensemblr", "An
//! agent is working", "block")` over the system bus with zbus, keeping its
//! file descriptor until it lets go (Concierge's `automation/power.rs`
//! pattern). A missing bus logs once and degrades; macOS answers
//! unsupported until phase 18. Builder B adds `linux` and `macos`
//! submodules behind one API, and a bus trait the tests fake.

use std::sync::Arc;

use crate::shared::Shared;

/// The inhibitor, held or not.
#[derive(Debug, Default)]
pub(crate) struct Power {}

/// Starts watching what runs.
pub(crate) fn started(shared: &Arc<Shared>) {
    let _ = shared;
}
