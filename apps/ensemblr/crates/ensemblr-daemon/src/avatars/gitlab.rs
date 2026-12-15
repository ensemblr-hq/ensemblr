//! GitLab's avatars (ADR 0246): a Project's own picture, else its
//! namespace's (a group's or a user's), and an owner's. Every picture is
//! fetched from its `avatar_url` without credentials first; a Project's or a
//! group's that yields no image (a private one) is then read through the
//! signed-in `glab`, so the daemon never sees a token. A user's picture is
//! public and only ever fetched without credentials. Pictures are kept under
//! `<data>/cache/avatars/gitlab/`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;
use sha2::{Digest, Sha256};

use ensemblr_protocol::settings::SettingsResponse;
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

use super::{BYTES_MAX, download, is_fresh, save};

/// The longest path asked about; GitLab's own limit on a full path is 255.
const PATH_MAX: usize = 255;

/// What a cached GitLab picture belongs to; part of its file's name, so a
/// Project `group/sub` and a subgroup `group/sub` keep different files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Subject {
    /// A group's or a user's own picture.
    Owner,
    /// A Project's picture, else its namespace's.
    Project,
}

impl Subject {
    /// The word the file name's hash starts with.
    ///
    /// # Returns
    /// `owner` or `project`.
    const fn word(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Project => "project",
        }
    }
}

/// Where one picture's bytes come from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Source {
    /// The `avatar_url` to fetch without credentials first, when it is safe
    /// to.
    direct: Option<String>,
    /// The `glab api` path that returns the image to the signed-in reader,
    /// tried when `direct` yields none.
    api: Option<String>,
}

/// What the server said about a subject's picture.
#[derive(Debug, PartialEq, Eq)]
enum Lookup {
    /// The sources to try in order; the first to yield an image is kept.
    Pictures(Vec<Source>),
    /// The server answered that neither it nor its namespace has one.
    Absent,
    /// The server couldn't be asked or gave no usable answer.
    Failed,
}

/// What reading one JSON endpoint gave.
enum Read {
    /// The endpoint's JSON.
    Found(Value),
    /// The server answered 404.
    Missing,
    /// Any other failure.
    Failed,
}

/// The cache file's name for a subject: the SHA-256 of its kind, host and
/// path.
///
/// # Parameters
/// - `subject`: what the picture belongs to.
/// - `host`: the GitLab host.
/// - `path`: the owner's or the Project's path.
///
/// # Returns
/// The name, in hex.
fn cache_key(subject: Subject, host: &str, path: &str) -> String {
    let text = format!("{}:{host}/{path}", subject.word());
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// Whether `path` is a GitLab owner's or Project's path that is safe in an
/// API path: namespace segments of letters, digits, `.`, `_` and `-`.
///
/// # Parameters
/// - `path`: the path asked about.
///
/// # Returns
/// Whether it is acceptable.
fn is_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= PATH_MAX
        && !path.starts_with(['-', '/'])
        && !path.ends_with('/')
        && !path.contains("//")
        && path
            .split('/')
            .all(|segment| !matches!(segment, "." | ".."))
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
}

/// `path` as one URL path segment, its slashes encoded.
///
/// # Parameters
/// - `path`: a validated path.
///
/// # Returns
/// The encoded text.
fn encoded(path: &str) -> String {
    url::form_urlencoded::byte_serialize(path.as_bytes()).collect()
}

/// `address` as a URL to fetch without credentials: absolute against
/// `host`, https and with no user information.
///
/// # Parameters
/// - `host`: the GitLab host, which resolves a relative address.
/// - `address`: the `avatar_url` the server gave.
///
/// # Returns
/// The URL, or `None` when it is unusable or unsafe.
fn direct_url(host: &str, address: &str) -> Option<String> {
    let base = url::Url::parse(&format!("https://{host}/")).ok()?;
    let url = base.join(address).ok()?;
    (url.scheme() == "https" && url.username().is_empty() && url.password().is_none())
        .then(|| url.to_string())
}

/// The non-empty `avatar_url` of a JSON object.
///
/// # Parameters
/// - `value`: a project, group, namespace or user.
///
/// # Returns
/// The address, or `None` when the object has no picture.
fn avatar_url(value: &Value) -> Option<&str> {
    value["avatar_url"].as_str().filter(|url| !url.is_empty())
}

