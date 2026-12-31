//! The files a Muse Session moves between Machines with: `session.jsonl` and
//! each subagent's.

use std::io;
use std::path::{Path, PathBuf};

use ensemblr_base::SessionId;

/// The files of session `id` under the data folder `data`, as (path below
/// `sessions/`, path on disk). Finds none until this is built.
///
/// # Errors
///
/// The I/O error of reading the folders, once this is built.
pub fn session_files(data: &Path, id: SessionId) -> io::Result<Vec<(PathBuf, PathBuf)>> {
    let _ = (data, id);
    Ok(Vec::new())
}

/// Where a file of session `id` named by `relative` goes under `data`, or
/// `None` for a name that isn't one. Accepts none until this is built.
#[must_use]
pub fn restored_file(data: &Path, id: SessionId, relative: &Path) -> Option<PathBuf> {
    let _ = (data, id, relative);
    None
}
