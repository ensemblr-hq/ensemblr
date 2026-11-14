//! The pictures in a Session's answers (ADR 0132). The app never reads a
//! file or fetches an address itself: it asks here what a reference in an
//! answer shows as, and gets a file it may draw, or a placeholder's reason.
//!
//! - A local file shows only inside the Workspace's worktree, read with
//!   links and `..` resolved, and only a picture or a video by its name.
//! - A web address is fetched only under *Load images from the web*
//!   (`app.appearance.loadImagesFromWeb`, on by default) and `https` only,
//!   from public addresses only, each redirect checked, with no stored
//!   cookies and no referrer, at most 10 MB of an image type, into the
//!   Session's cache under the data directory.
//! - *Load image* fetches one picture once, whatever the setting says, over
//!   `http` too, still from public addresses only.
//! - A link alone on its line is never fetched: Ensemblr's preset draws no
//!   link cards.
//!
//! How a file is read and an address fetched is `ensemblr-media`'s, the
//! same code Concierge's daemon runs. Concierge's rule that a Task below
//! Full access gets no picture fetched unasked has no twin here: an
//! Ensemblr Session isn't sandboxed from the network, so a fetch carries
//! nothing past a boundary it could not already cross.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_media::fetch::Fetcher;
use ensemblr_media::local::{self, Places, Refused};
use ensemblr_media::{Problem, cache};
use ensemblr_protocol::{BlockReason, Failure, Media, MediaProblem, MediaRequest, Response};
use tokio::sync::Semaphore;
use url::Url;

use crate::shared::Shared;
use crate::workspaces;

/// How the daemon fetches. The `User-Agent` names no Machine and no
/// Session.
const FETCHER: Fetcher = Fetcher::new("Ensemblr");

/// How many pictures the daemon fetches at once, across every Session.
/// Each holds a thread of Tokio's blocking pool, which Linear, Infisical
/// and the store's work share, for as long as the fetch takes.
const MAX_FETCHES: usize = 8;

/// The fetches' permits. A static rather than a field of `Shared`: no
/// test or second daemon in one process needs a pool of its own.
static FETCHING: Semaphore = Semaphore::const_new(MAX_FETCHES);

/// The fetches running now, by Session and address.
pub(crate) type Fetches = ensemblr_media::running::Fetches<SessionId>;

/// Who asked for a fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// An answer, under *Load images from the web*.
    ByAnswer {
        /// Whether the setting is on.
        load_from_web: bool,
    },
    /// The user, with *Load image*: once, whatever the setting, `http`
    /// too.
    Once,
}

/// What one Session's answers reach.
#[derive(Debug)]
pub(crate) struct Reach<'a> {
    pub(crate) session: SessionId,
    /// Its Workspace's worktree: inside it a file shows, and relative
    /// paths start there.
    pub(crate) worktree: PathBuf,
    /// Where its fetched pictures are kept.
    pub(crate) cache: PathBuf,
    pub(crate) fetcher: Fetcher,
    pub(crate) fetches: &'a Fetches,
}

/// `Request::Media` → `Media`.
///
/// # Errors
///
/// A Session the daemon doesn't know, or whose Workspace isn't live. What
/// a reference can't show as is an answer, not a failure.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: MediaRequest,
) -> Result<Response, Failure> {
    let media = match request {
        MediaRequest::Resolve {
            session,
            reference,
            link,
        } => {
            let asked = Asked::ByAnswer {
                load_from_web: shared.state.user_config().media.load_images_from_web,
            };
            resolve(&reach(shared, session)?, &reference, link, asked).await
        }
        MediaRequest::LoadOnce { session, url } => {
            resolve(&reach(shared, session)?, &url, false, Asked::Once).await
        }
    };
    Ok(Response::Media { media })
}

/// The folder `session`'s pictures are cached in.
pub(crate) fn cache_of(shared: &Shared, session: SessionId) -> PathBuf {
    shared
        .config
        .places
        .data_dir
        .join("cache")
        .join("media")
        .join(session.to_string())
}

/// Removes the cached pictures of `sessions`, as their Workspace goes for
/// good, as Concierge removes a deleted Task's.
pub(crate) fn forget(shared: &Shared, sessions: impl IntoIterator<Item = SessionId>) {
    for session in sessions {
        match std::fs::remove_dir_all(cache_of(shared, session)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(%error, %session, "couldn't remove a Session's cached pictures");
            }
        }
    }
}

/// What `session`'s answers reach.
pub(crate) fn reach(shared: &Shared, session: SessionId) -> Result<Reach<'_>, Failure> {
    let workspace = shared
        .state
        .records()
        .workspaces
        .values()
        .find(|entry| entry.workspace.sessions.contains_key(&session))
        .map(|entry| entry.workspace.id)
        .ok_or(Failure::UnknownSession { session })?;
    Ok(Reach {
        session,
        worktree: workspaces::live_worktree(shared, workspace)?,
        cache: cache_of(shared, session),
        fetcher: FETCHER,
        fetches: &shared.media,
    })
}

