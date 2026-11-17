//! `gh` from GitHub's own release, for a Mac without Homebrew (ADR 0199):
//! the latest `gh_<version>_macOS_<arch>.zip`, checked against the
//! release's checksums file and against GitHub's Developer ID signature,
//! then put at `~/.local/bin/gh`. Nothing here asks for a password.
//!
//! Blocking: the daemon runs [`install`] on a blocking thread. Every step
//! says what it does through `say`, which the run's details show.

use std::fmt::Write as _;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::config::Installs;

/// GitHub's Developer ID team, whose signature the binary must carry.
pub(super) const GITHUB_TEAM: &str = "VEKTX9H2N7";

/// How long any one request may take.
const TIMEOUT: Duration = Duration::from_secs(300);

/// The most of the archive or the checksums file that is read.
const ARCHIVE_MAX: u64 = 200 << 20;

/// Why the archive Install stopped, in words the row shows.
#[derive(Debug, thiserror::Error)]
pub(super) enum ArchiveError {
    #[error("couldn't reach GitHub: {0}")]
    Network(String),
    #[error("GitHub's latest release has no {0}")]
    MissingAsset(String),
    #[error("the download's checksum doesn't match the release's, so it was thrown away")]
    Checksum,
    #[error("couldn't unpack the download: {0}")]
    Unpack(String),
    #[error("the downloaded gh isn't signed by GitHub, so it was thrown away: {0}")]
    Signature(String),
    #[error("couldn't put gh in {path}: {reason}")]
    Place { path: PathBuf, reason: String },
    #[error("stopped")]
    Stopped,
}

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// The release's name for this Mac's processor.
pub(super) const fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "amd64"
    }
}

/// Downloads, checks and places `gh` at `home/.local/bin/gh`. `cancelled`
/// is looked at before each step that changes something.
pub(super) fn install(
    installs: &Installs,
    home: &Path,
    arch: &str,
    say: &dyn Fn(&str),
    cancelled: &AtomicBool,
) -> Result<(), ArchiveError> {
    let release = release(&installs.gh_release, say)?;
    let version = release.tag_name.trim_start_matches('v');
    let archive = format!("gh_{version}_macOS_{arch}.zip");
    let checksums = format!("gh_{version}_checksums.txt");
    let url_of = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.clone())
            .ok_or_else(|| ArchiveError::MissingAsset(name.to_owned()))
    };
    say(&format!("Downloading {archive}"));
    let zip = fetch(&url_of(&archive)?, cancelled)?;
    let sums = String::from_utf8_lossy(&fetch(&url_of(&checksums)?, cancelled)?).into_owned();
    say("Checking the checksum");
    verify_checksum(&zip, &sums, &archive)?;
    stopped(cancelled)?;
    let scratch = tempfile::tempdir().map_err(|error| ArchiveError::Unpack(error.to_string()))?;
    let binary = unpack(
        installs,
        &zip,
        scratch.path(),
        &format!("gh_{version}_macOS_{arch}"),
    )?;
    say("Checking GitHub's signature");
    verify_signature(&installs.codesign, &binary)?;
    stopped(cancelled)?;
    say("Putting gh in ~/.local/bin");
    place(&binary, &home.join(".local/bin"))
}

fn stopped(cancelled: &AtomicBool) -> Result<(), ArchiveError> {
    if cancelled.load(Ordering::Relaxed) {
        Err(ArchiveError::Stopped)
    } else {
        Ok(())
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent("ensemblr")
        .build()
        .into()
}

fn release(url: &str, say: &dyn Fn(&str)) -> Result<Release, ArchiveError> {
    say("Asking GitHub for the latest gh release");
    let mut answer = agent()
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| ArchiveError::Network(error.to_string()))?;
    let text = answer
        .body_mut()
        .with_config()
        .limit(4 << 20)
        .read_to_string()
        .map_err(|error| ArchiveError::Network(error.to_string()))?;
    serde_json::from_str(&text).map_err(|error| ArchiveError::Network(error.to_string()))
}

/// The body at `url`, read in chunks so `cancelled` is looked at between
/// them: Stop ends a slow download within a chunk, not at its end. (A stalled
/// connection still holds the read until [`TIMEOUT`].)
fn fetch(url: &str, cancelled: &AtomicBool) -> Result<Vec<u8>, ArchiveError> {
    let network = |error: &dyn std::fmt::Display| ArchiveError::Network(error.to_string());
    let mut answer = agent().get(url).call().map_err(|error| network(&error))?;
    let mut reader = answer.body_mut().with_config().limit(ARCHIVE_MAX).reader();
    let mut bytes = Vec::new();
    let mut chunk = vec![0_u8; 64 << 10];
    loop {
        stopped(cancelled)?;
        let read = reader.read(&mut chunk).map_err(|error| network(&error))?;
        if read == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(chunk.get(..read).unwrap_or_default());
    }
}