/// The lookup for a group: its `avatar_url`, then `groups/:id/avatar`.
///
/// # Parameters
/// - `host`: the GitLab host.
/// - `group`: the group's JSON, or a Project's `namespace`.
/// - `path`: the group's full path.
///
/// # Returns
/// The group's picture, or `Absent` when it has none.
fn from_group(host: &str, group: &Value, path: &str) -> Lookup {
    let Some(address) = avatar_url(group) else {
        return Lookup::Absent;
    };
    Lookup::Pictures(vec![Source {
        direct: direct_url(host, address),
        api: Some(format!("groups/{}/avatar", encoded(path))),
    }])
}

/// The lookup for a user: public, so fetched without credentials.
///
/// # Parameters
/// - `host`: the GitLab host.
/// - `user`: the user's JSON, or a Project's user `namespace`.
///
/// # Returns
/// The user's picture, `Absent` without one, `Failed` when its address is
/// unusable.
fn from_user(host: &str, user: &Value) -> Lookup {
    let Some(address) = avatar_url(user) else {
        return Lookup::Absent;
    };
    match direct_url(host, address) {
        Some(direct) => Lookup::Pictures(vec![Source {
            direct: Some(direct),
            api: None,
        }]),
        None => Lookup::Failed,
    }
}

/// The sources a lookup offers.
///
/// # Parameters
/// - `lookup`: a namespace's lookup.
///
/// # Returns
/// Its sources; none for `Absent` and `Failed`.
fn sources_of(lookup: Lookup) -> Vec<Source> {
    match lookup {
        Lookup::Pictures(sources) => sources,
        Lookup::Absent | Lookup::Failed => Vec::new(),
    }
}

/// The lookup for a Project: its own picture, then its namespace's. A
/// Project that advertises a picture is never `Absent`, since its fetch may
/// fail where the namespace's has none.
///
/// # Parameters
/// - `host`: the GitLab host.
/// - `path`: the Project's path.
/// - `project`: the answer of `projects/:id`.
///
/// # Returns
/// The sources to try, `Absent` when neither the Project nor its namespace
/// has a picture, `Failed` when the answer is unusable or the Project
/// advertised a picture and nothing else is left to try.
fn from_project(host: &str, path: &str, project: &Value) -> Lookup {
    let own = avatar_url(project).map(|address| Source {
        direct: direct_url(host, address),
        api: Some(format!("projects/{}/avatar", encoded(path))),
    });
    let namespace = project
        .get("namespace")
        .filter(|value| value.is_object())
        .map(
            |namespace| match (namespace["kind"].as_str(), namespace["full_path"].as_str()) {
                (Some("group"), Some(full_path)) if is_path(full_path) => {
                    from_group(host, namespace, full_path)
                }
                (Some("group"), _) => Lookup::Failed,
                _ => from_user(host, namespace),
            },
        );
    match (own, namespace) {
        (None, None | Some(Lookup::Failed)) => Lookup::Failed,
        (None, Some(lookup)) => lookup,
        (Some(own), namespace) => {
            let sources: Vec<Source> = std::iter::once(own)
                .chain(namespace.map(sources_of).unwrap_or_default())
                .collect();
            Lookup::Pictures(sources)
        }
    }
}

/// Reads the JSON at `api` on `host` through `glab`.
///
/// # Parameters
/// - `shared`: the daemon's shared state.
/// - `host`: the GitLab host.
/// - `api`: the API path.
///
/// # Returns
/// What the server answered.
///
/// # Errors
///
/// Refuses a host that isn't a bare host name.
async fn read(shared: &Shared, host: &str, api: &str) -> Result<Read, Failure> {
    match crate::quick_start::gitlab_json::<Value>(shared, host, api).await {
        Ok(value) => Ok(Read::Found(value)),
        Err(Failure::GlabFailed {
            status: Some(404), ..
        }) => Ok(Read::Missing),
        Err(refused @ Failure::InvalidRequest { .. }) => Err(refused),
        Err(_) => Ok(Read::Failed),
    }
}

