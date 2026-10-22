//! What the server's CLI does on its host: list and remove Accounts and
//! Machines, and unpublish Published copies with their files. It opens the database
//! directly, so it works whether the server runs or not.

use std::path::Path;

use concierge_core::{EmailAddress, MachineId};

use crate::blobs::BlobFiles;
use crate::store::{AccountSummary, MachineSummary, RemovedAccount, Store, StoreError};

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
    /// run requests and Published copies, or says there is none. A running
    /// server signs its Machines' push sockets out at their next check.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database can't be written or the Account's
    /// blobs can't be removed from disk.
    pub fn remove_account(
        &self,
        email: &EmailAddress,
    ) -> Result<Option<RemovedAccount>, StoreError> {
        let Some(id) = self
            .store
            .accounts()?
            .into_iter()
            .find(|summary| &summary.account.email == email)
            .map(|summary| summary.account.id)
        else {
            return Ok(None);
        };
        // The files go first. An Account whose files are gone and whose
        // rows are still there is harmless, since a blob without its file
        // counts as missing, and removing it again finishes the job; the
        // other way round would strand the directory with nothing naming it.
        self.blobs
            .remove_account(id)
            .map_err(|source| StoreError::Blobs {
                path: self.blobs.root().join(id.to_string()),
                source,
            })?;
        self.store.remove_account(email)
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
    /// for it go. A running server ends its turns at its next
    /// sweep. Says whether it was signed in.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database can't be written.
    pub fn remove_machine(&self, machine: MachineId) -> Result<bool, StoreError> {
        self.store.remove_machine(machine)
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
