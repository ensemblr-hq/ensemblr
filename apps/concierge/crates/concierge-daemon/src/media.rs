//! The pictures in a Task's answers (ADR 0132). The UI never fetches
//! anything: it asks here what a reference in an answer shows as, and gets
//! a file it may read, a placeholder's reason, or a link card.
//!
//! - A local file shows only inside the Task's Folders, its Project's, its
//!   Scratch and its Outputs, read with links resolved ([`local`]).
//! - A web address is fetched only under *Load images from the web*, on by
//!   default and `https` only, with no stored cookies and no referrer, at
//!   most 10 MB of an image type, into the Task's cache ([`remote`]).
//! - *Load image* fetches one picture once, whatever the setting says.
//! - A tool call that read a picture shows the image its result returned,
//!   kept in the Task's cache, or else its file as a local one ([`reads`]).

mod cache;
mod cards;
mod local;
pub(crate) mod reads;
mod remote;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use concierge_core::{AccessLevel, TaskId};
use concierge_protocol::{
    BlockReason, Failure, Media, MediaProblem, MediaRequest, MediaSettings, Response,
};
use url::Url;

use self::remote::{Asked, Fetcher, Web};
use crate::registry::{Registry, Shared, internal, unknown_task};

/// The meta key of *Load images from the web*: `true` or `false`.
const LOAD_FROM_WEB_KEY: &str = "media_load_from_web";

/// *Load images from the web* when nothing is stored.
const DEFAULT_LOAD_FROM_WEB: bool = true;

/// The fetches running now, by Task and address, so a second request for
/// one gets [`Media::Pending`] rather than a second fetch.
#[derive(Debug, Default)]
pub(crate) struct Fetches {
    running: Mutex<HashSet<(TaskId, String)>>,
}

impl Fetches {
    /// Marks `url` of `task` as being fetched, or `None` when it already is.
    /// The mark goes when the [`Fetching`] drops.
    fn start(&self, task: TaskId, url: &str) -> Option<Fetching<'_>> {
        let key = (task, url.to_owned());
        let started = self
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.clone());
        // The lock is released by now: dropping a `Fetching` takes it.
        started.then(|| Fetching { fetches: self, key })
    }
}

/// One fetch of [`Fetches`], unmarked when it drops.
#[derive(Debug)]
struct Fetching<'a> {
    fetches: &'a Fetches,
    key: (TaskId, String),
}

impl Drop for Fetching<'_> {
    fn drop(&mut self) {
        self.fetches
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.key);
    }
}

/// Answers a [`MediaRequest`].
///
/// # Errors
///
/// A [`Failure`] for a Task the daemon doesn't know, or a store that can't
/// be read or written. What a reference can't show as is an answer, not a
/// failure.
pub(crate) async fn answer(
    registry: &Registry,
    request: MediaRequest,
) -> Result<Response, Failure> {
    let shared = &registry.shared;
    Ok(match request {
        MediaRequest::Settings => Response::MediaSettings {
            settings: settings(shared).await?,
        },
        MediaRequest::SetSettings(settings) => {
            shared
                .store
                .append_with_meta(
                    Vec::new(),
                    vec![(
                        LOAD_FROM_WEB_KEY.to_owned(),
                        settings.load_from_web.to_string(),
                    )],
                )
                .await
                .map_err(|error| internal(&error))?;
            Response::MediaSettings { settings }
        }
        MediaRequest::Resolve {
            task,
            reference,
            link,
        } => Response::Media {
            media: resolve(registry, task, &reference, link).await?,
        },
        MediaRequest::ReadImage { task, call, path } => {
            let (places, base) = places(registry, task).await?;
            let cache = registry.shared.layout.media_cache(task);
            Response::Media {
                media: reads::resolve(&cache, (&places, &base), &call, Path::new(&path)).await,
            }
        }
        MediaRequest::LoadOnce { task, url } => Response::Media {
            media: load_once(registry, task, &url).await?,
        },
    })
}

/// The settings as they are stored, or their defaults.
async fn settings(shared: &Shared) -> Result<MediaSettings, Failure> {
    let stored = shared
        .store
        .meta(LOAD_FROM_WEB_KEY)
        .await
        .map_err(|error| internal(&error))?;
    Ok(MediaSettings {
        load_from_web: stored.map_or(DEFAULT_LOAD_FROM_WEB, |value| value != "false"),
    })
}

