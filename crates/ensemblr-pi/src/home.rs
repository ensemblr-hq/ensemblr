//! Noticing that Pi's sign-ins or models changed (ADR 0327), so a daemon can
//! list Pi's models again without a restart.
//!
//! Only the files' metadata is looked at, never what is in them: `auth.json`
//! holds the user's credentials.

use std::collections::BTreeMap;
use std::fs;
use std::future::{Future, pending};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher as _};
use tokio::sync::mpsc;
use tokio::time::sleep;

/// What Pi's models come from, in its home: the sign-ins, the user's own
/// providers, and the lists Pi fetched from providers that have no built-in
/// one, which it writes a moment after the sign-in.
const FILES: [&str; 3] = ["auth.json", "models.json", "models-store.json"];

/// What Pi writes into a file it needs and doesn't find, as it starts. A file
/// this short holds nothing, so it counts as missing and a listing that
/// creates it changes nothing.
const EMPTY: &str = "{}";

/// How long the files have to stay the same before they count as written, so
/// a sign-in and the list fetched for it make one listing.
const SETTLE: Duration = Duration::from_secs(1);

/// The longest the files have to stay the same. Pi writes none of them while
/// it lists its models; one that did would be listed at this pace instead of
/// without end.
const LONGEST_SETTLE: Duration = Duration::from_mins(10);

/// Which directory a path leads to: its device, its inode, and when it was
/// made where the file system says, since a directory made again can get the
/// inode of the one before.
type Place = (u64, u64, Option<SystemTime>);

/// Which version of a file is there, as far as its metadata says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    /// Its device and inode.
    place: (u64, u64),
    length: u64,
    /// When it was last written: seconds and nanoseconds.
    written: (i64, i64),
}

impl Stamp {
    /// The stamp of the file at `path`, a link followed. Returns `None` when
    /// there is none, or it holds no more than [`EMPTY`].
    fn of(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        (metadata.len() > EMPTY.len() as u64).then(|| Self {
            place: (metadata.dev(), metadata.ino()),
            length: metadata.len(),
            written: (metadata.mtime(), metadata.mtime_nsec()),
        })
    }
}

/// A watch on the files Pi's models come from.
///
/// It watches the directories they are in, and the ones their links lead to,
/// not recursively. A directory that isn't there yet is waited for in its
/// nearest ancestor that is. What changes only above those, such as a home
/// moved away whole, or a linked directory on the way that is pointed
/// elsewhere, is noticed with the next change inside them: watching every
/// ancestor would follow all that happens in the user's home.
#[derive(Debug)]
pub struct HomeWatch {
    files: Vec<PathBuf>,
    watcher: RecommendedWatcher,
    /// The directories watched. One made again at the same path needs a new
    /// watch.
    watched: BTreeMap<PathBuf, Place>,
    changes: mpsc::Receiver<()>,
    /// The files as the last listing found them.
    seen: Vec<Option<Stamp>>,
}

impl HomeWatch {
    /// Starts watching Pi's home `home` ([`Pi::sign_in_directory`]), which needn't
    /// be there yet. What changes from here on is noticed, so start it before
    /// the first listing. Returns the watch.
    ///
    /// # Errors
    ///
    /// When the system can't start a file watcher.
    ///
    /// [`Pi::sign_in_directory`]: crate::Pi::sign_in_directory
    pub fn start(home: &Path) -> notify::Result<Self> {
        let (sender, changes) = mpsc::channel(1);
        let watcher = notify::recommended_watcher(move |_: notify::Result<Event>| {
            let _told_already_or_gone = sender.try_send(());
        })?;
        let mut watch = Self {
            files: FILES.iter().map(|name| home.join(name)).collect(),
            watcher,
            watched: BTreeMap::new(),
            changes,
            seen: Vec::new(),
        };
        watch.aim();
        watch.seen = watch.stamps();
        Ok(watch)
    }

    /// Runs `list` after each change to the files, one at a time, and never
    /// returns. A change that lands while `list` runs is listed after it.
    pub async fn follow<F, Listing>(mut self, mut list: F)
    where
        F: FnMut() -> Listing,
        Listing: Future<Output = ()>,
    {
        let mut settle = SETTLE;
        loop {
            self.changed(settle).await;
            list().await;
            settle = if self.stamps() == self.seen {
                SETTLE
            } else {
                (settle * 2).min(LONGEST_SETTLE)
            };
        }
    }

    /// Waits until the files differ from the ones last seen and have stayed
    /// the same for `settle`, and takes them as seen.
    async fn changed(&mut self, settle: Duration) {
        loop {
            self.aim();
            let mut now = self.stamps();
            while now != self.seen {
                sleep(settle).await;
                let next = self.stamps();
                if next == now {
                    self.seen = now;
                    return;
                }
                now = next;
            }
            if self.changes.recv().await.is_none() {
                pending::<()>().await;
            }
        }
    }

    /// The files as they are now. Returns one stamp for each, in order.
    fn stamps(&self) -> Vec<Option<Stamp>> {
        self.files.iter().map(|file| Stamp::of(file)).collect()
    }

