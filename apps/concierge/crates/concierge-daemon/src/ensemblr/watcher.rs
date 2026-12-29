//! Noticing Ensemblr start, stop and restart (ADR 0124): an inotify watch
//! through `notify` on the control file's directory, with bounded retries
//! only while a trusted server is not answering. Before Ensemblr first runs the directory may not be there,
//! so the watch sits on its nearest ancestor that is, and moves down once
//! the directory appears, or back up when it goes. Until Release
//! Ensemblr's data directory is there, a second watch waits for it the same
//! way, so installing Ensemblr flips the link from not installed without a
//! restart.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use concierge_protocol::EnsemblrState;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher as _};
use tokio::sync::{mpsc, watch};
use tokio::time::sleep;

use crate::registry::Shared;

/// How long a burst of changes, a write and a rename, settles before the
/// file is read again.
const SETTLE: Duration = Duration::from_millis(100);

/// Reads the control file at `file` now and after each change to it, and
/// after `data_dir` appears when it isn't there yet, until `stopping`.
pub(super) async fn run(
    shared: Arc<Shared>,
    file: PathBuf,
    data_dir: Option<PathBuf>,
    mut stopping: watch::Receiver<bool>,
) {
    let (sender, mut changes) = mpsc::channel(1);
    let watched_file = watch_path(&file);
    let toward = watched_file.clone();
    let mut watching = start_watch(sender.clone(), move |path| concerns(path, &toward));
    let data_dir = data_dir
        .filter(|dir| Some(dir.as_path()) != file.parent())
        .map(|dir| watch_path(&dir));
    let mut installing = data_dir.as_ref().and_then(|dir| {
        let dir = dir.clone();
        start_watch(sender, move |path| dir.starts_with(path))
    });
    let mut link = shared.ensemblr.subscribe();
    let mut retry = FIRST_RETRY;
    loop {
        if let Some(watching) = &mut watching {
            watching.aim(&watched_file);
        }
        if let Some(dir) = &data_dir {
            installing = installing.filter(|_| !dir.is_dir());
            if let Some(installing) = &mut installing {
                installing.aim(dir);
            }
        }
        super::refresh(&shared).await;
        let reconnect = reconnects(&link.borrow_and_update().state);
        if !reconnect {
            retry = FIRST_RETRY;
        }
        tokio::select! {
            _ = link.changed() => {},
            () = sleep(retry), if reconnect => {
                retry = longer(retry);
            },
            _ = stopping.changed() => return,
            change = changes.recv() => {
                if change.is_none() {
                    return;
                }
                sleep(SETTLE).await;
                while changes.try_recv().is_ok() {}
            }
        }
    }
}

/// How long the watcher first waits before it asks an Ensemblr that doesn't
/// answer again.
const FIRST_RETRY: Duration = Duration::from_secs(1);

/// The wait after `wait`: twice as long, and never past 30 s.
fn longer(wait: Duration) -> Duration {
    (wait * 2).min(Duration::from_secs(30))
}

/// Whether `state` is read again on a timer: only an Ensemblr that doesn't
/// answer can come back without its control file changing.
fn reconnects(state: &EnsemblrState) -> bool {
    matches!(state, EnsemblrState::NotAnswering { .. })
}

/// A watcher that wakes `sender` for an event at a path `concerns` takes,
/// or `None` when the engine can't start: then the file is read before
/// each launch instead.
fn start_watch(
    sender: mpsc::Sender<()>,
    concerns: impl Fn(&Path) -> bool + Send + 'static,
) -> Option<Watching> {
    let watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        // The engine may have stopped; then nothing needs telling.
        if event.is_ok_and(|event| event.paths.iter().any(|path| concerns(path))) {
            let _coalesced_or_gone = sender.try_send(());
        }
    });
    match watcher {
        Ok(watcher) => Some(Watching {
            watcher,
            directory: None,
        }),
        Err(error) => {
            tracing::warn!(%error, "couldn't watch for Ensemblr; its control file is read before each launch instead");
            None
        }
    }
}

