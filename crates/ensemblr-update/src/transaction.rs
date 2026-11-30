//! Failed versions and the identities of the copies that failed.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use serde::Deserialize;

use crate::layout::{Layout, LockGuard, PrivateDir, STATE_LIMIT};
use crate::marker::Marker;

/// Failed versions, including the single-entry record written by older builds.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RollbackHistory {
    Copies(BTreeMap<String, Option<(u64, u64)>>),
    Versions(BTreeSet<String>),
    Legacy { version: String },
}

/// Reads the rollback history, returning an empty set for a first install.
fn rollback_history(dir: &PrivateDir) -> io::Result<BTreeMap<String, Option<(u64, u64)>>> {
    match dir.read("rolled-back.json".as_ref(), STATE_LIMIT) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(RollbackHistory::Copies(copies)) => Ok(copies),
            Ok(RollbackHistory::Versions(versions)) => Ok(versions
                .into_iter()
                .map(|version| (version, None))
                .collect()),
            Ok(RollbackHistory::Legacy { version }) => Ok(BTreeMap::from([(version, None)])),
            Err(error) => {
                tracing::warn!(%error, "ignoring malformed rollback history");
                Ok(BTreeMap::new())
            }
        },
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
