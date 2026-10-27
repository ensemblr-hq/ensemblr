//! [`SyncPort`] on the engine: what the lease and the hand-over ask of the
//! Sync server. Leases are the server's turn leases on the Workspace's id.
//! A file goes up as one blob sealed under its own key (ADR 0098), named
//! by the sealed bytes' hash, and comes down through a temporary file
//! beside its place, checked against the hash of what was sealed.

use std::fs;
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use ensemblr_core::{MachineId, WorkspaceId};
use ensemblr_crypto::{BlobKey, blob_key};
use ensemblr_event::{BlobHash, BlobRef, BlobSeal};
use ensemblr_protocol::{Failure, SyncFailure, SyncStatus};
use ensemblr_sync::client::SyncError;
use ensemblr_sync::wire::{App, BlobList, ErrorKind, TurnClaim};

use super::round::problem;
use super::{Engine, Session, this_machine};
use crate::sync::port::{Claim, Holder, SyncPort, SyncProblem};

impl SyncPort for Engine {
    async fn round(&self, within: Duration) -> Result<(), SyncProblem> {
        let shared = self.shared().ok_or(SyncProblem::NotSignedIn)?;
        tokio::time::timeout(within, super::round(&shared))
            .await
            .map_err(|_| SyncProblem::Timeout)?
    }

    async fn claim(&self, workspace: WorkspaceId) -> Result<Claim, SyncProblem> {
        let session = self.session().ok_or(SyncProblem::NotSignedIn)?;
        let claim = session
            .client
            .claim_turn(&session.token, workspace.uuid())
            .await
            .map_err(problem)?;
        Ok(claim_of(&session, claim))
    }

    async fn renew(&self, workspace: WorkspaceId, lease: u64) -> Result<Claim, SyncProblem> {
        let session = self.session().ok_or(SyncProblem::NotSignedIn)?;
        let claim = session
            .client
            .renew_turn(&session.token, workspace.uuid(), lease)
            .await
            .map_err(problem)?;
        Ok(claim_of(&session, claim))
    }

    async fn release(&self, workspace: WorkspaceId, lease: u64) -> Result<(), SyncProblem> {
        let session = self.session().ok_or(SyncProblem::NotSignedIn)?;
        session
            .client
            .release_turn(&session.token, workspace.uuid(), lease)
            .await
            .map_err(problem)
    }

    async fn upload(&self, files: &[&Path]) -> Result<Vec<BlobRef>, SyncProblem> {
        let session = self.session().ok_or(SyncProblem::NotSignedIn)?;
        let limit = self.max_file();
        let mut sealed = Vec::with_capacity(files.len());
        for file in files {
            let (file, key) = (file.to_path_buf(), session.key.clone());
            let staged = tokio::task::spawn_blocking(move || seal_file(&file, &key, limit))
                .await
                .map_err(|error| SyncProblem::Io(error.to_string()))??;
            sealed.push(staged);
        }
        let named = BlobList {
            hashes: sealed
                .iter()
                .map(|staged| staged.blob.seal_name())
                .collect(),
        };
        let missing = session
            .client
            .missing_blobs(&session.token, &named)
            .await
            .map_err(problem)?
            .hashes;
        let mut blobs = Vec::with_capacity(sealed.len());
        for staged in sealed {
            let name = staged.blob.seal_name();
            if missing.contains(&name) {
                let put = session
                    .client
                    .put_blob(&session.token, &name, staged.file.path())
                    .await;
                put.map_err(|error| too_large(error, staged.blob.size, limit))?;
            }
            blobs.push(staged.blob);
        }
        Ok(blobs)
    }

    async fn download(&self, blob: &BlobRef, to: &Path) -> Result<(), SyncProblem> {
        let session = self.session().ok_or(SyncProblem::NotSignedIn)?;
        let seal = blob
            .seal
            .ok_or_else(|| SyncProblem::Refused("the blob was never sealed".to_owned()))?;
        let directory = to
            .parent()
            .ok_or_else(|| SyncProblem::Io(format!("{} has no folder", to.display())))?;
        fs::create_dir_all(directory).map_err(io_problem)?;
        let sealed = tempfile::Builder::new()
            .prefix(".ensemblr-sync.")
            .tempfile_in(directory)
            .map_err(io_problem)?
            .into_temp_path();
        let fetched = session
            .client
            .get_blob(&session.token, &seal.name, &sealed)
            .await;
        if let Err(SyncError::Refused(body)) = &fetched
            && body.kind == ErrorKind::NotFound
            && let Some(subject) = self.blob_subject(&seal.name)
        {
            // Another Account's file, in a Workspace it shares with this one.
            session
                .client
                .get_task_blob(&session.token, &seal.name, subject, &sealed)
                .await
                .map_err(problem)?;
        } else {
            fetched.map_err(problem)?;
        }
        let (blob, to) = (*blob, to.to_path_buf());
        tokio::task::spawn_blocking(move || open_file(&sealed, &blob, &seal, &to))
            .await
            .map_err(|error| SyncProblem::Io(error.to_string()))?
    }

    fn max_file(&self) -> u64 {
        // The server's limit counts the sealed bytes; a file this size
        // still fits once sealed.
        self.session()
            .map_or(super::DEFAULT_MAX_FILE, |session| {
                session.max_file.load(Ordering::Acquire)
            })
            .saturating_sub(BlobKey::OVERHEAD)
    }

