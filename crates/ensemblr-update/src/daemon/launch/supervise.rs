//! The watchdog's relaunch worker: starts the candidate once the old daemon
//! releases its socket, starts it again while it keeps losing the instance
//! lock, and restores the old daemon on rollback.

use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};

use crate::Outcome;

use super::Relaunch;
use super::holder::POLL;
use super::host::Host;
use super::start::Started;

/// Ticks between two checks that the candidate still runs: one second.
const CHECK_TICKS: u32 = 10;

/// Starts of the candidate before the worker leaves it to the watchdog's
/// deadline.
const MAX_STARTS: u32 = 10;

/// Consecutive empty checks that show a service-managed candidate is gone.
const MANAGED_GONE_CHECKS: u32 = 2;

/// What the worker knows between two ticks.
pub(super) struct Supervisor<'a> {
    relaunch: &'a Relaunch,
    host: &'a dyn Host,
    request: &'a Path,
    started: Option<Started>,
    claim: Option<File>,
    starts: u32,
    since_check: u32,
    gone_checks: u32,
}

impl<'a> Supervisor<'a> {
    /// A worker that waits for the old daemon's `request` file.
    pub(super) fn new(relaunch: &'a Relaunch, host: &'a dyn Host, request: &'a Path) -> Self {
        Self {
            relaunch,
            host,
            request,
            started: None,
            claim: None,
            starts: 0,
            since_check: 0,
            gone_checks: 0,
        }
    }

    /// One poll: starts the candidate when the old daemon asks, and after
    /// that starts it again when it is gone, up to [`MAX_STARTS`] times.
    pub(super) fn tick(&mut self) {
        if self.claim.is_none() {
            match claim_request(self.request) {
                Ok(claim) => self.claim = Some(claim),
                Err(error) if error.kind() == io::ErrorKind::NotFound => return,
                Err(error) => {
                    tracing::warn!(%error, "couldn't claim the relaunch request");
                    return;
                }
            }
            self.start();
            return;
        }
        if self.starts >= MAX_STARTS {
            return;
        }
        self.since_check += 1;
        if self.since_check < CHECK_TICKS {
            return;
        }
        self.since_check = 0;
        if self.candidate_gone() {
            self.start();
        }
    }

    /// Starts the candidate and remembers how, so it can be stopped.
    fn start(&mut self) {
        self.starts += 1;
        self.since_check = 0;
        self.gone_checks = 0;
        if self.relaunch.service.is_some()
            && let Err(error) = self.acknowledge()
        {
            tracing::warn!(%error, "couldn't take ownership of the managed restart");
            return;
        }
        self.started = match self.relaunch.start(self.host, true, self.starts) {
            Ok(started) => {
                if self.relaunch.service.is_none()
                    && let Err(error) = self.acknowledge()
                {
                    tracing::warn!(%error, "couldn't acknowledge the daemon launch");
                }
                Some(started)
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't start the replacement daemon; awaiting rollback");
                None
            }
        };
    }

    /// Acknowledges ownership on the inode the old daemon still holds.
    fn acknowledge(&self) -> io::Result<()> {
        self.claim
            .as_ref()
            .map_or(Ok(()), |claim| claim.write_all_at(b"1", 0))
    }

    /// Whether the last start no longer runs. A failed start counts as gone.
    fn candidate_gone(&mut self) -> bool {
        let socket = self.relaunch.socket.as_deref();
        let Some(started) = &mut self.started else {
            return true;
        };
        let managed = matches!(started, Started::Managed(_));
        let gone = started.gone(self.host, socket);
        self.gone_checks = if gone { self.gone_checks + 1 } else { 0 };
        self.gone_checks >= if managed { MANAGED_GONE_CHECKS } else { 1 }
    }

    /// Ends the worker with the transaction's outcome: a rollback stops the
    /// candidate and brings the old daemon back.
    ///
    /// # Errors
    ///
    /// The old daemon could not be restored.
    pub(super) fn settle(self, outcome: Option<Outcome>) -> io::Result<()> {
        if !matches!(outcome, Some(Outcome::RolledBack { .. })) {
            return Ok(());
        }
        self.relaunch.restore(self.host, self.started)
    }
}

/// Claims the request by unlinking it while holding its inode locked. The caller
/// retains a descriptor for the launch acknowledgment and can detect a dead owner.
///
/// # Errors
///
/// The caller withdrew the request, or the file could not be opened or locked.
fn claim_request(request: &Path) -> io::Result<File> {
    let file = File::options().write(true).open(request)?;
    file.try_lock().map_err(io::Error::from)?;
    std::fs::remove_file(request)?;
    Ok(file)
}

/// Runs the worker until the watchdog settles the transaction.
///
/// # Errors
///
/// The old daemon could not be restored after a rollback.
pub(super) fn run(
    relaunch: &Relaunch,
    host: &dyn Host,
    request: &Path,
    settled: &Receiver<Option<Outcome>>,
) -> io::Result<()> {
    let mut worker = Supervisor::new(relaunch, host, request);
    let outcome = loop {
        match settled.recv_timeout(POLL) {
            Ok(outcome) => break outcome,
            Err(RecvTimeoutError::Disconnected) => break None,
            Err(RecvTimeoutError::Timeout) => worker.tick(),
        }
    };
    worker.settle(outcome)
}