/// Asks the server about an owner: a group first, then a user.
///
/// # Parameters
/// - `shared`: the daemon's shared state.
/// - `host`: the GitLab host.
/// - `owner`: the owner's path.
///
/// # Returns
/// What the server said about the owner's picture.
///
/// # Errors
///
/// Refuses a bad host.
async fn lookup_owner(shared: &Shared, host: &str, owner: &str) -> Result<Lookup, Failure> {
    let name = encoded(owner);
    match read(shared, host, &format!("groups/{name}")).await? {
        Read::Found(group) => Ok(from_group(host, &group, owner)),
        Read::Failed => Ok(Lookup::Failed),
        Read::Missing => match read(shared, host, &format!("users?username={name}")).await? {
            Read::Found(users) => Ok(users
                .as_array()
                .and_then(|users| {
                    users
                        .iter()
                        .find(|user| user["username"].as_str() == Some(owner))
                })
                .map_or(Lookup::Absent, |user| from_user(host, user))),
            Read::Missing => Ok(Lookup::Absent),
            Read::Failed => Ok(Lookup::Failed),
        },
    }
}

/// Asks the server about a Project.
///
/// # Parameters
/// - `shared`: the daemon's shared state.
/// - `host`: the GitLab host.
/// - `path`: the Project's path.
///
/// # Returns
/// What the server said about the Project's picture; a Project it can't
/// read is `Failed`, so a kept picture stays.
///
/// # Errors
///
/// Refuses a bad host.
async fn lookup_project(shared: &Shared, host: &str, path: &str) -> Result<Lookup, Failure> {
    match read(shared, host, &format!("projects/{}", encoded(path))).await? {
        Read::Found(project) => Ok(from_project(host, path, &project)),
        Read::Missing | Read::Failed => Ok(Lookup::Failed),
    }
}

/// The image `glab api` returns for `api`, signed in as the user.
///
/// # Parameters
/// - `shared`: the daemon's shared state.
/// - `host`: the GitLab host.
/// - `api`: the API path of the image endpoint.
///
/// # Returns
/// The bytes, or `None` when the call fails or answers anything else than an
/// image of a kept size.
async fn image_through_glab(shared: &Shared, host: &str, api: &str) -> Option<Vec<u8>> {
    let answer = crate::glab::api(&shared.config, host, "GET", api, &[], None)
        .await
        .ok()?;
    let fits = u64::try_from(answer.body.len()).is_ok_and(|len| len <= BYTES_MAX);
    (answer.ok() && fits).then_some(answer.body)
}

/// The first image from `direct`, fetched without credentials, else from
/// `signed_in`, which is only awaited when `direct` yields none.
///
/// # Parameters
/// - `direct`: the `avatar_url` to fetch without credentials, if usable.
/// - `signed_in`: reads the image through `glab`.
///
/// # Returns
/// The image's bytes, or `None` when neither source gave an image.
async fn first_image(
    direct: Option<String>,
    signed_in: impl AsyncFnOnce() -> Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    let public = tokio::task::spawn_blocking(move || {
        direct
            .and_then(|url| download(&url).ok())
            .filter(|bytes| super::is_image(bytes))
    })
    .await
    .ok()
    .flatten();
    match public {
        Some(bytes) => Some(bytes),
        None => signed_in().await.filter(|bytes| super::is_image(bytes)),
    }
}

/// Fetches a picture from `source` into `saved`: from `avatar_url` without
/// credentials first, then through `glab`.
///
/// # Parameters
/// - `shared`: the daemon's shared state.
/// - `host`: the GitLab host.
/// - `source`: where the bytes come from.
/// - `dir`: the cache folder.
/// - `saved`: the cache file.
///
/// # Returns
/// Whether a picture was saved.
async fn fetch_picture(
    shared: &Shared,
    host: &str,
    source: Source,
    dir: PathBuf,
    saved: PathBuf,
) -> bool {
    let api = source.api;
    let signed_in = async || match &api {
        Some(api) => image_through_glab(shared, host, api).await,
        None => None,
    };
    let Some(bytes) = first_image(source.direct, signed_in).await else {
        return false;
    };
    tokio::task::spawn_blocking(move || save(&bytes, &dir, &saved).is_ok())
        .await
        .unwrap_or(false)
}

/// Removes `path` if it exists.
///
/// # Parameters
/// - `path`: the cached file.
fn forget(path: &Path) {
    if let Err(error) = std::fs::remove_file(path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::debug!(%error, "couldn't remove a stale avatar");
    }
}

