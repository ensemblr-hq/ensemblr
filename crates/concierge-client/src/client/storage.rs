//! What Concierge and its Tasks keep on disk, deleted Tasks included, and
//! moving it to the trash, as Settings' Storage section and
//! `concierge storage` do it (ADR 0051).

use std::path::PathBuf;

use concierge_core::TaskId;
use concierge_protocol::{Request, Response, StorageReport, TaskStorage, TrashOutcome};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Everything Concierge keeps on disk, measured now: the totals, every
    /// Task with its files, the orphans and the speech model.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn storage(&self) -> Result<StorageReport, ClientError> {
        match self.request(Request::Storage).await? {
            Response::Storage { report } => Ok(*report),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// `task`'s files on disk, for the confirmation before it is deleted.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or doesn't know
    /// the Task.
    pub async fn task_storage(&self, task: TaskId) -> Result<TaskStorage, ClientError> {
        match self.request(Request::TaskStorage { task }).await? {
            Response::TaskStorage { task } => Ok(*task),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Moves `paths` to the trash. The daemon takes only what its own
    /// report lists as removable and says why it left the rest; the
    /// outcome carries the report measured afterwards.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn trash_files(&self, paths: Vec<PathBuf>) -> Result<TrashOutcome, ClientError> {
        match self.request(Request::TrashFiles { paths }).await? {
            Response::Trashed { outcome } => Ok(*outcome),
            _ => Err(ClientError::Unexpected),
        }
    }
}