/// What a reference reads as.
enum Reference {
    /// A web address.
    Web(Url),
    /// A path on this Machine.
    Path(PathBuf),
    /// Neither, such as a `data:` or `mailto:` address.
    Other,
}

impl Reference {
    fn of(reference: &str) -> Self {
        let reference = reference.trim();
        let Ok(url) = Url::parse(reference) else {
            return Self::Path(PathBuf::from(reference));
        };
        match url.scheme() {
            "http" | "https" => Self::Web(url),
            "file" => url.to_file_path().map_or(Self::Other, Self::Path),
            // A Windows drive letter parses as a scheme; this is no Windows.
            _ => Self::Other,
        }
    }
}

async fn resolve(
    registry: &Registry,
    task: TaskId,
    reference: &str,
    link: bool,
) -> Result<Media, Failure> {
    match Reference::of(reference) {
        Reference::Web(url) => {
            let asked = Asked::ByAnswer {
                load_from_web: settings(&registry.shared).await?.load_from_web,
                reaches_web: reaches_web(registry, task).await?,
            };
            Ok(remote::resolve(&web(registry, task), &url, link, asked).await)
        }
        _ if link => Ok(Media::Link),
        Reference::Path(path) => {
            let (places, base) = places(registry, task).await?;
            Ok(local::resolve(&places, &base, &path).await)
        }
        Reference::Other => Ok(Media::Blocked {
            name: reference.to_owned(),
            reason: BlockReason::Failed(MediaProblem::Missing),
        }),
    }
}

async fn load_once(registry: &Registry, task: TaskId, url: &str) -> Result<Media, Failure> {
    // A Task the daemon doesn't know is a failure, as for a resolve.
    places(registry, task).await?;
    Ok(match Reference::of(url) {
        Reference::Web(url) => {
            remote::resolve(&web(registry, task), &url, false, Asked::Once).await
        }
        _ => Media::Blocked {
            name: url.to_owned(),
            reason: BlockReason::Failed(MediaProblem::Missing),
        },
    })
}

fn web(registry: &Registry, task: TaskId) -> Web<'_> {
    Web {
        task,
        cache: registry.shared.layout.media_cache(task),
        fetcher: Fetcher::default(),
        hosts: cards::known_hosts(),
        fetches: &registry.shared.media,
    }
}

/// Whether `task`'s own sandbox reaches the web: Full access. Below it the
/// network is an allowlist, and a picture an answer names isn't fetched
/// for it unasked, or the fetch would carry what it wrote past its sandbox.
///
/// # Errors
///
/// A [`Failure`] for a Task the daemon doesn't know, or a store that can't
/// be read.
async fn reaches_web(registry: &Registry, task: TaskId) -> Result<bool, Failure> {
    let level = registry
        .shared
        .store
        .read(move |reader| {
            Ok(reader
                .task(task)?
                .map(|summary| summary.task.access().level()))
        })
        .await
        .map_err(|error| internal(&error))?
        .ok_or_else(|| unknown_task(task))?;
    Ok(level == AccessLevel::FullAccess)
}

/// The places `task` reaches and the directory its relative paths start
/// from.
///
/// # Errors
///
/// A [`Failure`] for a Task the daemon doesn't know, or a store that can't
/// be read.
async fn places(registry: &Registry, task: TaskId) -> Result<(local::Places, PathBuf), Failure> {
    let read = registry
        .shared
        .store
        .read(move |reader| {
            let Some(summary) = reader.task(task)? else {
                return Ok(None);
            };
            let project = match summary.task.project() {
                Some(project) => reader.project(project)?,
                None => None,
            };
            Ok(Some((summary.task, project)))
        })
        .await
        .map_err(|error| internal(&error))?;
    let Some((record, project)) = read else {
        return Err(unknown_task(task));
    };
    let layout = &registry.shared.layout;
    let mut directories: Vec<PathBuf> = record
        .folders(project.as_ref())
        .map(|folders| {
            folders
                .iter()
                .map(|folder| folder.path().to_owned())
                .collect()
        })
        .unwrap_or_default();
    directories.push(layout.scratch(task));
    let outputs = registry
        .outputs(task)
        .await?
        .into_iter()
        .map(|output| output.path)
        .collect();
    let places = local::Places {
        directories,
        outputs,
    };
    Ok((places, layout.working_directory(&record)))
}
