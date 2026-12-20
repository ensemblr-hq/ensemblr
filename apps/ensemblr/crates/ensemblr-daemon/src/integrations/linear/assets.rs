//! `LinearAsset` (plan §2.5 Assets): an image of an issue's, fetched by
//! the daemon with the account's token from Linear's uploads host alone,
//! at most 20 MB, kept `0600` under the data folder by the hash of its
//! address without the signature, the least recently used going first
//! past 200 MB. The app draws the file.

use std::fs::{self, File};
use std::os::fd::OwnedFd;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::assets::{on_uploads_host, strip_signature};
use ensemblr_protocol::{Failure, IntegrationsFailure, IntegrationsResponse, Response};
use rustix::fs::{AtFlags, Mode, OFlags};
use rustix::io::Errno;
use sha2::{Digest as _, Sha256};

use super::{accounts, call, reads};
use crate::shared::Shared;

/// The most the folder keeps.
const BUDGET: u64 = 200 * 1024 * 1024;

/// Where the images are kept.
fn folder(shared: &Shared) -> PathBuf {
    shared.config.places.data_dir.join("linear-assets")
}

/// `LinearAsset` → `AssetFile { path }`.
pub(crate) async fn fetch(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    url: &str,
) -> Result<Response, Failure> {
    let url = strip_signature(url);
    if !on_uploads_host(&url, &reads::uploads_host(shared)) {
        return Err(Failure::Integrations(
            IntegrationsFailure::LinearAssetHostRefused,
        ));
    }
    if accounts::get(shared, account).is_none() {
        return Err(Failure::Integrations(
            IntegrationsFailure::UnknownLinearAccount { account },
        ));
    }
    let folder = folder(shared);
    let path = folder.join(filename(account, &url));
    if let Ok(file) = File::options().write(true).open(&path) {
        // Used now: the last to go.
        let _touched = file.set_modified(SystemTime::now());
        return Ok(answer(path));
    }
    let bytes = call::image(shared, account, &url)
        .await
        .map_err(|problem| problem.failure(account, ""))?;
    let (writing, written) = (folder.clone(), path.clone());
    tokio::task::spawn_blocking(move || {
        keep(&writing, &written, &bytes)?;
        evict(&writing, &written);
        Ok::<_, std::io::Error>(())
    })
    .await
    .map_err(|_| Failure::Internal)?
    .map_err(|error| {
        tracing::warn!(%error, "couldn't keep a Linear image");
        Failure::Internal
    })?;
    Ok(answer(path))
}

fn filename(account: LinearAccountId, url: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(account.to_string().as_bytes());
    digest.update([0]);
    digest.update(url.as_bytes());
    let digest = digest.finalize();
    format!("{digest:x}")
}

fn answer(path: PathBuf) -> Response {
    Response::Integrations(IntegrationsResponse::AssetFile { path })
}

/// Writes `bytes` to `path`, readable by the user alone, whole or not at
/// all.
///
/// # Errors
/// Returns filesystem errors if the private atomic write fails.
pub(crate) fn keep(folder: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let directory = rustix::fs::open(
        folder,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let destination = path.file_name().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "asset path has no file name",
        )
    })?;
    let partial = format!(
        ".{}-{}.partial",
        destination.to_string_lossy(),
        uuid::Uuid::now_v7().simple()
    );
    let written = fill(&directory, &partial, bytes).and_then(|()| {
        rustix::fs::renameat(&directory, partial.as_str(), &directory, destination)
            .map_err(std::io::Error::from)
    });
    if written.is_err() {
        let _gone = rustix::fs::unlinkat(&directory, partial.as_str(), AtFlags::empty());
    }
    written
}

/// Creates one unique partial file relative to the verified cache directory.
fn fill(directory: &OwnedFd, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let fd = rustix::fs::openat(directory, name, flags, Mode::RUSR | Mode::WUSR)?;
    let mut remaining = bytes;
    while !remaining.is_empty() {
        match rustix::io::write(&fd, remaining) {
            Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
            Ok(written) => {
                remaining = remaining.get(written..).ok_or_else(|| {
                    std::io::Error::other("asset write exceeded its input buffer")
                })?;
            }
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
    rustix::fs::fsync(fd).map_err(std::io::Error::from)
}

/// Removes the least recently used images past [`BUDGET`], never `kept`.
pub(crate) fn evict(folder: &Path, kept: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            Some((metadata.modified().ok()?, metadata.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    files.sort();
    for (_, size, path) in files {
        if total <= BUDGET {
            break;
        }
        if path != kept && fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::sync::{Arc, Barrier};

    use ensemblr_core::integrations::LinearAccountId;

    use super::{filename, keep};

    #[test]
    fn the_same_upload_in_two_accounts_has_two_cache_entries() {
        let first: LinearAccountId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
        let second: LinearAccountId = "00000000-0000-0000-0000-000000000002".parse().unwrap();
        let url = "https://uploads.linear.app/o/image.png";

        assert_ne!(filename(first, url), filename(second, url));
    }

    #[test]
    fn a_hostile_partial_link_is_never_followed() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("linear-assets");
        fs::create_dir(&folder).unwrap();
        let path = folder.join("digest");
        let victim = temp.path().join("victim");
        fs::write(&victim, b"keep").unwrap();
        symlink(&victim, path.with_extension("partial")).unwrap();

        keep(&folder, &path, b"image").unwrap();

        assert_eq!(fs::read(victim).unwrap(), b"keep");
        assert_eq!(fs::read(path).unwrap(), b"image");
    }

    #[test]
    fn concurrent_writers_publish_only_complete_images() {
        let temp = tempfile::tempdir().unwrap();
        let folder = Arc::new(temp.path().join("linear-assets"));
        let path = Arc::new(folder.join("digest"));
        let barrier = Arc::new(Barrier::new(8));
        let fixtures: Vec<Vec<u8>> = (0..8).map(|byte| vec![byte; 1024 * 1024]).collect();
        let writers: Vec<_> = fixtures
            .iter()
            .cloned()
            .map(|bytes| {
                let folder = Arc::clone(&folder);
                let path = Arc::clone(&path);
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    keep(&folder, &path, &bytes)
                })
            })
            .collect();

        for writer in writers {
            writer.join().unwrap().unwrap();
        }
        let published = fs::read(&*path).unwrap();
        assert!(fixtures.contains(&published));
    }
}
