//! What the server's CLI does on its host: list and remove Accounts and
//! Machines, and list and unpublish Published copies with their files. It opens the database
//! directly, so it works whether the server runs or not.

use std::path::Path;

use concierge_core::{EmailAddress, MachineId};

use crate::blobs::BlobFiles;
use crate::clock::{Clock as _, SystemClock};
use crate::store::{
    AccountSummary, CopySummary, MachineSummary, RemovedAccount, SignedOut, Store, StoreError,
};

/// A Machine the CLI signed out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedOutMachine {
    /// The address of the Account that was deleted because this was its last
    /// Machine, if it was.
    pub deleted_account: Option<EmailAddress>,
}

/// The database, opened for the CLI, and the blobs beside it.
#[derive(Debug)]
pub struct Admin {
    store: Store,
    blobs: BlobFiles,
}

impl Admin {
    /// Opens the database a server made at `path`. It makes nothing and
    /// migrates nothing; only `serve` does.
    ///
    /// # Errors
    ///
    /// [`StoreError::Missing`] when there is no file at `path`, and
    /// [`StoreError`] when it can't be opened or holds a schema version
    /// other than the one this build writes.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Store::open_existing(path).map(|store| Self {
            store,
            blobs: BlobFiles::beside(path),
        })
    }

    /// Every Account, in the order of their addresses.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database can't be read.
    pub fn accounts(&self) -> Result<Vec<AccountSummary>, StoreError> {
        self.store.accounts()
    }

    /// Removes the Account at `email` with its Machines, events, blobs, turns,
    /// run requests and Published copies, or says there is none. The Tasks it
    /// started that other Accounts share are removed for them too, at their
    /// next pull. A running server signs its Machines' push sockets out at
    /// their next check.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database can't be written, or the Account's
    /// blobs can't be removed from disk after its rows went.
    pub fn remove_account(
        &self,
        email: &EmailAddress,
    ) -> Result<Option<RemovedAccount>, StoreError> {
        let Some(deleted) = self.store.remove_account(email, SystemClock.now())? else {
            return Ok(None);
        };
        self.store.remove_deleted_files(&self.blobs, &deleted)?;
        Ok(Some(deleted.removed))
    }

    /// Every signed-in Machine, or those of the Account at `email`.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database can't be read.
    pub fn machines(
        &self,
        email: Option<&EmailAddress>,
    ) -> Result<Vec<MachineSummary>, StoreError> {
        self.store.machines(email)
    }

    /// Signs `machine` out. Its events stay, and the run requests waiting
    /// for it go. A running server ends its turns at its next sweep. When it
    /// was the last Machine of its Account, the Account is deleted with
    /// everything it started, as [`Admin::remove_account`] does. `None` says it
    /// wasn't signed in.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database can't be written, or a deleted
    /// Account's blobs can't be removed from disk.
    pub fn remove_machine(
        &self,
        machine: MachineId,
    ) -> Result<Option<SignedOutMachine>, StoreError> {
        match self.store.remove_machine(machine, SystemClock.now())? {
            SignedOut::NotSignedIn => Ok(None),
            SignedOut::Machine => Ok(Some(SignedOutMachine {
                deleted_account: None,
            })),
            SignedOut::LastMachine(deleted) => {
                self.store.remove_deleted_files(&self.blobs, &deleted)?;
                Ok(Some(SignedOutMachine {
                    deleted_account: Some(deleted.email),
                }))
            }
        }
    }

    /// Every Published copy, newest first: its id, its Account and when it
    /// was published. Its title is encrypted, so the server can't say it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database can't be read.
    pub fn copies(&self) -> Result<Vec<CopySummary>, StoreError> {
        self.store.all_copies()
    }

    /// Removes the Published copy `id`, and the files of the blobs nothing
    /// else names. Says whether there was one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database can't be written. A file that
    /// can't be removed is logged, not an error.
    pub fn unpublish(&self, id: &str) -> Result<bool, StoreError> {
        let Some(freed) = self.store.unpublish(None, id)? else {
            return Ok(false);
        };
        self.store.remove_freed_files(&self.blobs, &freed);
        Ok(true)
    }
}
