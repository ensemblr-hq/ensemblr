//! Why a pass over a Task's or a Project's files failed.

use std::io;
use std::path::Path;

use ensemblr_sync::client::SyncError;
use ensemblr_sync::wire::ErrorKind;

use crate::store::StoreFailure;

/// Why files couldn't be sent to the Sync server or brought down from it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum FilesError {
    /// The Sync server refused, or couldn't be reached.
    #[error(transparent)]
    Server(#[from] SyncError),
    /// The history store couldn't be read or written.
    #[error(transparent)]
    Store(#[from] StoreFailure),
    /// A file or directory on this computer couldn't be used.
    #[error("couldn't {action} {path}: {source}")]
    Disk {
        /// What was being done, as a verb.
        action: &'static str,
        /// The file or directory.
        path: String,
        /// What the system said.
        source: io::Error,
    },
    /// A file the log names can't safely be put on this computer.
    #[error("{0}")]
    Unsafe(String),
    /// A file the log names can't be decrypted: its event carries no key,
    /// or the blob doesn't open to the bytes the event says (ADR 0098).
    #[error("{0}")]
    Unreadable(String),
    /// What a pass remembers couldn't be written down as JSON.
    #[error("couldn't write down what was synced: {0}")]
    Encode(#[from] serde_json::Error),
    /// The daemon is stopping, and the pass with it.
    #[error("the daemon is stopping")]
    Stopped,
}

impl FilesError {
    /// Whether the Sync server can't be used: it can't be reached, or it
    /// refused. That isn't the same as a file on this computer that can't be
    /// used, which [`SyncError::Local`] says.
    pub(super) fn is_server_trouble(&self) -> bool {
        matches!(self, Self::Server(error) if !matches!(error, SyncError::Local { .. }))
    }

    /// Whether the failure is about one file alone, so a pass goes on to the
    /// next one: a path it can't write, a file it can't read or write, a blob
    /// the server doesn't hold. Anything else, such as a server that can't be
    /// reached or a store that can't be read, stops the pass.
    pub(super) fn is_about_one_file(&self) -> bool {
        match self {
            Self::Unsafe(_) | Self::Unreadable(_) | Self::Disk { .. } => true,
            Self::Server(error) => {
                matches!(error, SyncError::Local { .. }) || self.is_missing_blob()
            }
            Self::Store(_) | Self::Encode(_) | Self::Stopped => false,
        }
    }

    /// Whether the server doesn't hold the blob a file's event names, which
    /// it may yet: a move's copy of it to a new Account still on its way.
    pub(super) fn is_missing_blob(&self) -> bool {
        matches!(self, Self::Server(error) if error.kind() == Some(ErrorKind::NotFound))
    }

    /// Whether a file this failed for may land on a later try: this
    /// computer failed, not the file's name or the server's copy of it.
    pub(super) fn is_local(&self) -> bool {
        matches!(
            self,
            Self::Disk { .. } | Self::Server(SyncError::Local { .. })
        )
    }

    /// The error for `action` on the file at `path` failing with `source`.
    pub(super) fn disk(action: &'static str, path: &Path, source: io::Error) -> Self {
        Self::Disk {
            action,
            path: path.display().to_string(),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_failed_on_this_disk_may_land_later_and_an_unsafe_name_never_does() {
        let disk = FilesError::disk("write", Path::new("notes.md"), io::Error::other("full"));

        assert!(disk.is_local());
        assert!(!FilesError::Unsafe("../notes.md".to_owned()).is_local());
    }

    #[test]
    fn a_blob_the_server_doesnt_hold_is_about_one_file_and_may_come_later() {
        let missing = FilesError::Server(SyncError::Refused(ensemblr_sync::wire::ErrorBody {
            kind: ErrorKind::NotFound,
            message: "no such blob".to_owned(),
            retry_after_seconds: None,
        }));

        assert!(missing.is_about_one_file());
        assert!(missing.is_missing_blob());
        assert!(
            !FilesError::disk("write", Path::new("a"), io::Error::other("x")).is_missing_blob()
        );
    }
}
