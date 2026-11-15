//! [`Client`]'s look at an Environment's disk and log (ADR 0193): the folder
//! browser's listing, and the daemon's log tail.

use std::path::PathBuf;

use ensemblr_protocol::{FolderListing, Request, Response};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// The contents of `path` on the Environment's disk, or of the home
    /// folder of the user its daemon runs as when it is `None`; files too
    /// when `files`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses:
    /// `folder` with `not_found`, `not_a_folder` or `denied`.
    pub async fn list_folder(
        &self,
        path: Option<PathBuf>,
        files: bool,
    ) -> Result<FolderListing, ClientError> {
        match self.request(Request::ListFolder { path, files }).await? {
            Response::Folder(listing) => Ok(listing),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The last `lines` lines of the daemon's log, redacted, at most 200,
    /// and whether they came from the system's journal rather than its log
    /// file.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn log_tail(&self, lines: u16) -> Result<(Vec<String>, bool), ClientError> {
        match self.request(Request::LogTail { lines }).await? {
            Response::LogTail { lines, journal } => Ok((lines, journal)),
            _ => Err(ClientError::Unexpected),
        }
    }
}
