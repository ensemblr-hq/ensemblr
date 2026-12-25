//! A picture of the web as a daemon asks for it: from the cache, or fetched
//! into it under a cap on how many fetches run at once.

use std::hash::Hash;
use std::path::{Path, PathBuf};

use tokio::sync::Semaphore;

use url::Url;

use crate::fetch::Fetcher;
use crate::running::Fetches;
use crate::{Problem, cache};

/// How many pictures a process fetches at once, across every chat. Each
/// holds a thread of Tokio's blocking pool, which the daemon's other work
/// shares, for as long as the fetch takes.
pub const MAX_FETCHES: usize = 8;

/// The fetches' permits. A static rather than a field: no test or second
/// daemon in one process needs a pool of its own.
static FETCHING: Semaphore = Semaphore::const_new(MAX_FETCHES);

/// How many fetches could start now, for tests of a daemon's own.
#[must_use]
pub fn available_permits() -> usize {
    FETCHING.available_permits()
}

/// The picture at `url` of `chat` from `directory`'s cache, or what `fetch`
/// brings into it. `Ok(None)` while another request fetches it already.
///
/// The in-flight mark and the permit go with the thread: a request that goes
/// away mid-fetch must neither start the same fetch again nor free a slot
/// the thread still holds.
///
/// # Errors
///
/// What `fetch` says went wrong, or [`Problem::Unreachable`] when its
/// thread didn't finish.
pub async fn picture<K, F>(
    fetches: &Fetches<K>,
    chat: K,
    directory: &Path,
    url: &str,
    fetch: F,
) -> Result<Option<PathBuf>, Problem>
where
    K: Eq + Hash + Clone + Send + 'static,
    F: FnOnce() -> Result<PathBuf, Problem> + Send + 'static,
{
    picture_under(&FETCHING, fetches, chat, directory, url, fetch).await
}

/// The picture at `url` of `chat`, as a daemon's own answer: `file` wraps a
/// path, `pending` stands for a fetch another request runs, `problem` maps
/// what went wrong onto the daemon's protocol. `https_only` is as
/// [`Fetcher::picture`] takes it.
///
/// # Errors
///
/// `problem` of what went wrong with the fetch.
#[expect(
    clippy::too_many_arguments,
    reason = "the daemon's whole mapping goes in one call, so its two wrappers stay one expression"
)]
pub async fn web<K, M, E>(
    running: &Fetches<K>,
    chat: K,
    fetcher: Fetcher,
    directory: &Path,
    url: &Url,
    https_only: bool,
    file: impl FnOnce(PathBuf) -> M,
    pending: M,
    problem: impl FnOnce(Problem) -> E,
) -> Result<M, E>
where
    K: Eq + Hash + Clone + Send + 'static,
{
    let (target, saved) = (url.clone(), directory.to_owned());
    picture(running, chat, directory, url.as_str(), move || {
        fetcher.picture(&target, &saved, https_only)
    })
    .await
    .map(|path| path.map_or(pending, file))
    .map_err(problem)
}

async fn picture_under<K, F>(
    permits: &'static Semaphore,
    fetches: &Fetches<K>,
    chat: K,
    directory: &Path,
    url: &str,
    fetch: F,
) -> Result<Option<PathBuf>, Problem>
where
    K: Eq + Hash + Clone + Send + 'static,
    F: FnOnce() -> Result<PathBuf, Problem> + Send + 'static,
{
    let looked = (directory.to_owned(), url.to_owned());
    let cached = tokio::task::spawn_blocking(move || cache::picture(&looked.0, &looked.1))
        .await
        .ok()
        .flatten();
    if cached.is_some() {
        return Ok(cached);
    }
    let Some(fetching) = fetches.start(chat, url) else {
        return Ok(None);
    };
    let permit = permits.acquire().await.map_err(|_| Problem::Unreachable)?;
    tokio::task::spawn_blocking(move || {
        let _held = (fetching, permit);
        fetch()
    })
    .await
    .map_err(|_| Problem::Unreachable)?
    .map(Some)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier, mpsc};
    use std::time::Duration;

    use super::*;

    const URL: &str = "https://a.test/x.png";

    /// Long enough that only a hang runs into it, however busy the machine.
    const PATIENCE: Duration = Duration::from_secs(60);

    fn leaked(permits: usize) -> &'static Semaphore {
        Box::leak(Box::new(Semaphore::new(permits)))
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn no_more_than_the_cap_fetch_at_once() {
        let (permits, running, peak) = (
            leaked(2),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
        );
        let fetches = Arc::new(Fetches::<u8>::default());
        let dir = tempfile::tempdir().unwrap();
        let mut tasks = Vec::new();
        for n in 0..6u8 {
            let (fetches, running, peak) = (fetches.clone(), running.clone(), peak.clone());
            let path = dir.path().to_owned();
            tasks.push(tokio::spawn(async move {
                let url = format!("https://a.test/{n}.png");
                picture_under(permits, &fetches, n, &path, &url, move || {
                    let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                    peak.fetch_max(now, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(40));
                    running.fetch_sub(1, Ordering::SeqCst);
                    Err(Problem::Missing)
                })
                .await
            }));
        }
        for task in tasks {
            assert_eq!(task.await.unwrap(), Err(Problem::Missing));
        }
        assert_eq!(peak.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_dropped_caller_keeps_the_mark_until_the_fetch_ends() {
        let permits = leaked(2);
        let fetches = Arc::new(Fetches::<u8>::default());
        let dir = tempfile::tempdir().unwrap();
        let (started_tx, started_rx) = mpsc::channel();
        let release = Arc::new(Barrier::new(2));
        let held = release.clone();
        let (f, path) = (fetches.clone(), dir.path().to_owned());
        let first = tokio::spawn(async move {
            picture_under(permits, &f, 1, &path, URL, move || {
                started_tx.send(()).unwrap();
                held.wait();
                Err(Problem::Missing)
            })
            .await
        });
        started_rx.recv_timeout(PATIENCE).unwrap();
        first.abort();
        let _ = first.await;
        let second = picture_under(permits, &fetches, 1, dir.path(), URL, || {
            Err(Problem::Unreachable)
        })
        .await;
        assert_eq!(
            second,
            Ok(None),
            "still pending while the first thread runs"
        );
        release.wait();
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while tokio::time::Instant::now() < deadline {
            if fetches.start(1, URL).is_some() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the mark never went");
    }
}