    /// Watches the directories the files are in now and lets go of the rest.
    /// It looks again after each change of its own, since a directory made
    /// before its watch started told nobody.
    fn aim(&mut self) {
        loop {
            let wanted = directories(&self.files);
            if wanted == self.watched {
                return;
            }
            let held = std::mem::take(&mut self.watched);
            for (directory, place) in &held {
                if wanted.get(directory) != Some(place) {
                    let _gone_with_its_watch = self.watcher.unwatch(directory);
                }
            }
            for (directory, place) in &wanted {
                if held.get(directory) == Some(place) {
                    continue;
                }
                if let Err(error) = self.watcher.watch(directory, RecursiveMode::NonRecursive) {
                    tracing::warn!(%error, directory = %directory.display(), "couldn't watch for Pi's sign-ins; its models are listed again when a daemon starts");
                }
            }
            self.watched = wanted;
        }
    }
}

/// The directories to watch for `files`, each with its place: the one every
/// file is in and the one its link leads to, or the nearest ancestor that is
/// there. They are canonical, which macOS needs to report
/// what happens in them.
fn directories(files: &[PathBuf]) -> BTreeMap<PathBuf, Place> {
    files
        .iter()
        .flat_map(|file| [Some(file.clone()), target(file)])
        .flatten()
        .filter_map(|file| {
            let directory = file
                .ancestors()
                .skip(1)
                .find(|directory| directory.is_dir())?
                .canonicalize()
                .ok()?;
            let metadata = fs::metadata(&directory).ok()?;
            let place = (metadata.dev(), metadata.ino(), metadata.created().ok());
            Some((directory, place))
        })
        .collect()
}

/// Where the link at `file` leads, whether or not anything is there yet.
/// Returns `None` when `file` is no link.
fn target(file: &Path) -> Option<PathBuf> {
    let link = fs::read_link(file).ok()?;
    file.canonicalize()
        .ok()
        .or_else(|| Some(file.parent()?.join(link)))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;
    use std::time::Duration;

    use tokio::sync::mpsc;
    use tokio::time::timeout;

    use super::{HomeWatch, SETTLE};

    /// The longest a test waits for a listing before it counts as hung.
    const PATIENCE: Duration = Duration::from_secs(60);

    /// A sign-in, longer than the empty file Pi starts with.
    const SIGN_IN: &str = r#"{"mistral":{"type":"api_key","key":"made-up"}}"#;

    /// Follows `home`, running `during` inside each listing. Returns where
    /// each listing is told of as it ends.
    fn follow(
        home: &Path,
        mut during: impl FnMut() + Send + 'static,
    ) -> mpsc::UnboundedReceiver<()> {
        let (listed, listings) = mpsc::unbounded_channel();
        let watch = HomeWatch::start(home).unwrap();
        tokio::spawn(watch.follow(move || {
            during();
            let _test_over = listed.send(());
            std::future::ready(())
        }));
        listings
    }

    /// Waits for the next of `listings`.
    async fn listing(listings: &mut mpsc::UnboundedReceiver<()>) {
        timeout(PATIENCE, listings.recv()).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn a_sign_in_is_noticed_in_a_home_that_was_not_there() {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path().join(".pi/agent");
        let mut listings = follow(&home, || {});

        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("auth.json"), SIGN_IN).unwrap();

        listing(&mut listings).await;
    }

    #[tokio::test]
    async fn a_sign_in_is_noticed_through_a_linked_auth_file() {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path().join("agent");
        let real = directory.path().join("elsewhere/auth.json");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(real.parent().unwrap()).unwrap();
        fs::write(&real, "{}").unwrap();
        symlink(&real, home.join("auth.json")).unwrap();
        let mut listings = follow(&home, || {});

        fs::write(&real, SIGN_IN).unwrap();

        listing(&mut listings).await;
    }

    #[tokio::test]
    async fn a_sign_in_is_noticed_in_a_home_made_again() {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path().join("agent");
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("auth.json"), SIGN_IN).unwrap();
        let mut listings = follow(&home, || {});

        fs::remove_dir_all(&home).unwrap();
        listing(&mut listings).await;
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("auth.json"), SIGN_IN).unwrap();

        listing(&mut listings).await;
    }

    #[tokio::test]
    async fn a_provider_in_models_json_is_noticed() {
        let directory = tempfile::tempdir().unwrap();
        let mut listings = follow(directory.path(), || {});

        fs::write(
            directory.path().join("models.json"),
            r#"{"providers":{"local":{}}}"#,
        )
        .unwrap();

        listing(&mut listings).await;
    }

    /// The watch is asked once, after it was told that something happened in
    /// the home, so an answer would be the listing that set off itself.
    #[tokio::test]
    async fn what_pi_writes_as_it_starts_sets_off_no_listing() {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path();
        let mut watch = HomeWatch::start(home).unwrap();

        fs::create_dir(home.join("auth.json.lock")).unwrap();
        fs::remove_dir(home.join("auth.json.lock")).unwrap();
        for name in ["auth.json", "models-store.json"] {
            fs::write(home.join(name), "{}").unwrap();
        }
        timeout(PATIENCE, async {
            while watch.changes.is_empty() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();

        assert_eq!(watch.stamps(), watch.seen);
        let noticed = timeout(Duration::ZERO, watch.changed(SETTLE)).await;
        assert!(noticed.is_err());
    }

    #[tokio::test]
    async fn a_sign_in_during_a_listing_is_listed_after_it() {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path().to_owned();
        let signing_in = home.join("auth.json");
        let mut listings = follow(&home, move || {
            if !signing_in.exists() {
                fs::write(&signing_in, SIGN_IN).unwrap();
            }
        });

        fs::write(home.join("models.json"), r#"{"providers":{"a":{}}}"#).unwrap();
        listing(&mut listings).await;

        listing(&mut listings).await;
    }
}
