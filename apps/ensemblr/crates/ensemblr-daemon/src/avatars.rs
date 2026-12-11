//! GitHub owners' avatars for the app's project dialogs and sidebar. The
//! daemon answers with the file under `<data>/cache/avatars/` and refreshes
//! stale files in the background. A failed fetch leaves the old file in
//! place and waits for [`RETRY_AFTER`] before trying again.

use sha2::{Digest, Sha256};

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use tokio::sync::watch;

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

/// How long a saved avatar is fresh.
const FRESH_FOR: Duration = Duration::from_hours(24);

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
    /// Running and recently failed fetches, keyed by lowercased owner.
    attempts: Arc<Attempts>,
}

type Attempts = Mutex<HashMap<String, Attempt>>;

#[derive(Debug)]
enum Attempt {
    Running(watch::Receiver<()>),
    Failed(Instant),
}

/// Holds a fetch slot until the blocking job finishes or is dropped.
struct FetchSlot {
    attempts: Arc<Attempts>,
    key: String,
    saved: bool,
}

impl Drop for FetchSlot {
    /// Releases the owner's fetch slot and starts the retry delay on failure.
    fn drop(&mut self) {
        let mut attempts = self.attempts.lock().unwrap_or_else(PoisonError::into_inner);
        if self.saved {
            attempts.remove(&self.key);
        } else {
            attempts.insert(
                std::mem::take(&mut self.key),
                Attempt::Failed(Instant::now()),
            );
        }
    }
}

impl Service {
    pub(crate) fn new() -> Self {
        Self::with_base(GITHUB)
    }

    /// Creates an empty avatar service fetching images from `base`.
    fn with_base(base: &str) -> Self {
        Self {
            base: base.to_owned(),
            attempts: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Returns `owner`'s saved avatar from `dir`, refreshing it in the
    /// background when stale. Waits for a fetch only if no file is saved.
    ///
    /// # Errors
    ///
    /// Refuses an invalid GitHub login.
    async fn get(&self, dir: PathBuf, owner: &str) -> Result<Option<PathBuf>, Failure> {
        if !is_login(owner) {
            return Err(Failure::InvalidRequest {
                field: "owner".to_owned(),
            });
        }
        let key = owner.to_ascii_lowercase();
        let path = dir.join(&key);
        let (cached, running) = self.refresh(dir, &path, key);
        if cached {
            return Ok(Some(path));
        }
        if let Some(mut running) = running {
            let _finished = running.changed().await;
        }
        Ok(path.is_file().then_some(path))
    }

    /// Checks the file at `path` and starts a fetch into `dir` for `key`
    /// if needed. Returns whether the file exists and a completion receiver
    /// for any running fetch. The lock covers both the age check and the
    /// reservation so requests can't start duplicate refreshes.
    fn refresh(
        &self,
        dir: PathBuf,
        path: &Path,
        key: String,
    ) -> (bool, Option<watch::Receiver<()>>) {
        let mut attempts = self.attempts.lock().unwrap_or_else(PoisonError::into_inner);
        let file = std::fs::metadata(path)
            .ok()
            .filter(std::fs::Metadata::is_file);
        let cached = file.is_some();
        if is_fresh(file.and_then(|file| file.modified().ok())) {
            return (cached, None);
        }
        match attempts.get(&key) {
            Some(Attempt::Running(running)) => return (cached, Some(running.clone())),
            Some(Attempt::Failed(at)) if at.elapsed() < RETRY_AFTER => return (cached, None),
            _ => {}
        }
        let (done, running) = watch::channel(());
        attempts.insert(key.clone(), Attempt::Running(running.clone()));
        drop(attempts);
        let mut slot = FetchSlot {
            attempts: Arc::clone(&self.attempts),
            key,
            saved: false,
        };
        let url = format!("{}/{}.png?size={SIZE}", self.base, slot.key);
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            match fetch(&url, &dir, &path) {
                Ok(()) => slot.saved = true,
                Err(why) => tracing::debug!(owner = slot.key, why, "couldn't fetch an avatar"),
            }
            drop(slot);
            drop(done);
        });
        (cached, Some(running))
    }
}

/// Whether `modified` is recent enough to skip a refresh. An unknown
/// age or a future timestamp allows a refresh.
fn is_fresh(modified: Option<SystemTime>) -> bool {
    modified.is_some_and(|modified| modified.elapsed().is_ok_and(|age| age < FRESH_FOR))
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

/// Fetches `url` into `path` in `dir` and replaces the file atomically. Blocks.
///
/// # Errors
///
/// Returns the failed step when the request, validation or cache write fails.
fn fetch(url: &str, dir: &Path, path: &Path) -> Result<(), &'static str> {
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
    Ok(())
}

