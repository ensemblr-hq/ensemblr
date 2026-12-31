//! Starting a `muse serve` process that is safe to use.

use std::ffi::OsString;

use ensemblr_harness::{HarnessProcess, Lines, SpawnSettings, StartError};
use serde_json::Value;
use tokio::process::ChildStdout;
use tokio::sync::mpsc;

use super::{MuseBackend, MuseSession, not_built};
use crate::gate::Gate;

/// What a process is started for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A session: new, resumed or forked, with both hooks.
    Session,
    /// Only to read what a session would offer.
    Options,
}

/// A process that has said `initialize` and declared the wire hook.
#[derive(Debug)]
pub(crate) struct Launched {
    /// The process.
    pub(crate) process: HarnessProcess,
    /// Lines to its stdin.
    pub(crate) stdin: mpsc::WeakUnboundedSender<String>,
    /// Its stdout.
    pub(crate) stdout: Lines<ChildStdout>,
    /// Its hooks.
    pub(crate) gate: Gate,
    /// The next unused request id.
    pub(crate) next_id: u64,
    /// Messages read while waiting for the handshake's answers, in order.
    pub(crate) unread: Vec<Value>,
    /// The user's own `XDG_DATA_HOME`, or `None` when it was unset, for the
    /// prefix that gives it back to the agent's commands.
    pub(crate) user_data_home: Option<OsString>,
}

/// Starts `muse serve` for `backend` as `settings` say, for `mode`.
///
/// # Errors
///
/// [`StartError::Handshake`] until this is built.
pub(crate) async fn spawn(
    backend: &MuseBackend,
    settings: &SpawnSettings,
    mode: Mode,
) -> Result<Launched, StartError> {
    let _ = (backend, settings, mode);
    Err(not_built())
}

/// Checks that `session`'s process lists our hook and no repository hook left
/// on, after the session is started.
///
/// # Errors
///
/// [`StartError::Handshake`] until this is built, so no unchecked session
/// runs.
pub(crate) async fn check_hooks(session: &mut MuseSession) -> Result<(), StartError> {
    let _ = session;
    Err(not_built())
}
