//! The seam between the sync engine and the parts that move Workspaces
//! (frozen in step 0): what the lease (C) and the hand-over (B) ask of the
//! Sync server, through the engine (A), which implements [`SyncPort`] on
//! [`super::engine::Engine`]. Their tests use a fake.
//!
//! The Workspace lease is the server's turn lease on the Workspace's id
//! (`/v1/turns/{id}`, Concierge ADR 0077): 90 s, renewed every 30 s.

use std::future::Future;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::{EmailAddress, MachineId, WorkspaceId};
use ensemblr_event::BlobRef;
use ensemblr_protocol::SyncStatus;

/// How long the server keeps a lease nobody renews.
#[expect(dead_code, reason = "C's lease reads it")]
pub(crate) const LEASE: Duration = Duration::from_secs(90);

/// How often the holder renews.
#[expect(dead_code, reason = "C's lease reads it")]
pub(crate) const RENEW_EVERY: Duration = Duration::from_secs(30);

/// The Machine that holds a lease, as the server names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Holder {
    /// The Machine.
    pub(crate) machine: MachineId,
    /// Its name.
    pub(crate) name: String,
    /// Its Account's address, when it is a Collaborator's.
    pub(crate) email: Option<EmailAddress>,
}

/// What the server answered a claim or a renewal.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "A's engine answers it, C's lease reads it")
)]
pub(crate) enum Claim {
    /// This Machine holds it, under lease number `lease`.
    Granted {
        /// The lease's number, which renewals and the release name.
        lease: u64,
        /// The Machine whose lease timed out first, if one did.
        cut_off: Option<MachineId>,
    },
    /// Another Machine holds it.
    Taken {
        /// It.
        holder: Holder,
    },
    /// This Machine's lease ended: it timed out, or another Machine took
    /// the Workspace.
    Lost,
}

/// Why the server couldn't do what was asked. Each maps to a
/// `SyncFailure` where a request answers it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "A's engine answers it, B's and C's read it")
)]
pub(crate) enum SyncProblem {
    /// This Machine isn't signed in.
    #[error("not signed in")]
    NotSignedIn,
    /// The server doesn't answer.
    #[error("the server doesn't answer")]
    Offline,
    /// The server doesn't keep the apps apart.
    #[error("the server is too old")]
    ServerTooOld,
    /// A file is over what the server takes, or the Account is full.
    #[error("{size} bytes don't fit; {limit} do")]
    TooLarge {
        /// What was asked.
        size: u64,
        /// What fits.
        limit: u64,
    },
    /// The Account has no room.
    #[error("the Account is full")]
    AccountFull,
    /// It didn't finish in time.
    #[error("it took too long")]
    Timeout,
    /// The server refused; the log says why.
    #[error("the server refused: {0}")]
    Refused(String),
    /// A file couldn't be read or written here.
    #[error("{0}")]
    Io(String),
}

/// What the lease and the hand-over ask of the Sync server. Implemented by
/// [`super::engine::Engine`]; each method answers without holding a lock.
#[expect(dead_code, reason = "A implements it, B and C call it")]
pub(crate) trait SyncPort: Send + Sync {
    /// Runs a round: pushes what this Machine wrote, pulls what others did,
    /// within `within`.
    fn round(&self, within: Duration) -> impl Future<Output = Result<(), SyncProblem>> + Send;

    /// Claims `workspace`'s lease.
    fn claim(
        &self,
        workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send;

    /// Renews the lease `lease` on `workspace`.
    fn renew(
        &self,
        workspace: WorkspaceId,
        lease: u64,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send;

    /// Gives the lease `lease` on `workspace` up. The caller pushed its
    /// last events first (Concierge ADR 0077).
    fn release(
        &self,
        workspace: WorkspaceId,
        lease: u64,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send;

    /// Encrypts each file and uploads it as one blob, skipping what the
    /// server has: their refs, in order. A file over [`Self::max_file`] is
    /// refused.
    fn upload(
        &self,
        files: &[&Path],
    ) -> impl Future<Output = Result<Vec<BlobRef>, SyncProblem>> + Send;

    /// Downloads `blob`, decrypts and checks it, and writes it to `to`
    /// through a temporary file beside it.
    fn download(
        &self,
        blob: &BlobRef,
        to: &Path,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send;

    /// The largest file the server takes, which a bundle's chunks fit.
    fn max_file(&self) -> u64;

    /// Where sync stands.
    fn status(&self) -> SyncStatus;

    /// This Machine's id on the server, once signed in.
    fn this_machine(&self) -> Option<MachineId>;

    /// Whether another Ensemblr Machine of the Account, or a Collaborator,
    /// could take a Workspace: idle parts are written only then.
    fn others(&self) -> bool;
}