/// Returns the public avatar for `owner` on `host` and `forge`, cached without image credentials.
pub(crate) async fn forge_avatar(
    shared: &Arc<Shared>,
    forge: ensemblr_core::forge::Forge,
    host: String,
    owner: String,
) -> Result<Response, Failure> {
    if forge == ensemblr_core::forge::Forge::Github {
        return avatar(shared, owner).await;
    }
    let encoded = url::form_urlencoded::byte_serialize(owner.as_bytes()).collect::<String>();
    let group: Result<serde_json::Value, _> =
        crate::quick_start::gitlab_json(shared, &host, &format!("groups/{encoded}")).await;
    let metadata = match group {
        Ok(group) => Some(group),
        Err(Failure::GlabFailed {
            status: Some(404), ..
        }) => {
            let users: Vec<serde_json::Value> = crate::quick_start::gitlab_json(
                shared,
                &host,
                &format!("users?username={encoded}"),
            )
            .await
            .unwrap_or_default();
            users
                .into_iter()
                .find(|user| user["username"].as_str() == Some(&owner))
        }
        Err(_) => None,
    };
    let Some(address) = metadata
        .as_ref()
        .and_then(|value| value["avatar_url"].as_str())
    else {
        return Ok(Response::Settings(SettingsResponse::GhAvatar {
            path: None,
        }));
    };
    let base =
        url::Url::parse(&format!("https://{host}/")).map_err(|_| Failure::InvalidRequest {
            field: "host".to_owned(),
        })?;
    let address = base.join(address).map_err(|_| Failure::Internal)?;
    if address.scheme() != "https" || !address.username().is_empty() || address.password().is_some()
    {
        return Err(Failure::InvalidRequest {
            field: "avatar_url".to_owned(),
        });
    }
    let key = format!("{:x}", Sha256::digest(format!("{host}/{owner}").as_bytes()));
    let dir = shared.config.places.data_dir.join("cache/avatars/gitlab");
    let path = dir.join(key);
    let saved = path.clone();
    let address = address.to_string();
    let path = tokio::task::spawn_blocking(move || {
        let fresh = saved
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age < FRESH_FOR);
        // shortcut: GitLab avatars lack single-flight and retry backoff; share the GitHub fetch scheduler when concurrent or repeated failures need suppression.
        if fresh || fetch(&address, &dir, &saved).is_ok() || saved.is_file() {
            Some(saved)
        } else {
            None
        }
    })
    .await
    .map_err(|_| Failure::Internal)?;
    Ok(Response::Settings(SettingsResponse::GhAvatar { path }))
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
        serve_after(body, || {})
    }

    /// Serves `body` once after `before_reply` returns and gives the base URL.
    fn serve_after(body: &'static [u8], before_reply: impl FnOnce() + Send + 'static) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _read = stream.read(&mut request).unwrap();
            before_reply();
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
        assert!(matches!(
            service.attempts.lock().unwrap().get("octocat"),
            Some(super::Attempt::Failed(_))
        ));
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

    /// Writes the old image at `path` with the given modification time.
    fn cached_at(path: &std::path::Path, modified: std::time::SystemTime) {
        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(b"GIF89a old").unwrap();
        file.set_modified(modified).unwrap();
    }

    #[tokio::test]
    async fn stale_avatar_is_returned_and_replaced_in_the_background() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("octocat");
        let modified = std::time::SystemTime::now() - std::time::Duration::from_hours(25);
        cached_at(&path, modified);
        let (reply, gate) = std::sync::mpsc::channel();
        let service = Service::with_base(&serve_after(PNG, move || {
            gate.recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
        }));

        for owner in ["Octocat", "octocat"] {
            let cached = tokio::time::timeout(
                std::time::Duration::from_secs(2),
                service.get(dir.path().to_owned(), owner),
            )
            .await
            .unwrap();
            assert_eq!(cached, Ok(Some(path.clone())));
        }
        assert_eq!(std::fs::read(&path).unwrap(), b"GIF89a old");
        reply.send(()).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while std::fs::read(&path).unwrap() != PNG {
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
        assert!(std::fs::metadata(path).unwrap().modified().unwrap() > modified);
    }

    #[tokio::test]
    async fn stale_avatar_survives_a_failed_refresh_and_retry_delay() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("octocat");
        let modified = std::time::SystemTime::now() - std::time::Duration::from_hours(25);
        cached_at(&path, modified);
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        let service = Service::with_base(&serve_once(b"<html>not an avatar</html>"));

        assert_eq!(
            service.get(dir.path().to_owned(), "octocat").await,
            Ok(Some(path.clone()))
        );
        let failed_at = tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                if let Some(super::Attempt::Failed(at)) =
                    service.attempts.lock().unwrap().get("octocat")
                {
                    break *at;
                }
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();

        assert_eq!(
            service.get(dir.path().to_owned(), "Octocat").await,
            Ok(Some(path.clone()))
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"GIF89a old");
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            modified
        );
        assert!(matches!(
            service.attempts.lock().unwrap().get("octocat"),
            Some(super::Attempt::Failed(at)) if *at == failed_at
        ));
    }

    #[tokio::test]
    async fn a_fresh_avatar_does_not_start_a_fetch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("octocat");
        cached_at(&path, std::time::SystemTime::now());
        let service = Service::with_base(&unreachable());

        assert_eq!(
            service.get(dir.path().to_owned(), "octocat").await,
            Ok(Some(path))
        );
        assert_eq!(service.attempts.lock().unwrap().keys().next(), None);
    }

    #[test]
    fn unknown_and_future_avatar_ages_are_stale() {
        assert!(!super::is_fresh(None));
        let future = std::time::SystemTime::now() + std::time::Duration::from_hours(1);
        assert!(!super::is_fresh(Some(future)));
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