/// `zip`'s SHA-256 is the one `sums` lists for `name`.
fn verify_checksum(zip: &[u8], sums: &str, name: &str) -> Result<(), ArchiveError> {
    let mut actual = String::new();
    for byte in Sha256::digest(zip) {
        let _ = write!(actual, "{byte:02x}");
    }
    let listed = sums.lines().find_map(|line| {
        let (sum, file) = line.split_once(char::is_whitespace)?;
        (file.trim().trim_start_matches('*') == name).then_some(sum)
    });
    if listed.is_some_and(|sum| sum.eq_ignore_ascii_case(&actual)) {
        Ok(())
    } else {
        Err(ArchiveError::Checksum)
    }
}

/// Unpacks `zip` into `scratch` with `unzip`, which refuses paths that
/// climb out of it, and gives `folder/bin/gh`.
fn unpack(
    installs: &Installs,
    zip: &[u8],
    scratch: &Path,
    folder: &str,
) -> Result<PathBuf, ArchiveError> {
    let file = scratch.join("gh.zip");
    std::fs::write(&file, zip).map_err(|error| ArchiveError::Unpack(error.to_string()))?;
    let out = scratch.join("out");
    let ran = Command::new(&installs.unzip)
        .arg("-q")
        .arg(&file)
        .arg("-d")
        .arg(&out)
        .output()
        .map_err(|error| ArchiveError::Unpack(error.to_string()))?;
    if !ran.status.success() {
        return Err(ArchiveError::Unpack(
            String::from_utf8_lossy(&ran.stderr).trim().to_owned(),
        ));
    }
    let binary = out.join(folder).join("bin/gh");
    if binary.is_file() {
        Ok(binary)
    } else {
        Err(ArchiveError::Unpack("the archive has no bin/gh".to_owned()))
    }
}

/// The code requirement of a Developer ID Application signature from
/// GitHub's team: Apple's root, the Developer ID CA and leaf extensions, and
/// the team in the leaf's subject. `codesign` enforces it, so a certificate
/// that doesn't chain to Apple fails whatever its subject says.
fn developer_id_requirement() -> String {
    format!(
        "anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
         and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
         and certificate leaf[subject.OU] = \"{GITHUB_TEAM}\""
    )
}

/// `codesign` accepts the binary's signature under that requirement, and
/// its team is GitHub's.
fn verify_signature(codesign: &Path, binary: &Path) -> Result<(), ArchiveError> {
    let wrong = |reason: String| ArchiveError::Signature(reason);
    let verified = Command::new(codesign)
        .args(["--verify", "--strict"])
        .arg(format!("-R={}", developer_id_requirement()))
        .arg(binary)
        .output()
        .map_err(|error| wrong(error.to_string()))?;
    if !verified.status.success() {
        return Err(wrong(
            String::from_utf8_lossy(&verified.stderr).trim().to_owned(),
        ));
    }
    let described = Command::new(codesign)
        .args(["-dv", "--verbose=4"])
        .arg(binary)
        .output()
        .map_err(|error| wrong(error.to_string()))?;
    let text = String::from_utf8_lossy(&described.stderr);
    let team = text
        .lines()
        .find_map(|line| line.strip_prefix("TeamIdentifier="));
    if team == Some(GITHUB_TEAM) {
        Ok(())
    } else {
        Err(wrong(format!(
            "its team is {}, not GitHub's",
            team.unwrap_or("missing")
        )))
    }
}

/// Copies `binary` into `directory` as `gh`, whole or not at all.
fn place(binary: &Path, directory: &Path) -> Result<(), ArchiveError> {
    let failed = |reason: String| ArchiveError::Place {
        path: directory.join("gh"),
        reason,
    };
    std::fs::create_dir_all(directory).map_err(|error| failed(error.to_string()))?;
    let bytes = std::fs::read(binary).map_err(|error| failed(error.to_string()))?;
    let mut staged =
        tempfile::NamedTempFile::new_in(directory).map_err(|error| failed(error.to_string()))?;
    staged
        .write_all(&bytes)
        .map_err(|error| failed(error.to_string()))?;
    std::fs::set_permissions(staged.path(), std::fs::Permissions::from_mode(0o755))
        .map_err(|error| failed(error.to_string()))?;
    staged
        .persist(directory.join("gh"))
        .map_err(|error| failed(error.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests;
