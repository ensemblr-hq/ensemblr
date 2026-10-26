//! The Account file, `account.json` in the data directory (ADR 0070,
//! 0106): what signing in gave this Machine and what it needs to sign back
//! in as the daemon starts. Never in the store, which other Machines'
//! events reach; readable by the user alone, and replaced whole.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use ensemblr_core::{AccountId, EmailAddress, MachineId};
use serde::{Deserialize, Serialize};

/// What the file keeps.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AccountFile {
    /// The server's address, in its normal form.
    pub(crate) server: String,
    /// The Account's address.
    pub(crate) email: EmailAddress,
    /// The Account.
    pub(crate) account: AccountId,
    /// This Machine, which is the log's: its stream's id on the server.
    pub(crate) machine: MachineId,
    /// What every request sends.
    pub(crate) token: String,
    /// The Account key, in standard base64 (ADR 0098).
    pub(crate) key: String,
}

/// Keeps the token and the key out of logs.
impl std::fmt::Debug for AccountFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountFile")
            .field("server", &self.server)
            .field("email", &self.email)
            .field("account", &self.account)
            .field("machine", &self.machine)
            .finish_non_exhaustive()
    }
}

impl AccountFile {
    /// The file at `path`, or `None` when there is none: this Machine
    /// isn't signed in.
    pub(crate) fn read(path: &Path) -> io::Result<Option<Self>> {
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Writes the file at `path`, readable by the user alone, through a
    /// temporary file beside it, so a crash leaves the old one or the new.
    pub(crate) fn write(&self, path: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("json.tmp");
        let _ = fs::remove_file(&temporary);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    }
}