/// The cached picture of `subject` at `path` on `host`, asking GitLab only
/// when the file is older than a day. A kept file is refreshed from the
/// subject's own source only: when that fails the file stays untouched,
/// and the namespace's picture is tried only when no file is kept. A picture GitLab says doesn't exist
/// removes the stale file; a failed request or fetch keeps it.
///
/// # Parameters
/// - `shared`: the daemon's shared state.
/// - `host`: the GitLab host.
/// - `subject`: owner or Project.
/// - `path`: the owner's or the Project's path.
///
/// # Returns
/// `GhAvatar` with the file, or `None`.
///
/// # Errors
///
/// Refuses a bad path or host.
pub(super) async fn picture_of(
    shared: &Arc<Shared>,
    host: &str,
    subject: Subject,
    path: &str,
) -> Result<Response, Failure> {
    if !crate::quick_start::is_bare_host(host) {
        return Err(Failure::InvalidRequest {
            field: "host".to_owned(),
        });
    }
    if !is_path(path) {
        return Err(Failure::InvalidRequest {
            field: "path".to_owned(),
        });
    }
    let dir = shared.config.places.data_dir.join("cache/avatars/gitlab");
    let saved = dir.join(cache_key(subject, host, path));
    let modified = saved.metadata().and_then(|meta| meta.modified()).ok();
    let kept = saved.is_file().then(|| saved.clone());
    if is_fresh(modified) {
        return Ok(answer(kept));
    }
    // shortcut: GitLab avatars lack single-flight, retry backoff and a negative cache (a subject with no picture asks GitLab again on every recheck); share the GitHub fetch scheduler and remember an Absent answer when concurrent or repeated requests need suppression.
    let lookup = match subject {
        Subject::Owner => lookup_owner(shared, host, path).await?,
        Subject::Project => lookup_project(shared, host, path).await?,
    };
    let path = match lookup {
        Lookup::Pictures(sources) => {
            let tried = if kept.is_some() { 1 } else { sources.len() };
            let mut fetched = false;
            for source in sources.into_iter().take(tried) {
                if fetch_picture(shared, host, source, dir.clone(), saved.clone()).await {
                    fetched = true;
                    break;
                }
            }
            if fetched { Some(saved) } else { kept }
        }
        Lookup::Absent => {
            forget(&saved);
            None
        }
        Lookup::Failed => kept,
    };
    Ok(answer(path))
}

