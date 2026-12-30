//! What the Reader says of the files a Task's or a Project's events stored
//! (ADR 0074, 0075, 0098).

use concierge_core::{ProjectId, TaskId};
use concierge_event::{BlobHash, BlobRef, ProjectFile};

use super::Reader;
use crate::error::StoreError;
use crate::files::{self, ProjectFileEntry, ScratchEntry, SessionParts};

impl Reader {
    /// The files of `task`'s Scratch the log has said something about, by
    /// path, removed ones included (ADR 0074).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn scratch_files(&self, task: TaskId) -> Result<Vec<ScratchEntry>, StoreError> {
        files::scratch_files(&self.connection, task)
    }

    /// The parts of `task`'s Claude Code transcript, in order, or `None`
    /// when the log has none (ADR 0074).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn session_parts(&self, task: TaskId) -> Result<Option<SessionParts>, StoreError> {
        files::session_parts(&self.connection, task)
    }

    /// The files of `project`'s Instructions and Memory the log has said
    /// something about, by root and path, removed ones included (ADR 0075).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn project_files(&self, project: ProjectId) -> Result<Vec<ProjectFileEntry>, StoreError> {
        files::project_files(&self.connection, project)
    }

    /// Every version of `file`, one of `project`'s Instructions or Memory,
    /// that the log has, the newest first, removals included: which version
    /// each was made from says where two of them parted (ADR 0320).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn project_file_versions(
        &self,
        project: ProjectId,
        file: &ProjectFile,
    ) -> Result<Vec<ProjectFileEntry>, StoreError> {
        files::project_file_versions(&self.connection, project, file)
    }

    /// The encrypted blob of a version of `project`'s files that held
    /// `hash`, such as the version a merge starts from (ADR 0075, 0098), or
    /// `None` when no event of the Project stored one.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn project_blob(
        &self,
        project: ProjectId,
        hash: &BlobHash,
    ) -> Result<Option<BlobRef>, StoreError> {
        files::project_blob(&self.connection, project, hash)
    }
}
