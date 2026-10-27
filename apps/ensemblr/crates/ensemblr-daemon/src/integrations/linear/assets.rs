//! `LinearAsset` (plan §2.5 Assets): an image of an issue's, fetched by
//! the daemon with the account's token from Linear's uploads host alone,
//! at most 20 MB, kept `0600` under the data folder by the hash of its
//! address without the signature, the least recently used going first
//! past 200 MB. The app draws the file.

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::assets::{on_uploads_host, strip_signature};
use ensemblr_protocol::{Failure, IntegrationsFailure, IntegrationsResponse, Response};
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
pub(super) async fn fetch(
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
    if let Ok(file) = fs::File::options().write(true).open(&path) {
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
fn keep(folder: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let partial = path.with_extension("partial");
    let mut file = fs::File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&partial)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&partial, path)
}

/// Removes the least recently used images past [`BUDGET`], never `kept`.
fn evict(folder: &Path, kept: &Path) {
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
    use ensemblr_core::integrations::LinearAccountId;

    use super::filename;

    #[test]
    fn the_same_upload_in_two_accounts_has_two_cache_entries() {
        let first: LinearAccountId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
        let second: LinearAccountId = "00000000-0000-0000-0000-000000000002".parse().unwrap();
        let url = "https://uploads.linear.app/o/image.png";

        assert_ne!(filename(first, url), filename(second, url));
    }
}