/// The response for a picture's file.
///
/// # Parameters
/// - `path`: the file, if there is one.
///
/// # Returns
/// `GhAvatar`, which every avatar request answers with.
fn answer(path: Option<PathBuf>) -> Response {
    Response::Settings(SettingsResponse::GhAvatar { path })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::{
        Lookup, Source, Subject, cache_key, direct_url, first_image, from_project, from_user,
        is_path,
    };

    /// The smallest start of a PNG `is_image` takes.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    /// Serves `body` once on a local port; its URL.
    fn serve_once(body: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.png", listener.local_addr().unwrap());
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
        url
    }

    #[tokio::test]
    async fn a_public_picture_is_taken_without_asking_glab() {
        let called = AtomicBool::new(false);
        let signed_in = async || {
            called.store(true, Ordering::SeqCst);
            Some(b"GIF89a signed in".to_vec())
        };

        let bytes = first_image(Some(serve_once(PNG)), signed_in).await;

        assert_eq!(bytes.as_deref(), Some(PNG));
        assert!(!called.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn a_picture_that_is_not_public_is_read_through_glab() {
        let unreachable = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.png", unreachable.local_addr().unwrap());
        drop(unreachable);
        let page = serve_once(b"<html>sign in</html>");

        for direct in [Some(url), Some(page), None] {
            let signed_in = async || Some(b"GIF89a signed in".to_vec());

            let bytes = first_image(direct, signed_in).await;

            assert_eq!(bytes.as_deref(), Some(b"GIF89a signed in".as_slice()));
        }
    }

    #[tokio::test]
    async fn bytes_that_are_not_an_image_from_glab_are_refused() {
        let signed_in = async || Some(b"<html>sign in</html>".to_vec());

        assert_eq!(first_image(None, signed_in).await, None);
    }

    #[test]
    fn a_project_and_a_subgroup_with_one_path_keep_different_files() {
        let project = cache_key(Subject::Project, "gitlab.com", "group/sub");
        let owner = cache_key(Subject::Owner, "gitlab.com", "group/sub");

        assert_ne!(project, owner);
        assert_eq!(project.len(), 64);
        assert_ne!(
            project,
            cache_key(Subject::Project, "gitlab.example", "group/sub")
        );
    }

    #[test]
    fn only_plain_paths_reach_the_api() {
        for path in ["ann", "group/sub/project", "a.b_c-d"] {
            assert!(is_path(path), "{path}");
        }
        for path in ["", "-x", "/a", "a/", "a//b", "a b", "a?b", "a%2Fb", "../x"] {
            assert!(!is_path(path), "{path}");
        }
    }

    #[test]
    fn an_address_is_fetched_only_over_https_without_user_information() {
        assert_eq!(
            direct_url("gitlab.com", "/uploads/-/avatar.png").as_deref(),
            Some("https://gitlab.com/uploads/-/avatar.png")
        );
        assert_eq!(
            direct_url("gitlab.com", "https://secure.gravatar.com/avatar/x").as_deref(),
            Some("https://secure.gravatar.com/avatar/x")
        );
        assert_eq!(direct_url("gitlab.com", "http://gitlab.com/a.png"), None);
        assert_eq!(
            direct_url("gitlab.com", "https://u:p@gitlab.com/a.png"),
            None
        );
    }

    #[test]
    fn a_project_with_its_own_avatar_tries_it_then_its_groups() {
        let project = json!({
            "avatar_url": "https://gitlab.com/uploads/p.png",
            "namespace": {"kind": "group", "full_path": "g", "avatar_url": "https://gitlab.com/uploads/g.png"},
        });

        assert_eq!(
            from_project("gitlab.com", "g/p", &project),
            Lookup::Pictures(vec![
                Source {
                    direct: Some("https://gitlab.com/uploads/p.png".to_owned()),
                    api: Some("projects/g%2Fp/avatar".to_owned()),
                },
                Source {
                    direct: Some("https://gitlab.com/uploads/g.png".to_owned()),
                    api: Some("groups/g/avatar".to_owned()),
                },
            ])
        );
    }

    #[test]
    fn a_project_without_one_falls_back_to_its_group() {
        let project = json!({
            "avatar_url": null,
            "namespace": {"kind": "group", "full_path": "g/sub", "avatar_url": "/uploads/g.png"},
        });

        assert_eq!(
            from_project("gitlab.com", "g/sub/p", &project),
            Lookup::Pictures(vec![Source {
                direct: Some("https://gitlab.com/uploads/g.png".to_owned()),
                api: Some("groups/g%2Fsub/avatar".to_owned()),
            }])
        );
    }

    #[test]
    fn a_project_without_one_falls_back_to_its_user_without_credentials() {
        let project = json!({
            "avatar_url": null,
            "namespace": {"kind": "user", "full_path": "ann", "avatar_url": "https://secure.gravatar.com/a"},
        });

        assert_eq!(
            from_project("gitlab.com", "ann/p", &project),
            Lookup::Pictures(vec![Source {
                direct: Some("https://secure.gravatar.com/a".to_owned()),
                api: None,
            }])
        );
    }

    #[test]
    fn a_project_answer_without_a_namespace_is_no_answer() {
        assert_eq!(
            from_project("gitlab.com", "g/p", &json!({"message": "404 Not Found"})),
            Lookup::Failed
        );
    }

    #[test]
    fn a_project_with_a_picture_and_a_namespace_without_one_is_never_absent() {
        let project = json!({
            "avatar_url": "/uploads/p.png",
            "namespace": {"kind": "group", "full_path": "g", "avatar_url": null},
        });

        assert_eq!(
            from_project("gitlab.com", "g/p", &project),
            Lookup::Pictures(vec![Source {
                direct: Some("https://gitlab.com/uploads/p.png".to_owned()),
                api: Some("projects/g%2Fp/avatar".to_owned()),
            }])
        );
    }

    #[test]
    fn a_project_and_a_namespace_without_pictures_have_none() {
        let project = json!({
            "avatar_url": null,
            "namespace": {"kind": "group", "full_path": "g", "avatar_url": null},
        });

        assert_eq!(from_project("gitlab.com", "g/p", &project), Lookup::Absent);
        assert_eq!(
            from_user("gitlab.com", &json!({"avatar_url": ""})),
            Lookup::Absent
        );
    }
}
