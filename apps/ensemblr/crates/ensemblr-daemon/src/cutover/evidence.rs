//! Documented Ensemblr 0.2 places and app-owned evidence for the review.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use ensemblr_core::cutover::{CutoverFingerprint, CutoverPath, CutoverRootIdentity};
use ensemblr_protocol::CutoverEvidenceProblem;
use ensemblr_protocol::places::physical;
use ensemblr_protocol::settings::IoKind;
use ensemblr_protocol::{CutoverApplyProblem, CutoverFailure, CutoverScanProblem, Failure};
use serde_json::Value;

use super::scan;
use crate::{config::Config, user_config::write::write_failed};

const LEGACY_CONFIG: &str = "electron-config.json";
const RECEIPT: &str = "cutover-applied";

/// The Electron config directory under the daemon's HOME on either OS.
pub(super) fn config_dir(config: &Config) -> PathBuf {
    config.harness_homes.home.join(".config/ensemblr")
}

/// The documented database on both OSes and the Linux Local Storage profile.
fn markers(config: &Config) -> impl Iterator<Item = (PathBuf, bool)> {
    let config_dir = config_dir(config);
    let database = if cfg!(target_os = "macos") {
        config
            .harness_homes
            .home
            .join("Library/Application Support/dev.ensemblr.app/ensemblr.db")
    } else {
        config_dir.join("ensemblr.db")
    };
    let profile =
        cfg!(target_os = "linux").then(|| (config_dir.join("electron/Local Storage"), true));
    std::iter::once((database, false)).chain(profile)
}

/// Inspects only metadata for a marker at `path`. A valid symlink counts.
fn marker(path: &Path, directory: bool) -> Result<bool, CutoverEvidenceProblem> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(if directory {
            metadata.is_dir()
        } else {
            metadata.is_file()
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't inspect cutover evidence");
            Err(CutoverEvidenceProblem {
                path: path.to_owned(),
                kind: if error.kind() == io::ErrorKind::PermissionDenied {
                    IoKind::PermissionDenied
                } else {
                    IoKind::Other
                },
            })
        }
    }
}

/// Whether `path` is itself a regular file.
fn regular_file(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|metadata| metadata.is_file())
}

/// Whether the source and destination refer to the same config file.
pub(super) fn shared_config(config: &Config) -> bool {
    identity(&config_dir(config).join(ensemblr_core::config::FILE))
        == identity(&config.places.config_file())
}

/// Canonicalizes an existing `path`, or resolves its existing ancestors.
pub(super) fn identity(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| physical(path))
}

/// Finds legacy evidence and retains the first metadata failure for review.
fn installation(config: &Config) -> (bool, Option<CutoverEvidenceProblem>) {
    let mut found = false;
    let mut problem = None;
    for (path, directory) in markers(config) {
        match marker(&path, directory) {
            Ok(present) => found |= present,
            Err(error) if problem.is_none() => problem = Some(error),
            Err(_) => {}
        }
    }
    (found, problem)
}

/// Offers review for `root` when legacy evidence is present or unreadable.
pub(super) fn offer(config: &Config, root: &Path) -> Option<ensemblr_protocol::CutoverOffer> {
    if !config.product.is_release_build()
        || regular_file(&config.places.data_dir.join("cutover-declined"))
        || is_applied_root(config, root)
    {
        return None;
    }
    let (found, evidence_problem) = installation(config);
    (found || evidence_problem.is_some()).then(|| ensemblr_protocol::CutoverOffer {
        suggested_root: root.to_owned(),
        evidence_problem,
    })
}

/// Whether the receipt covers `root` by path, including a restored directory.
pub(crate) fn is_applied_root(config: &Config, root: &Path) -> bool {
    applied_root(config).is_some_and(|applied| Path::new(applied.as_str()) == identity(root))
}

