//! Failed versions and the identities of the copies that failed.

use std::collections::{BTreeMap, BTreeSet};
use std::{fs, io};

use serde::Deserialize;

use crate::layout::Layout;
use crate::marker::{self, Marker};

/// Failed versions, including the single-entry record written by older builds.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RollbackHistory {
    Copies(BTreeMap<String, Option<(u64, u64)>>),
    Versions(BTreeSet<String>),
    Legacy { version: String },
}

/// Reads the rollback history, returning an empty set for a first install.
fn rollback_history(layout: &Layout) -> io::Result<BTreeMap<String, Option<(u64, u64)>>> {
    match fs::read(layout.rolled_back_file()) {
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
    Ok(rollback_history(layout)?.contains_key(version))
}

/// Persists the failure of `version` after restoring the original copy.
pub(crate) fn record_rolled_back(layout: &Layout, marker: &Marker) -> io::Result<()> {
    let mut history = rollback_history(layout)?;
    history.insert(
        marker.version.clone(),
        Some((marker.new_dev, marker.new_ino)),
    );
    let bytes = serde_json::to_vec(&history).map_err(io::Error::other)?;
    marker::write_atomic(&layout.rolled_back_file(), &bytes)
}
