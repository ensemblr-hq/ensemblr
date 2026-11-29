//! A paired startup holds both backups until both replacement daemons have
//! listened, or either watchdog closes the shared confirmation window.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use ensemblr_bridge::updates::{UpdatePlan, UpdateReceipt, UpdateReceiptPhase};
use serde::{Deserialize, Serialize};

use crate::App;

/// A locally persisted interlock for a swap that requires a peer's acknowledgment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairGate {
    receipt: PathBuf,
    id: String,
    version: String,
}

impl PairGate {
    /// Binds the agreed plan to the coordinator's receipt path.
    #[must_use]
    pub fn new(receipt: PathBuf, plan: &UpdatePlan) -> Self {
        Self {
            receipt,
            id: plan.id.clone(),
            version: plan.intent.version.clone(),
        }
    }

    /// Reads a pairing interlock from an updater's private staging directory.
    pub(crate) fn load(staging: &Path) -> io::Result<Option<Self>> {
        match fs::read(Self::path(staging)) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(io::Error::other),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Returns the private record path in this installation's staging directory.
    pub(crate) fn path(staging: &Path) -> PathBuf {
        staging.join("paired-update.json")
    }

    /// Whether this interlock applies to the candidate `version`.
    pub(crate) fn applies_to(&self, version: &str) -> bool {
        self.version == version
    }

    /// Whether both swaps were approved and no watchdog has refused confirmation.
    #[must_use]
    pub fn committed(&self) -> bool {
        self.read()
            .is_ok_and(|receipt| receipt.phase == UpdateReceiptPhase::Committed)
    }

    /// Records the coordinator's authorization to relaunch both apps.
    ///
    /// # Errors
    ///
    /// The durable receipt or its lock could not be accessed.
    pub fn commit(&self) -> io::Result<bool> {
        self.change(|receipt| {
            if receipt.phase == UpdateReceiptPhase::Prepared {
                receipt.phase = UpdateReceiptPhase::Committed;
            }
            receipt.phase == UpdateReceiptPhase::Committed
        })
    }

    /// Records that the candidate `app` is listening, returning whether both are listening.
    pub(super) fn started(&self, app: App) -> io::Result<bool> {
        self.change(|receipt| {
            if receipt.phase == UpdateReceiptPhase::Committed {
                match app {
                    App::Ensemblr => receipt.ensemblr_started = true,
                    App::Concierge => receipt.concierge_started = true,
                }
            }
            receipt.started()
        })
    }

    /// Whether both candidate daemons have listened and can keep their new copies.
    pub(super) fn confirmed(&self) -> bool {
        self.read().is_ok_and(|receipt| receipt.started())
    }

    /// Closes the shared confirmation window if both candidates have not answered.
    /// Returns whether the watchdog may confirm the transaction.
    pub(crate) fn close_confirmation(&self) -> io::Result<bool> {
        self.change(|receipt| {
            let confirmed = receipt.started();
            if !confirmed {
                receipt.phase = UpdateReceiptPhase::Failed;
            }
            confirmed
        })
    }

    /// Reads the receipt only if it belongs to this exact operation.
    fn read(&self) -> io::Result<UpdateReceipt> {
        let receipt: UpdateReceipt = serde_json::from_slice(&fs::read(&self.receipt)?)?;
        if receipt.id != self.id {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "paired update receipt id changed",
            ));
        }
        Ok(receipt)
    }

    /// Serializes a read-modify-write of the receipt across both daemons and watchdogs.
    fn change(&self, change: impl FnOnce(&mut UpdateReceipt) -> bool) -> io::Result<bool> {
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.receipt.with_extension("lock"))?;
        lock.lock()?;
        let mut receipt = self.read()?;
        let before = receipt.clone();
        let result = change(&mut receipt);
        if receipt != before {
            crate::marker::write_atomic(&self.receipt, &serde_json::to_vec(&receipt)?)?;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests;
