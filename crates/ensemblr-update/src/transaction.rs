//! Failed versions and the identities of the copies that failed.

use std::collections::BTreeMap;
use std::io;

use crate::layout::{Layout, LockGuard, PrivateDir, STATE_LIMIT};
use crate::marker::Marker;

/// Reads the rollback history in `dir`: each failed version and the identity
/// of its copy. Returns an empty map for a first install or a malformed file.
fn rollback_history(dir: &PrivateDir) -> io::Result<BTreeMap<String, Option<(u64, u64)>>> {
    match dir.read("rolled-back.json".as_ref(), STATE_LIMIT) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_else(|error| {
            tracing::warn!(%error, "ignoring malformed rollback history");
            BTreeMap::new()
        })),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(error),
    }
}

/// Whether `version` is in the rollback history.
pub(crate) fn was_rolled_back(layout: &Layout, version: &str) -> io::Result<bool> {
    match layout.private(false) {
        Ok(directory) => Ok(rollback_history(&directory)?.contains_key(version)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Persists the failure of `version` after restoring the original copy.
pub(crate) fn record_rolled_back(lock: &LockGuard, marker: &Marker) -> io::Result<()> {
    let mut history = rollback_history(&lock.directory)?;
    history.insert(
        marker.version.clone(),
        Some((marker.new_dev, marker.new_ino)),
    );
    let bytes = serde_json::to_vec(&history).map_err(io::Error::other)?;
    lock.directory
        .write("rolled-back.json".as_ref(), &bytes, STATE_LIMIT)
}
