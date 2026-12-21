//! Credentialed assets restricted to the account instance and the shared bounded disk cache.
use super::{Arc, Failure, KaneoAccountId, Shared, accounts, call, problem};
use sha2::{Digest as _, Sha256};
use std::{fs::File, path::PathBuf, time::SystemTime};
/// Fetches `url` through `account` in `shared`, permitting only its web or API origin.
/// # Errors
/// Returns `AssetHostRefused` before any request for outside URLs, or storage/service failures.
pub(super) async fn fetch(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    url: &str,
) -> Result<PathBuf, Failure> {
    let row = accounts::get(shared, account)?;
    let url = url::Url::parse(url).map_err(|_| {
        problem::shared_failure(ensemblr_protocol::TrackerProblem::AssetHostRefused)
    })?;
    let api = url::Url::parse(&row.api_address).map_err(|_| Failure::Internal)?;
    let web = url::Url::parse(&row.address).map_err(|_| Failure::Internal)?;
    let refused = problem::shared_failure(ensemblr_protocol::TrackerProblem::AssetHostRefused);
    if (url.origin() != api.origin() && url.origin() != web.origin())
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(refused);
    }
    let prefix = format!("{}/asset/", api.path().trim_end_matches('/'));
    let asset = url
        .path()
        .strip_prefix(&prefix)
        .filter(|v| !v.is_empty() && !v.contains('/'))
        .ok_or(refused)?;
    let path = format!("/asset/{}", call::segment(asset));
    let folder = shared.config.places.data_dir.join("kaneo-assets");
    let hash = Sha256::digest(format!("{account}:{}", url.as_str()).as_bytes());
    let destination = folder.join(format!("{hash:x}"));
    if let Ok(file) = File::options().write(true).open(&destination) {
        file.set_modified(SystemTime::now())
            .map_err(|_| Failure::Internal)?;
        return Ok(destination);
    }
    let bytes = call::bytes(shared, account, &path).await?;
    let written = destination.clone();
    tokio::task::spawn_blocking(move || {
        super::super::linear::assets::keep(&folder, &written, &bytes)?;
        super::super::linear::assets::evict(&folder, &written);
        Ok::<_, std::io::Error>(())
    })
    .await
    .map_err(|_| Failure::Internal)?
    .map_err(|_| Failure::Internal)?;
    Ok(destination)
}