/// Reads the canonical root recorded by the last successful apply.
fn applied_root(config: &Config) -> Option<CutoverPath> {
    let path = config.places.data_dir.join(RECEIPT);
    let bytes = crate::files::read_small(&path, crate::files::SMALL_FILE_MAX)
        .inspect_err(|error| {
            if error.kind() != io::ErrorKind::NotFound {
                tracing::warn!(%error, path = %path.display(), "couldn't read cutover receipt");
            }
        })
        .ok()??;
    serde_json::from_slice(&bytes)
        .map(|receipt: Receipt| receipt.root)
        .ok()
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Receipt {
    root: CutoverPath,
    fingerprint: CutoverFingerprint,
    #[serde(default)]
    root_identity: Option<CutoverRootIdentity>,
}

/// Accepts objects allowed by 0.2's schema version rule, where omission
/// means version 1.
fn valid_config(bytes: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Map<String, Value>>(bytes).is_ok_and(|config| {
        config
            .get("schemaVersion")
            .is_none_or(|version| *version == 1)
    })
}

/// Reads the legacy config snapshot, or the live config if still intact.
/// An installation with no config used the defaults. Its absent config is
/// fingerprinted as empty bytes.
pub(super) fn config_bytes(config: &Config) -> Result<Vec<u8>, Failure> {
    let snapshot = config.places.data_dir.join(LEGACY_CONFIG);
    if let Some(bytes) = scan::legacy_config(&snapshot)? {
        return Ok(bytes);
    }
    let source = config_dir(config).join(ensemblr_core::config::FILE);
    match scan::legacy_config(&source)? {
        Some(bytes) if valid_config(&bytes) => Ok(bytes),
        None => Ok(Vec::new()),
        Some(_) => Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ConfigParse,
        })),
    }
}

/// Before Settings rewrites a shared config path, saves exactly the bytes
/// it is about to replace. An empty snapshot records that the legacy app
/// used defaults and had no file. Returns the path if this patch published
/// the snapshot, so the patch can remove it if it retries or fails.
/// A crash after this publication and before the Settings rename leaves
/// this snapshot authoritative, even if 0.2 saves the live file again.
pub(crate) fn preserve_config(
    config: &Config,
    before: Option<&[u8]>,
) -> Result<Option<PathBuf>, Failure> {
    if !config.product.is_release_build()
        || !shared_config(config)
        || (before.is_none() && !installation(config).0)
    {
        return Ok(None);
    }
    let snapshot = config.places.data_dir.join(LEGACY_CONFIG);
    if regular_file(&snapshot) {
        return Ok(None);
    }
    publish_once(&snapshot, before.unwrap_or_default())
        .map(|created| created.then_some(snapshot.clone()))
        .map_err(|error| write_failed(&snapshot, &error, "preserve the legacy config"))
}

/// Records the confirmed canonical root and reviewed fingerprint for this config.
/// Withdraws a receipt left visible by a failed directory sync.
pub(super) fn record_apply(
    config: &Config,
    root: CutoverPath,
    fingerprint: CutoverFingerprint,
    root_identity: CutoverRootIdentity,
) -> Result<(), Failure> {
    let path = config.places.data_dir.join(RECEIPT);
    let bytes = serde_json::to_vec(&Receipt {
        root,
        fingerprint,
        root_identity: Some(root_identity),
    })
    .map_err(receipt_error)?;
    crate::files::write_atomic(&path, &bytes)
        .inspect_err(|_| {
            if crate::files::read_small(&path, crate::files::SMALL_FILE_MAX)
                .is_ok_and(|current| current.as_deref() == Some(bytes.as_slice()))
                && let Err(error) = fs::remove_file(&path)
            {
                tracing::error!(%error, "couldn't withdraw the unsynced cutover receipt");
            }
        })
        .map_err(receipt_error)
}

/// Stores the user's permanent refusal independently of any apply receipt.
pub(super) fn decline(config: &Config) -> Result<(), Failure> {
    publish_once(
        &config.places.data_dir.join("cutover-declined"),
        b"declined",
    )
    .map(|_| ())
    .map_err(receipt_error)
}

/// Logs `error` and returns the typed persistence failure.
fn receipt_error(error: impl std::fmt::Display) -> Failure {
    tracing::error!(%error, "couldn't record cutover decision");
    Failure::Cutover(CutoverFailure::Apply {
        detail: CutoverApplyProblem::Receipt,
    })
}

/// Durably publishes `bytes` at an app-owned `path`. Returns whether this
/// call created it, preserving the first complete file on retries.
fn publish_once(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("no daemon data directory"))?;
    let directory_handle = File::open(directory)?;
    if regular_file(path) {
        directory_handle.sync_all()?;
        return Ok(false);
    }
    let mut staged = tempfile::NamedTempFile::new_in(directory)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    match staged.persist_noclobber(path) {
        Ok(_) => {
            directory_handle.sync_all().inspect_err(|_| {
                if let Err(error) = fs::remove_file(path) {
                    tracing::error!(%error, path = %path.display(), "couldn't undo cutover artifact publication");
                }
            })?;
            Ok(true)
        }
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists && regular_file(path) => {
            directory_handle.sync_all()?;
            Ok(false)
        }
        Err(error) => Err(error.error),
    }
}
