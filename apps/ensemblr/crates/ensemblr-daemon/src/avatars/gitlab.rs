//! GitLab's avatars (ADR 0246): a Project's own picture, else its
//! namespace's (a group's or a user's), and an owner's. A Project's and a
//! group's picture come through the signed-in `glab`, so a private one
//! shows too and the daemon never sees a token; a user's picture, and a
//! server too old for those endpoints, are fetched from `avatar_url`
//! without credentials. Pictures are kept under `<data>/cache/avatars/gitlab/`.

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
    /// The `glab api` path that returns the image to the signed-in reader.
    api: Option<String>,
    /// The `avatar_url` to fetch without credentials, when it is safe to.
    direct: Option<String>,
}

/// What the server said about a subject's picture.
#[derive(Debug, PartialEq, Eq)]
enum Lookup {
    /// It has one.
    Picture(Source),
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

/// The lookup for a group: its picture comes from `groups/:id/avatar`.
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
    let source = Source {
        api: Some(format!("groups/{}/avatar", encoded(path))),
        direct: direct_url(host, address),
    };
    Lookup::Picture(source)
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
        Some(direct) => Lookup::Picture(Source {
            api: None,
            direct: Some(direct),
        }),
        None => Lookup::Failed,
    }
}

/// The lookup for a Project: its own picture, else its namespace's.
///
/// # Parameters
/// - `host`: the GitLab host.
/// - `path`: the Project's path.
/// - `project`: the answer of `projects/:id`.
///
/// # Returns
/// The picture to fetch, or `Absent`.
fn from_project(host: &str, path: &str, project: &Value) -> Lookup {
    if let Some(address) = avatar_url(project) {
        return Lookup::Picture(Source {
            api: Some(format!("projects/{}/avatar", encoded(path))),
            direct: direct_url(host, address),
        });
    }
    let Some(namespace) = project.get("namespace").filter(|value| value.is_object()) else {
        return Lookup::Failed;
    };
    match (namespace["kind"].as_str(), namespace["full_path"].as_str()) {
        (Some("group"), Some(full_path)) if is_path(full_path) => {
            from_group(host, namespace, full_path)
        }
        (Some("group"), _) => Lookup::Failed,
        _ => from_user(host, namespace),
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

/// Fetches a picture from `source` into `saved`: through `glab` first, then
/// from `avatar_url` without credentials.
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
    let through_glab = match &source.api {
        Some(api) => image_through_glab(shared, host, api)
            .await
            .filter(|bytes| super::is_image(bytes)),
        None => None,
    };
    tokio::task::spawn_blocking(move || {
        let bytes = through_glab.or_else(|| source.direct.and_then(|url| download(&url).ok()))?;
        save(&bytes, &dir, &saved).ok()
    })
    .await
    .ok()
    .flatten()
    .is_some()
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
/// when the file is older than a day. A picture GitLab says doesn't exist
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
    // shortcut: GitLab avatars lack single-flight and retry backoff; share the GitHub fetch scheduler when concurrent or repeated failures need suppression.
    let lookup = match subject {
        Subject::Owner => lookup_owner(shared, host, path).await?,
        Subject::Project => lookup_project(shared, host, path).await?,
    };
    let path = match lookup {
        Lookup::Picture(source) => {
            let fetched = fetch_picture(shared, host, source, dir, saved.clone()).await;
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

    use super::{Lookup, Source, Subject, cache_key, direct_url, from_project, from_user, is_path};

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
    fn a_project_with_its_own_avatar_uses_it_through_glab() {
        let project = json!({
            "avatar_url": "https://gitlab.com/uploads/p.png",
            "namespace": {"kind": "group", "full_path": "g", "avatar_url": "https://gitlab.com/uploads/g.png"},
        });

        assert_eq!(
            from_project("gitlab.com", "g/p", &project),
            Lookup::Picture(Source {
                api: Some("projects/g%2Fp/avatar".to_owned()),
                direct: Some("https://gitlab.com/uploads/p.png".to_owned()),
            })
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
            Lookup::Picture(Source {
                api: Some("groups/g%2Fsub/avatar".to_owned()),
                direct: Some("https://gitlab.com/uploads/g.png".to_owned()),
            })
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
            Lookup::Picture(Source {
                api: None,
                direct: Some("https://secure.gravatar.com/a".to_owned()),
            })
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
