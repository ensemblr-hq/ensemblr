//! GitHub owners' avatars for the app's project dialogs and sidebar: each
//! fetched once from github.com, kept under `<data>/cache/avatars/`, and
//! answered as a file on this computer, since the app fetches nothing
//! itself. An owner whose fetch failed isn't asked for again for
//! [`RETRY_AFTER`], so a daemon started offline catches up.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ensemblr_protocol::settings::SettingsResponse;
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// Where avatars come from.
const GITHUB: &str = "https://github.com";

/// The size asked for, in pixels: twice the largest the app draws.
const SIZE: u32 = 64;

/// The largest avatar kept; a 64-pixel one is a few kilobytes.
const BYTES_MAX: u64 = 512 * 1024;

/// How long one fetch may take, redirects included.
const TIMEOUT: Duration = Duration::from_secs(10);

/// How long a failed owner waits before it is fetched again.
const RETRY_AFTER: Duration = Duration::from_mins(10);

/// The longest login taken; GitHub's own stop at 39 characters, managed
/// users' carry a suffix.
const LOGIN_MAX: usize = 100;

/// What the avatars remember for the daemon's run.
#[derive(Debug)]
pub(crate) struct Service {
    /// Where they are fetched from.
    base: String,
    /// The owners whose fetch failed, lowercased, and when.
    failed: Mutex<HashMap<String, Instant>>,
}

impl Service {
    pub(crate) fn new() -> Self {
        Self::with_base(GITHUB)
    }

    fn with_base(base: &str) -> Self {
        Self {
            base: base.to_owned(),
            failed: Mutex::new(HashMap::new()),
        }
    }

    /// `owner`'s avatar in `dir`, fetched into it the first time; `None`
    /// when it couldn't be had.
    async fn get(&self, dir: PathBuf, owner: &str) -> Result<Option<PathBuf>, Failure> {
        if !is_login(owner) {
            return Err(Failure::InvalidRequest {
                field: "owner".to_owned(),
            });
        }
        let key = owner.to_ascii_lowercase();
        let path = dir.join(&key);
        if path.is_file() {
            return Ok(Some(path));
        }
        if self
            .failed()
            .get(&key)
            .is_some_and(|at| at.elapsed() < RETRY_AFTER)
        {
            return Ok(None);
        }
        let url = format!("{}/{key}.png?size={SIZE}", self.base);
        let fetched = tokio::task::spawn_blocking(move || fetch(&url, &dir, &path)).await;
        match fetched {
            Ok(Ok(path)) => Ok(Some(path)),
            Ok(Err(why)) => {
                tracing::debug!(owner, why, "couldn't fetch an avatar");
                self.failed().insert(key, Instant::now());
                Ok(None)
            }
            Err(error) => {
                tracing::warn!(%error, "fetching an avatar failed");
                self.failed().insert(key, Instant::now());
                Ok(None)
            }
        }
    }

    fn failed(&self) -> std::sync::MutexGuard<'_, HashMap<String, Instant>> {
        self.failed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `GhAvatar`.
pub(crate) async fn avatar(shared: &Arc<Shared>, owner: String) -> Result<Response, Failure> {
    let dir = shared.config.places.data_dir.join("cache").join("avatars");
    let path = shared.settings.avatars.get(dir, &owner).await?;
    Ok(Response::Settings(SettingsResponse::GhAvatar { path }))
}

/// Whether `owner` is a login that is safe in a URL and a file name.
fn is_login(owner: &str) -> bool {
    !owner.is_empty()
        && owner.len() <= LOGIN_MAX
        && !owner.starts_with('-')
        && owner
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// Whether `bytes` start as an image GPUI reads: PNG, JPEG, GIF or WebP.
fn is_image(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"\xff\xd8\xff")
        || bytes.starts_with(b"GIF8")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()))
}

/// Fetches `url` into `path`, in `dir`, whole or not at all. Blocks.
fn fetch(url: &str, dir: &Path, path: &Path) -> Result<PathBuf, &'static str> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let mut answer = agent.get(url).call().map_err(|_| "request")?;
    let bytes = answer
        .body_mut()
        .with_config()
        .limit(BYTES_MAX)
        .read_to_vec()
        .map_err(|_| "body")?;
    if !is_image(&bytes) {
        return Err("not an image");
    }
    std::fs::create_dir_all(dir).map_err(|_| "cache folder")?;
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|_| "temporary file")?;
    file.write_all(&bytes).map_err(|_| "write")?;
    file.persist(path).map_err(|_| "rename")?;
    Ok(path.to_owned())
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    use ensemblr_protocol::Failure;

    use super::{Service, is_image};

    /// The smallest start of a PNG `is_image` takes.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    /// Serves `body` once on a local port; its base URL.
    fn serve_once(body: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _read = stream.read(&mut request).unwrap();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        });
        base
    }

    /// A base nothing listens on.
    fn unreachable() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    }

    #[tokio::test]
    async fn an_owner_that_isnt_a_login_is_refused() {
        let service = Service::with_base(&unreachable());
        let dir = tempfile::tempdir().unwrap();

        for owner in ["", "../etc", "a/b", "-x", "a.b", "x?y"] {
            let got = service.get(dir.path().to_owned(), owner).await;
            assert!(
                matches!(got, Err(Failure::InvalidRequest { .. })),
                "{owner}: {got:?}"
            );
        }
    }

    #[tokio::test]
    async fn an_avatar_is_fetched_once_then_read_from_the_cache() {
        let service = Service::with_base(&serve_once(PNG));
        let dir = tempfile::tempdir().unwrap();

        let first = service
            .get(dir.path().to_owned(), "Octo-Cat")
            .await
            .unwrap();
        // The server answered once: a second fetch would fail.
        let second = service
            .get(dir.path().to_owned(), "octo-cat")
            .await
            .unwrap();

        let path = dir.path().join("octo-cat");
        assert_eq!(first.as_deref(), Some(path.as_path()));
        assert_eq!(second, first);
        assert_eq!(std::fs::read(&path).unwrap(), PNG);
    }

    #[tokio::test]
    async fn a_failed_owner_waits_before_it_is_asked_for_again() {
        let service = Service::with_base(&unreachable());
        let dir = tempfile::tempdir().unwrap();

        let got = service.get(dir.path().to_owned(), "octocat").await;

        assert_eq!(got, Ok(None));
        assert!(service.failed().contains_key("octocat"));
        assert!(!dir.path().join("octocat").exists());
    }

    #[tokio::test]
    async fn a_page_that_isnt_an_image_is_not_kept() {
        let service = Service::with_base(&serve_once(b"<html>rate limited</html>"));
        let dir = tempfile::tempdir().unwrap();

        let got = service.get(dir.path().to_owned(), "octocat").await;

        assert_eq!(got, Ok(None));
        assert!(!dir.path().join("octocat").exists());
    }

    #[test]
    fn images_are_told_by_their_first_bytes() {
        assert!(is_image(PNG));
        assert!(is_image(b"\xff\xd8\xff\xe0"));
        assert!(is_image(b"GIF89a"));
        assert!(is_image(b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(!is_image(b"<!DOCTYPE html>"));
    }
}
