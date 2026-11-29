//! Documented Ensemblr 0.2 places and app-owned evidence for the review.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use ensemblr_core::cutover::CutoverFingerprint;
use ensemblr_protocol::places::physical;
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

/// Whether the 0.2.6 architecture map's private store exists for this HOME.
/// Its file metadata is sufficient evidence. The database is never opened.
fn has_installation(config: &Config) -> bool {
    let directory = if cfg!(target_os = "macos") {
        config
            .harness_homes
            .home
            .join("Library/Application Support/dev.ensemblr.app")
    } else {
        config_dir(config)
    };
    regular_file(&directory.join("ensemblr.db"))
}

/// Whether `path` is itself a regular file.
fn regular_file(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|metadata| metadata.is_file())
}

/// Whether this daemon starts with evidence of a legacy installation and
/// no successful-apply receipt.
pub(crate) fn pending(config: &Config) -> bool {
    config.product.is_release_build()
        && !regular_file(&config.places.data_dir.join(RECEIPT))
        && (has_installation(config) || regular_file(&config.places.data_dir.join(LEGACY_CONFIG)))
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
        None if has_installation(config) => Ok(Vec::new()),
        None => Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ConfigRead,
        })),
        Some(_) => Err(Failure::Cutover(CutoverFailure::Scan {
            detail: CutoverScanProblem::ConfigParse,
        })),
    }
}

/// Before Settings rewrites a shared config path, saves exactly the bytes
/// it is about to replace. An empty snapshot records that the legacy app
/// used defaults and had no file. Returns the path if this patch published
/// the snapshot, so the patch can remove it if it retries or fails.
pub(crate) fn preserve_config(
    config: &Config,
    before: Option<&[u8]>,
) -> Result<Option<PathBuf>, Failure> {
    if !config.product.is_release_build() || !has_installation(config) {
        return Ok(None);
    }
    let source = config_dir(config).join(ensemblr_core::config::FILE);
    if physical(&source) != physical(&config.places.config_file()) {
        return Ok(None);
    }
    let snapshot = config.places.data_dir.join(LEGACY_CONFIG);
    if regular_file(&snapshot) {
        return Ok(None);
    }
    if before.is_some_and(|bytes| !valid_config(bytes)) {
        return Err(Failure::SettingsUnparseable { path: source });
    }
    if let Some(bytes) = before
        && scan::legacy_config(&source)?.as_deref() != Some(bytes)
    {
        return Err(Failure::Settings(
            ensemblr_protocol::settings::SettingsFailure::ConfigChangedOnDisk,
        ));
    }
    publish_once(&snapshot, before.unwrap_or_default())
        .map(|created| created.then_some(snapshot.clone()))
        .map_err(|error| write_failed(&snapshot, &error, "preserve the legacy config"))
}

/// Records the first successful apply of a reviewed `fingerprint` under
/// this daemon's data directory, including plans with zero adoptions.
pub(super) fn record_apply(
    config: &Config,
    fingerprint: CutoverFingerprint,
) -> Result<(), Failure> {
    let path = config.places.data_dir.join(RECEIPT);
    publish_once(&path, fingerprint.as_bytes())
        .map(|_| ())
        .map_err(|error| {
            tracing::error!(%error, path = %path.display(), "couldn't record successful cutover");
            Failure::Cutover(CutoverFailure::Apply {
                detail: CutoverApplyProblem::Receipt,
            })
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
