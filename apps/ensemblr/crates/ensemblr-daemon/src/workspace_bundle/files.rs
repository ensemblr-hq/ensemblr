//! The one file helper only a bundle uses. The private files and folders a
//! bundle makes are `ensemblr-host`'s.
//!
//! The directories a bundle works in are often ones an agent can write in,
//! so a file it makes is new, under a name with random digits, and readable
//! by the user alone.

use std::path::{Path, PathBuf};

/// A name in `directory` for a file that is written whole and then renamed
/// into place, starting with `prefix`. Its digits are random, so nothing can
/// be planted at it ahead of time, and [`ensemblr_host::files::create_private`] refuses a file
/// that is there anyway.
pub(super) fn temporary_in(directory: &Path, prefix: &str) -> PathBuf {
    directory.join(format!("{prefix}{}.part", uuid::Uuid::now_v7().simple()))
}