    fn status(&self) -> SyncStatus {
        Self::status(self)
    }

    fn this_machine(&self) -> Option<MachineId> {
        this_machine(self)
    }

    fn others(&self) -> bool {
        self.with(|inner| {
            let own = inner.session.as_ref().map(|session| session.file.machine);
            inner.shares
                || inner
                    .machines
                    .iter()
                    .any(|machine| machine.app == App::Ensemblr && Some(machine.id) != own)
        })
    }
}

/// The server's answer as the lease reads it.
fn claim_of(session: &Session, claim: TurnClaim) -> Claim {
    match claim {
        TurnClaim::Granted { lease, cut_off, .. } => Claim::Granted {
            lease,
            cut_off: cut_off.map(|machine| machine.id),
        },
        TurnClaim::Taken { holder } => Claim::Taken {
            holder: Holder {
                machine: holder.machine,
                name: holder.machine_name,
                // A Machine of this Account names no address.
                email: holder.email.filter(|email| *email != session.file.email),
            },
        },
        TurnClaim::Lost => Claim::Lost,
    }
}

/// A file sealed for the server, waiting in a temporary file.
struct Staged {
    blob: BlobRef,
    file: tempfile::NamedTempFile,
}

trait SealName {
    fn seal_name(&self) -> BlobHash;
}

impl SealName for BlobRef {
    fn seal_name(&self) -> BlobHash {
        self.seal.map_or(self.hash, |seal| seal.name)
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "`map_err` hands the error over by value"
)]
fn io_problem(error: io::Error) -> SyncProblem {
    SyncProblem::Io(error.to_string())
}

/// `file` sealed under its own key, in a temporary file: refused when it
/// is over `limit`, the most bytes that fit the server once sealed.
fn seal_file(
    file: &Path,
    key: &ensemblr_crypto::AccountKey,
    limit: u64,
) -> Result<Staged, SyncProblem> {
    let bytes =
        fs::read(file).map_err(|error| SyncProblem::Io(format!("{}: {error}", file.display())))?;
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if size > limit {
        return Err(SyncProblem::TooLarge { size, limit });
    }
    let hash = BlobHash::of(&bytes);
    let blob_key = blob_key(key, hash.as_bytes());
    let sealed = blob_key
        .seal(&bytes)
        .map_err(|error| SyncProblem::Io(error.to_string()))?;
    let mut staged = tempfile::Builder::new()
        .prefix(".ensemblr-sync.")
        .tempfile()
        .map_err(io_problem)?;
    staged.write_all(&sealed).map_err(io_problem)?;
    staged.flush().map_err(io_problem)?;
    Ok(Staged {
        blob: BlobRef {
            hash,
            size,
            seal: Some(BlobSeal {
                name: BlobHash::of(&sealed),
                key: blob_key.to_bytes(),
            }),
        },
        file: staged,
    })
}

/// Opens the sealed bytes at `sealed`, checks them against `blob` and
/// writes them to `to` through a temporary file beside it.
fn open_file(sealed: &Path, blob: &BlobRef, seal: &BlobSeal, to: &Path) -> Result<(), SyncProblem> {
    let bytes = fs::read(sealed).map_err(io_problem)?;
    let plain = BlobKey::from_bytes(seal.key)
        .open(&bytes)
        .map_err(|_| SyncProblem::Refused("a blob didn't open with its key".to_owned()))?;
    if BlobHash::of(&plain) != blob.hash {
        return Err(SyncProblem::Refused(
            "a blob isn't the file its event names".to_owned(),
        ));
    }
    let directory = to.parent().unwrap_or_else(|| Path::new("."));
    let mut staged = tempfile::Builder::new()
        .prefix(".ensemblr-sync.")
        .tempfile_in(directory)
        .map_err(io_problem)?;
    staged.write_all(&plain).map_err(io_problem)?;
    staged.as_file().sync_all().map_err(io_problem)?;
    staged
        .persist(to)
        .map_err(|error| io_problem(error.error))?;
    Ok(())
}

/// What a refused upload is: over the server's limit on a file, the
/// Account full, or what the server said.
fn too_large(error: SyncError, size: u64, limit: u64) -> SyncProblem {
    match error.kind() {
        Some(ErrorKind::TooLarge) => SyncProblem::TooLarge { size, limit },
        _ => problem(error),
    }
}

/// What a request that a [`SyncProblem`] stopped answers.
impl From<SyncProblem> for Failure {
    fn from(problem: SyncProblem) -> Self {
        let sync = match problem {
            SyncProblem::NotSignedIn => SyncFailure::NotSignedIn,
            SyncProblem::Offline | SyncProblem::Timeout => SyncFailure::ServerUnreachable,
            SyncProblem::ServerTooOld => SyncFailure::ServerTooOld,
            SyncProblem::TooLarge { size, limit } => SyncFailure::BundleTooLarge { size, limit },
            SyncProblem::AccountFull => SyncFailure::AccountFull,
            SyncProblem::Refused(reason) | SyncProblem::Io(reason) => {
                tracing::warn!(%reason, "a sync request failed");
                return Self::Internal;
            }
        };
        Self::Sync(sync)
    }
}

#[cfg(test)]
mod tests;
