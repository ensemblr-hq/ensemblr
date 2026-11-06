//! A picture on the web an answer links to: fetched by the daemon alone,
//! under the user's setting, into the Task's cache. How it is fetched, and
//! which addresses are never reached, is `ensemblr-media`'s, shared with
//! Ensemblr's daemon.

use std::path::PathBuf;

use concierge_core::TaskId;
use concierge_protocol::{BlockReason, Media, MediaProblem};
pub(crate) use ensemblr_media::fetch::Fetcher;
use ensemblr_media::{Problem, cache};
use url::Url;

use super::Fetches;
use super::cards::{self, KnownHost};

/// How the daemon fetches. The `User-Agent` names no Machine and no Task.
pub(crate) const FETCHER: Fetcher = Fetcher::new("Concierge");

/// Who asked for a fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// An answer, under *Load images from the web*.
    ByAnswer {
        /// Whether the setting is on.
        load_from_web: bool,
        /// Whether the Task's own sandbox reaches the web: Full access.
        reaches_web: bool,
    },
    /// The user, with *Load image*: once, whatever the setting, `http`
    /// too.
    Once,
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
            ..
        } => Err(BlockReason::WebOff),
        Asked::ByAnswer {
            reaches_web: false, ..
        } => Err(BlockReason::OutsideReach),
        Asked::ByAnswer { .. } if url.scheme() != "https" => Err(BlockReason::NotHttps),
        Asked::ByAnswer { .. } | Asked::Once => Ok(()),
    }
}

/// What a fetch for one Task works with.
#[derive(Debug)]
pub(crate) struct Web<'a> {
    pub(crate) task: TaskId,
    /// The Task's cache.
    pub(crate) cache: PathBuf,
    pub(crate) fetcher: Fetcher,
    /// The hosts whose links show as cards.
    pub(crate) hosts: Vec<KnownHost>,
    pub(crate) fetches: &'a Fetches,
}

/// What `url` shows as, as `asked`: a card or a plain link for a `link`,
/// the cached picture otherwise.
pub(crate) async fn resolve(web: &Web<'_>, url: &Url, link: bool, asked: Asked) -> Media {
    if link {
        return cards::resolve(web, url, asked).await;
    }
    let name = host_of(url);
    if let Err(reason) = allowed(url, asked) {
        return Media::Blocked { name, reason };
    }
    picture(web, url, asked)
        .await
        .unwrap_or_else(|problem| Media::Blocked {
            name,
            reason: BlockReason::Failed(problem),
        })
}

/// The host a placeholder or a card names: `url`'s, without `www.`.
pub(crate) fn host_of(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

/// The picture at `url` from the Task's cache, fetched into it the first
/// time, or [`Media::Pending`] while another request fetches it.
///
/// # Errors
///
/// What went wrong with the fetch.
pub(crate) async fn picture(web: &Web<'_>, url: &Url, asked: Asked) -> Result<Media, MediaProblem> {
    let looked = (web.cache.clone(), url.as_str().to_owned());
    let cached = tokio::task::spawn_blocking(move || cache::picture(&looked.0, &looked.1))
        .await
        .ok()
        .flatten();
    if let Some(path) = cached {
        return Ok(Media::File { path });
    }
    let Some(_fetching) = web.fetches.start(web.task, url.as_str()) else {
        return Ok(Media::Pending);
    };
    let (fetcher, url, directory) = (web.fetcher, url.clone(), web.cache.clone());
    let https_only = asked != Asked::Once;
    tokio::task::spawn_blocking(move || fetcher.picture(&url, &directory, https_only))
        .await
        .map_err(|_| MediaProblem::Unreachable)?
        .map(|path| Media::File { path })
        .map_err(problem)
}

/// `problem` as the protocol says it.
pub(crate) const fn problem(problem: Problem) -> MediaProblem {
    match problem {
        Problem::Missing => MediaProblem::Missing,
        Problem::TooLarge => MediaProblem::TooLarge,
        Problem::NotAnImage => MediaProblem::NotAnImage,
        Problem::LocalAddress => MediaProblem::LocalAddress,
        Problem::Unreachable => MediaProblem::Unreachable,
    }
}