/// What `reference` shows as in an answer `reach` covers, as `asked`.
pub(crate) async fn resolve(reach: &Reach<'_>, reference: &str, link: bool, asked: Asked) -> Media {
    let reference = reference.trim();
    match Url::parse(reference) {
        _ if link => Media::Link,
        Ok(url) if matches!(url.scheme(), "http" | "https") => web(reach, &url, asked).await,
        Ok(url) if url.scheme() == "file" => match url.to_file_path() {
            Ok(path) if asked != Asked::Once => file(reach, &path).await,
            _ => missing(reference),
        },
        // A Windows drive letter parses as a scheme; this is no Windows.
        Ok(_) => missing(reference),
        Err(_) if asked == Asked::Once => missing(reference),
        Err(_) => file(reach, Path::new(reference)).await,
    }
}

/// What a local `path` shows as.
pub(crate) async fn file(reach: &Reach<'_>, path: &Path) -> Media {
    let places = Places {
        directories: vec![reach.worktree.clone()],
        files: Vec::new(),
    };
    match local::resolve(&places, &reach.worktree, path).await {
        Ok(path) => Media::File { path },
        Err(refused) => Media::Blocked {
            name: local::name(path),
            reason: match refused {
                Refused::Missing => BlockReason::Failed(MediaProblem::Missing),
                Refused::NotAPicture => BlockReason::Failed(MediaProblem::NotAnImage),
                Refused::Outside => BlockReason::OutsideWorktree,
            },
        },
    }
}

/// What the picture at `url` shows as, as `asked`.
async fn web(reach: &Reach<'_>, url: &Url, asked: Asked) -> Media {
    let host = url.host_str().unwrap_or_default();
    let name = host.strip_prefix("www.").unwrap_or(host).to_owned();
    if let Err(reason) = allowed(url, asked) {
        return Media::Blocked { name, reason };
    }
    picture(reach, url, asked)
        .await
        .unwrap_or_else(|problem| Media::Blocked {
            name,
            reason: BlockReason::Failed(problem),
        })
}

/// Whether `url` may be fetched as `asked`.
///
/// # Errors
///
/// Why not, as the placeholder says it.
pub(crate) fn allowed(url: &Url, asked: Asked) -> Result<(), BlockReason> {
    match asked {
        Asked::ByAnswer {
            load_from_web: false,
        } => Err(BlockReason::WebOff),
        Asked::ByAnswer { .. } if url.scheme() != "https" => Err(BlockReason::NotHttps),
        Asked::ByAnswer { .. } | Asked::Once => Ok(()),
    }
}

/// The picture at `url` from the Session's cache, fetched into it the
/// first time, or [`Media::Pending`] while another request fetches it.
///
/// # Errors
///
/// What went wrong with the fetch.
pub(crate) async fn picture(
    reach: &Reach<'_>,
    url: &Url,
    asked: Asked,
) -> Result<Media, MediaProblem> {
    let looked = (reach.cache.clone(), url.as_str().to_owned());
    let cached = tokio::task::spawn_blocking(move || cache::picture(&looked.0, &looked.1))
        .await
        .ok()
        .flatten();
    if let Some(path) = cached {
        return Ok(Media::File { path });
    }
    let Some(fetching) = reach.fetches.start(reach.session, url.as_str()) else {
        return Ok(Media::Pending);
    };
    let permit = FETCHING
        .acquire()
        .await
        .map_err(|_| MediaProblem::Unreachable)?;
    let (fetcher, url, directory) = (reach.fetcher, url.clone(), reach.cache.clone());
    let https_only = asked != Asked::Once;
    // The mark and the permit go with the thread: a request that goes away
    // mid-fetch must neither start the same fetch again nor free a slot the
    // thread still holds.
    tokio::task::spawn_blocking(move || {
        let _held = (fetching, permit);
        fetcher.picture(&url, &directory, https_only)
    })
    .await
    .map_err(|_| MediaProblem::Unreachable)?
    .map(|path| Media::File { path })
    .map_err(problem)
}

/// The placeholder of a reference that is neither a path nor a web
/// address.
fn missing(reference: &str) -> Media {
    Media::Blocked {
        name: reference.to_owned(),
        reason: BlockReason::Failed(MediaProblem::Missing),
    }
}

/// `problem` as the protocol says it.
const fn problem(problem: Problem) -> MediaProblem {
    match problem {
        Problem::Missing => MediaProblem::Missing,
        Problem::TooLarge => MediaProblem::TooLarge,
        Problem::NotAnImage => MediaProblem::NotAnImage,
        Problem::LocalAddress => MediaProblem::LocalAddress,
        Problem::Unreachable => MediaProblem::Unreachable,
    }
}

#[cfg(test)]
mod tests;