/// `file` through the canonical spelling of its nearest existing parent.
/// macOS reports `/private/var/...` for a watch registered as `/var/...`;
/// comparing both in the same spelling keeps those events from being lost.
/// The final component is never canonicalized, because the control file may
/// not exist yet and a link there must remain visible to the trust check.
fn watch_path(file: &Path) -> PathBuf {
    let directory = file.parent().unwrap_or(file);
    directory
        .ancestors()
        .find_map(|ancestor| {
            let canonical = ancestor.canonicalize().ok()?;
            let suffix = file.strip_prefix(ancestor).ok()?;
            Some(canonical.join(suffix))
        })
        .unwrap_or_else(|| file.to_owned())
}

/// The watcher and the directory it watches.
struct Watching {
    watcher: RecommendedWatcher,
    directory: Option<PathBuf>,
}

impl Watching {
    /// Watches the nearest directory of `file`'s that is there, if it isn't
    /// the one watched already.
    fn aim(&mut self, file: &Path) {
        let wanted = file
            .ancestors()
            .skip(1)
            .find(|directory| directory.is_dir());
        if wanted == self.directory.as_deref() {
            return;
        }
        if let Some(old) = self.directory.take() {
            // It may have gone, and its watch with it.
            let _gone = self.watcher.unwatch(&old);
        }
        let Some(wanted) = wanted else {
            return;
        };
        match self.watcher.watch(wanted, RecursiveMode::NonRecursive) {
            Ok(()) => self.directory = Some(wanted.to_owned()),
            Err(error) => {
                tracing::warn!(%error, directory = %wanted.display(), "couldn't watch for Ensemblr's control file");
            }
        }
    }
}

/// Whether a change at `path` can concern `file`: it is the file's
/// directory or in it, or a directory on the way to it.
fn concerns(path: &Path, file: &Path) -> bool {
    let directory = file.parent().unwrap_or(file);
    path.starts_with(directory) || directory.starts_with(path)
}

#[cfg(test)]
mod tests {
    use std::iter::successors;
    use std::path::Path;

    use concierge_protocol::EnsemblrState;

    use super::{FIRST_RETRY, concerns, longer, reconnects, watch_path};

    #[test]
    fn the_waits_between_asks_double_up_to_thirty_seconds() {
        let waits: Vec<u64> = successors(Some(FIRST_RETRY), |wait| Some(longer(*wait)))
            .take(7)
            .map(|wait| wait.as_secs())
            .collect();

        assert_eq!(waits, [1, 2, 4, 8, 16, 30, 30]);
    }

    #[test]
    fn only_an_ensemblr_that_does_not_answer_is_asked_again_on_a_timer() {
        let reason = || "gone".to_owned();
        for (state, again) in [
            (EnsemblrState::NotAnswering { reason: reason() }, true),
            (EnsemblrState::Untrusted { reason: reason() }, false),
            (EnsemblrState::NotRunning, false),
            (EnsemblrState::NotInstalled, false),
            (EnsemblrState::Running, false),
            (
                EnsemblrState::VersionMismatch {
                    ensemblr: "1.0.0".to_owned(),
                    concierge: "2.0.0".to_owned(),
                },
                false,
            ),
        ] {
            assert_eq!(reconnects(&state), again, "{state:?}");
        }
    }

    #[test]
    fn only_the_files_directory_and_the_way_to_it_concern_the_watch() {
        let file = Path::new("/run/user/1000/ensemblr/control.json");

        assert!(concerns(
            Path::new("/run/user/1000/ensemblr/control.json.x.tmp"),
            file
        ));
        assert!(concerns(Path::new("/run/user/1000/ensemblr"), file));
        assert!(!concerns(Path::new("/run/user/1000/pulse/native"), file));
    }

    #[test]
    fn the_watch_path_canonicalizes_an_existing_parent_not_the_control_file() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("not-here-yet").join("control.json");
        let watched = watch_path(&file);

        assert_eq!(
            watched.parent().and_then(Path::parent),
            directory.path().canonicalize().ok().as_deref()
        );
        assert!(watched.ends_with("not-here-yet/control.json"));
    }
}
