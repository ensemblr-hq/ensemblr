//! Watched Folders: inotify through `notify`, and a trailing debounce so a
//! burst of changes starts one Run (ADR 0021).
//!
//! Each watched Folder has a watcher of its own: macOS gives a watcher one
//! stream, which restarts to watch one more path and reports nothing written
//! meanwhile (ADR 0274). A change counts for each Automation
//! whose Folder holds the changed path, once it has been quiet for
//! [`QUIET`], or after [`FORCE`] of changes that never stop. Reads don't
//! count, and neither does anything the daemon or `claude` writes itself:
//! the history database, Project directories, every Run's Scratch, Claude
//! Code's own directory and Concierge's config. A Run would otherwise start
//! itself again.
//!
//! Watching a Folder recursively walks it and takes an inotify watch per
//! directory, which can take long on a big tree. So it happens on a thread
//! of its own, which alone touches the watchers and does what it is asked
//! in order, and the engine hears the outcome as a [`Setup`]. A Folder
//! that fails is tried again with a growing wait, and what the failed
//! attempt managed to watch is dropped, so a Folder shown as not watched
//! never fires. One removed or moved away is tried again the same way.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc as std_mpsc;
use std::time::Duration;

use concierge_core::AutomationId;
use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::layout::Layout;

/// How long a watched Folder has to be quiet before its Automation fires.
pub(super) const QUIET: Duration = Duration::from_secs(2);

/// The longest a stream of changes holds a Run back.
pub(super) const FORCE: Duration = Duration::from_secs(30);

/// The longest wait between two attempts to watch a Folder.
const LONGEST_BACKOFF: Duration = Duration::from_secs(600);

/// What the watcher's thread sends the engine.
pub(super) type Change = notify::Result<Event>;

/// What a blocking attempt to watch a Folder came to.
#[derive(Debug)]
pub(super) struct Setup {
    folder: PathBuf,
    outcome: Result<(), String>,
}

impl Setup {
    /// The Folder the attempt was for.
    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }
}

/// Changes waiting to settle, per Automation.
#[derive(Debug, Default)]
pub(super) struct Debounce {
    pending: HashMap<AutomationId, Burst>,
}

#[derive(Debug, Clone, Copy)]
struct Burst {
    first: Instant,
    last: Instant,
}

impl Burst {
    fn deadline(self) -> Instant {
        (self.last + QUIET).min(self.first + FORCE)
    }
}

impl Debounce {
    /// Notes a change for `automation` at `now`.
    pub(super) fn touch(&mut self, automation: AutomationId, now: Instant) {
        self.pending
            .entry(automation)
            .and_modify(|burst| burst.last = now)
            .or_insert(Burst {
                first: now,
                last: now,
            });
    }

    /// When the next Automation settles, if any is waiting.
    pub(super) fn next_deadline(&self) -> Option<Instant> {
        self.pending.values().map(|burst| burst.deadline()).min()
    }

    /// Takes every Automation that has settled by `now`.
    pub(super) fn settled(&mut self, now: Instant) -> Vec<AutomationId> {
        let settled: Vec<AutomationId> = self
            .pending
            .iter()
            .filter(|(_, burst)| burst.deadline() <= now)
            .map(|(automation, _)| *automation)
            .collect();
        for automation in &settled {
            self.pending.remove(automation);
        }
        settled
    }

    /// Forgets every Automation that isn't in `kept`.
    pub(super) fn retain(&mut self, kept: &HashSet<AutomationId>) {
        self.pending
            .retain(|automation, _| kept.contains(automation));
    }
}

/// Where a Folder stands.
#[derive(Debug)]
enum Folder {
    /// A blocking thread is setting up the watch. `attempts` counts the
    /// failures before this try.
    SettingUp {
        attempts: u32,
    },
    Watched,
    /// The last try failed, for this reason. The next one is due at
    /// `retry_at`.
    Failed {
        problem: String,
        attempts: u32,
        retry_at: Instant,
    },
}

/// What the watcher's own thread is asked to do.
#[derive(Debug)]
enum Op {
    Watch(PathBuf),
    Unwatch(PathBuf),
}

/// The watched Folders and what waits on them.
pub(super) struct Watching {
    /// Asks the thread that owns the watchers.
    watcher: Result<std_mpsc::Sender<Op>, String>,
    folders: HashMap<PathBuf, Folder>,
    /// The Folder each Automation watches.
    automations: HashMap<AutomationId, PathBuf>,
    /// Whose own files don't count as a change.
    layout: Layout,
    pub(super) debounce: Debounce,
}

impl Watching {
    /// A watcher that sends its changes to `changes` and the outcome of
    /// setting a Folder up to `setups`, and ignores the files `layout` says
    /// are the daemon's or Claude Code's own. If the thread that watches can't
    /// start, every watched Folder gets a problem saying so.
    pub(super) fn new(
        changes: mpsc::UnboundedSender<Change>,
        setups: mpsc::UnboundedSender<Setup>,
        layout: Layout,
    ) -> Self {
        let couldnt = |error: &dyn std::fmt::Display| {
            format!("Concierge couldn't start watching Folders: {error}.")
        };
        let watcher = spawn_worker(changes, setups).map_err(|error| couldnt(&error));
        if let Err(problem) = &watcher {
            tracing::warn!(%problem, "watched Folders won't fire");
        }
        Self {
            watcher,
            folders: HashMap::new(),
            automations: HashMap::new(),
            layout,
            debounce: Debounce::default(),
        }
    }

    /// Watches exactly the Folders in `wanted`, one per Automation. Answers
    /// the Folders still being set up, whose outcome comes as a [`Setup`].
    /// Call it inside a tokio runtime.
    pub(super) fn set(&mut self, wanted: HashMap<AutomationId, PathBuf>) -> HashSet<PathBuf> {
        let folders: HashSet<PathBuf> = wanted.values().cloned().collect();
        let gone: Vec<PathBuf> = self
            .folders
            .keys()
            .filter(|folder| !folders.contains(*folder))
            .cloned()
            .collect();
        for folder in gone {
            if let Some(Folder::Watched) = self.folders.remove(&folder) {
                self.stop(&folder);
            }
            // One still being set up is stopped when its outcome arrives.
        }
        for folder in &folders {
            if !self.folders.contains_key(folder) {
                self.start(folder.clone(), 0);
            }
        }
        // A change counts for the Folder it was made in: an Automation that
        // now watches another Folder drops the changes it was waiting on.
        let kept: HashSet<AutomationId> = wanted
            .iter()
            .filter(|(automation, folder)| self.automations.get(*automation) == Some(*folder))
            .map(|(automation, _)| *automation)
            .collect();
        self.debounce.retain(&kept);
        self.automations = wanted;
        self.settling()
    }

    /// The Folders a blocking thread is setting up.
    pub(super) fn settling(&self) -> HashSet<PathBuf> {
        self.folders
            .iter()
            .filter(|(_, state)| matches!(state, Folder::SettingUp { .. }))
            .map(|(folder, _)| folder.clone())
            .collect()
    }

    /// Takes in the outcome of an attempt. Answers whether it changed what
    /// is known of a Folder.
    pub(super) fn finished(&mut self, setup: Setup, now: Instant, base: Duration) -> bool {
        let Setup { folder, outcome } = setup;
        let Some(state) = self.folders.get_mut(&folder) else {
            // Dropped while it was being set up.
            if outcome.is_ok() {
                self.stop(&folder);
            }
            return false;
        };
        let Folder::SettingUp { attempts } = *state else {
            return false;
        };
        *state = match outcome {
            Ok(()) => Folder::Watched,
            Err(problem) => Folder::Failed {
                problem,
                attempts,
                retry_at: now + backoff(base, attempts),
            },
        };
        true
    }

    /// Starts another attempt for every Folder that failed and whose wait
    /// is over, such as one that wasn't there. Answers whether any started.
    pub(super) fn retry(&mut self, now: Instant) -> bool {
        let due: Vec<(PathBuf, u32)> = self
            .folders
            .iter()
            .filter_map(|(folder, state)| match state {
                Folder::Failed {
                    attempts, retry_at, ..
                } if *retry_at <= now => Some((folder.clone(), attempts.saturating_add(1))),
                _ => None,
            })
            .collect();
        let started = !due.is_empty();
        for (folder, attempts) in due {
            self.start(folder, attempts);
        }
        started
    }

    /// Why `automation`'s Folder isn't watched, or `None` when it is.
    pub(super) fn problem(&self, automation: AutomationId) -> Option<String> {
        let folder = self.automations.get(&automation)?;
        match &self.watcher {
            Err(problem) => Some(problem.clone()),
            Ok(_) => match self.folders.get(folder)? {
                Folder::Watched => None,
                Folder::SettingUp { .. } => {
                    Some("Concierge is still setting up the watch on this Folder.".to_owned())
                }
                Folder::Failed { problem, .. } => Some(problem.clone()),
            },
        }
    }

    /// Notes `change` at `now` for every Automation whose watched Folder it
    /// touched and that `busy` doesn't rule out. Answers whether any took
    /// it.
    pub(super) fn observe(
        &mut self,
        change: Change,
        now: Instant,
        mut busy: impl FnMut(AutomationId) -> bool,
    ) -> bool {
        let event = match change {
            Ok(event) => event,
            Err(error) => {
                tracing::warn!(%error, "a watched Folder reported an error");
                return false;
            }
        };
        if matches!(event.kind, EventKind::Access(_)) {
            return false;
        }
        let touched: Vec<AutomationId> = self
            .automations
            .iter()
            .filter(|(automation, folder)| {
                // A Folder that isn't (or isn't fully) watched never fires,
                // whatever its failed attempt left behind.
                matches!(self.folders.get(*folder), Some(Folder::Watched))
                    && event
                        .paths
                        .iter()
                        .any(|path| path.starts_with(folder) && !self.layout.is_own(path))
                    && !busy(**automation)
            })
            .map(|(automation, _)| *automation)
            .collect();
        for automation in &touched {
            self.debounce.touch(*automation, now);
        }
        !touched.is_empty()
    }

    /// Notes every watched Folder that `change` says was removed or moved
    /// away: the watch went with it (ADR 0021). One still there, such as a
    /// directory put in its place, is watched again at once; one that isn't
    /// shows as not there and waits for the next retry. Answers whether any
    /// was.
    pub(super) fn lost(&mut self, change: &Change, now: Instant) -> bool {
        let Ok(event) = change else {
            return false;
        };
        if !matches!(
            event.kind,
            EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
        ) {
            return false;
        }
        let lost: Vec<PathBuf> = event
            .paths
            .iter()
            .filter(|path| matches!(self.folders.get(*path), Some(Folder::Watched)))
            .cloned()
            .collect();
        if lost.is_empty() {
            return false;
        }
        // Changes waiting to settle in a Folder that went away fire nothing,
        // such as the removals of its files on the way out (ADR 0021).
        let kept: HashSet<AutomationId> = self
            .automations
            .iter()
            .filter(|(_, folder)| !lost.contains(*folder))
            .map(|(automation, _)| *automation)
            .collect();
        self.debounce.retain(&kept);
        for folder in &lost {
            tracing::info!(folder = %folder.display(), "a watched Folder was removed or moved");
            self.folders.insert(
                folder.clone(),
                Folder::Failed {
                    problem: format!("The watched Folder {} isn't there.", folder.display()),
                    attempts: 0,
                    retry_at: now,
                },
            );
            // What is left of the old watch would report the moved
            // directory's changes under this path.
            self.stop(folder);
            if folder.is_dir() {
                self.start(folder.clone(), 0);
            }
        }
        true
    }

    /// Sets `folder` up on the watcher's thread. `attempts` failures came
    /// before.
    fn start(&mut self, folder: PathBuf, attempts: u32) {
        let problem = match &self.watcher {
            Ok(ops) if ops.send(Op::Watch(folder.clone())).is_ok() => {
                self.folders.insert(folder, Folder::SettingUp { attempts });
                return;
            }
            Ok(_) => "Concierge stopped watching Folders. Restart Concierge to watch them again."
                .to_owned(),
            // The watcher never started: every Folder shows that.
            Err(_) => String::new(),
        };
        self.folders.insert(
            folder,
            Folder::Failed {
                problem,
                attempts,
                retry_at: Instant::now() + LONGEST_BACKOFF,
            },
        );
    }

    /// Stops watching `folder`.
    fn stop(&mut self, folder: &Path) {
        if let Ok(ops) = &self.watcher {
            // A thread that is gone watches nothing.
            let _gone = ops.send(Op::Unwatch(folder.to_owned()));
        }
    }
}

/// Starts the thread that alone owns the watchers and does what it is asked
/// in order, so a Folder's unwatch never lands after its next watch. Their
/// changes go to `changes` and each attempt's outcome to `setups`. It ends
/// once nobody can ask it anything.
///
/// # Errors
///
/// When the thread can't be started.
fn spawn_worker(
    changes: mpsc::UnboundedSender<Change>,
    setups: mpsc::UnboundedSender<Setup>,
) -> std::io::Result<std_mpsc::Sender<Op>> {
    let (ops, asked) = std_mpsc::channel();
    std::thread::Builder::new()
        .name("folder-watches".to_owned())
        .spawn(move || {
            let mut watchers = HashMap::new();
            for op in asked {
                match op {
                    Op::Watch(folder) => {
                        let outcome = establish(&changes, &folder).map(|watcher| {
                            watchers.insert(folder.clone(), watcher);
                        });
                        // The engine has stopped when nobody receives.
                        let _stopped = setups.send(Setup { folder, outcome });
                    }
                    Op::Unwatch(folder) => {
                        watchers.remove(&folder);
                    }
                }
            }
        })?;
    Ok(ops)
}

/// How long to wait after `attempts` failures: `base`, doubling, up to ten
/// minutes.
fn backoff(base: Duration, attempts: u32) -> Duration {
    base.saturating_mul(2_u32.saturating_pow(attempts.min(16)))
        .min(LONGEST_BACKOFF)
}

/// A watcher of `folder`, recursively, that sends what it hears to
/// `changes`. One that fails part-way is dropped with what it watched. A
/// file at the path is no Folder, as [`Watching::lost`] judges too
/// (ADR 0021).
///
/// # Errors
///
/// Why the Folder isn't watched, in words a person can act on.
fn establish(
    changes: &mpsc::UnboundedSender<Change>,
    folder: &Path,
) -> Result<RecommendedWatcher, String> {
    if folder.exists() && !folder.is_dir() {
        return Err(format!(
            "The watched Folder {} is a file, not a folder.",
            folder.display()
        ));
    }
    let changes = changes.clone();
    notify::recommended_watcher(move |change: Change| {
        // The engine has stopped when nobody receives.
        let _stopped = changes.send(change);
    })
    .and_then(|mut watcher| {
        watcher.watch(folder, RecursiveMode::Recursive)?;
        Ok(watcher)
    })
    .map_err(|error| {
        let problem = describe(folder, &error);
        tracing::warn!(%problem, "couldn't watch a Folder");
        problem
    })
}

impl std::fmt::Debug for Watching {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watching")
            .field("folders", &self.folders)
            .field("automations", &self.automations)
            .finish_non_exhaustive()
    }
}

/// Why `folder` couldn't be watched, in words a person can act on.
fn describe(folder: &Path, error: &notify::Error) -> String {
    let missing = match &error.kind {
        notify::ErrorKind::PathNotFound => true,
        notify::ErrorKind::Io(io) => io.kind() == std::io::ErrorKind::NotFound,
        _ => false,
    };
    if missing {
        return format!("The watched Folder {} isn't there.", folder.display());
    }
    if matches!(error.kind, notify::ErrorKind::MaxFilesWatch) {
        return format!(
            "Linux won't watch any more folders, so {} isn't watched. Raise \
             fs.inotify.max_user_watches, or watch a smaller Folder.",
            folder.display()
        );
    }
    format!("Concierge couldn't watch {}: {error}.", folder.display())
}

#[cfg(test)]
mod tests {
    use notify::event::{AccessKind, CreateKind};
    use uuid::Uuid;

    use super::*;

    fn automation() -> AutomationId {
        AutomationId::from_uuid(Uuid::now_v7())
    }

    fn created(path: &Path) -> Event {
        Event::new(EventKind::Create(CreateKind::File)).add_path(path.to_owned())
    }

    #[test]
    fn a_burst_of_changes_settles_once_after_a_quiet_spell() {
        let mut debounce = Debounce::default();
        let id = automation();
        let start = Instant::now();
        for step in 0..5 {
            debounce.touch(id, start + Duration::from_millis(step * 300));
        }
        let last = start + Duration::from_millis(1200);

        assert_eq!(
            debounce.settled(last + QUIET - Duration::from_millis(1)),
            []
        );
        assert_eq!(debounce.settled(last + QUIET), [id]);
        assert_eq!(debounce.settled(last + QUIET * 10), []);
    }

    #[test]
    fn changes_that_never_stop_settle_after_the_force_limit() {
        let mut debounce = Debounce::default();
        let id = automation();
        let start = Instant::now();
        let mut now = start;
        while now < start + FORCE {
            debounce.touch(id, now);
            now += Duration::from_secs(1);
        }

        assert_eq!(debounce.next_deadline(), Some(start + FORCE));
        assert_eq!(debounce.settled(start + FORCE), [id]);
    }

    const BASE: Duration = Duration::from_secs(1);

    fn layout(data: &Path) -> Layout {
        Layout::new(data.to_owned(), data.to_owned())
    }

    fn watching(data: &Path) -> (Watching, mpsc::UnboundedReceiver<Setup>) {
        let (changes, _received) = mpsc::unbounded_channel();
        let (setups, outcomes) = mpsc::unbounded_channel();
        (Watching::new(changes, setups, layout(data)), outcomes)
    }

    /// Waits until no Folder is being set up.
    async fn settle(watching: &mut Watching, outcomes: &mut mpsc::UnboundedReceiver<Setup>) {
        while !watching.settling().is_empty() {
            let setup = tokio::time::timeout(crate::PATIENCE, outcomes.recv())
                .await
                .unwrap()
                .unwrap();
            watching.finished(setup, Instant::now(), BASE);
        }
    }

    #[tokio::test]
    async fn changes_count_only_inside_the_folder_and_outside_the_daemons_own_files() {
        let directory = tempfile::tempdir().unwrap();
        // The layout resolves links, such as macOS's `/var`, and so do the
        // paths a watcher reports.
        let root = std::fs::canonicalize(directory.path()).unwrap();
        let inbox = root.join("inbox");
        let data = inbox.join("concierge");
        std::fs::create_dir_all(&data).unwrap();
        let (mut watching, mut outcomes) = watching(&data);
        let id = automation();
        watching.set(HashMap::from([(id, inbox.clone())]));
        settle(&mut watching, &mut outcomes).await;
        let now = Instant::now();

        assert!(!watching.observe(Ok(created(&root.join("elsewhere"))), now, |_| false));
        assert!(!watching.observe(Ok(created(&data.join("scratch/x"))), now, |_| false));
        assert!(!watching.observe(Ok(created(&data.join("projects/p/x"))), now, |_| false));
        assert!(!watching.observe(Ok(created(&data.join("concierge.db-wal"))), now, |_| false));
        // On macOS the socket and the settings are files in the data
        // directory, so every file there is the daemon's.
        assert_eq!(
            watching.observe(Ok(created(&data.join("notes.txt"))), now, |_| false),
            !cfg!(target_os = "macos")
        );
        assert!(watching.observe(Ok(created(&data.join("notes/today.txt"))), now, |_| false));
        let read = Ok(Event::new(EventKind::Access(AccessKind::Any)).add_path(inbox.join("a")));
        assert!(!watching.observe(read, now, |_| false));
        assert!(!watching.observe(Ok(created(&inbox.join("a"))), now, |_| true));
        assert!(watching.observe(Ok(created(&inbox.join("a"))), now, |_| false));
        assert_eq!(watching.problem(id), None);
    }

    #[tokio::test]
    async fn a_folder_that_is_not_there_is_a_problem_until_it_appears() {
        let directory = tempfile::tempdir().unwrap();
        let later = directory.path().join("later");
        let (mut watching, mut outcomes) = watching(&directory.path().join("data"));
        let id = automation();

        watching.set(HashMap::from([(id, later.clone())]));
        settle(&mut watching, &mut outcomes).await;
        let problem = watching.problem(id).unwrap();
        std::fs::create_dir(&later).unwrap();

        assert!(problem.contains("isn't there"), "{problem}");
        assert!(watching.retry(Instant::now() + Duration::from_secs(1)));
        settle(&mut watching, &mut outcomes).await;
        assert_eq!(watching.problem(id), None);
    }

    #[tokio::test]
    async fn a_folder_whose_path_is_a_file_is_a_problem_not_a_watch() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("receipts");
        std::fs::write(&file, "").unwrap();
        let (mut watching, mut outcomes) = watching(&directory.path().join("data"));
        let id = automation();

        watching.set(HashMap::from([(id, file)]));
        settle(&mut watching, &mut outcomes).await;

        let problem = watching.problem(id).unwrap();
        assert!(problem.contains("is a file"), "{problem}");
    }

    #[tokio::test]
    async fn a_folder_that_failed_waits_out_its_backoff_before_another_try() {
        let directory = tempfile::tempdir().unwrap();
        let (mut watching, mut outcomes) = watching(&directory.path().join("data"));
        let id = automation();
        watching.set(HashMap::from([(id, directory.path().join("later"))]));
        settle(&mut watching, &mut outcomes).await;
        let failed = Instant::now();

        assert!(!watching.retry(failed));
        assert!(watching.retry(failed + BASE * 2));
        settle(&mut watching, &mut outcomes).await;
        // The second failure waits twice as long.
        assert!(!watching.retry(Instant::now() + BASE));
        assert!(watching.retry(Instant::now() + BASE * 3));
    }

    #[test]
    fn the_wait_between_tries_doubles_up_to_ten_minutes() {
        let base = Duration::from_secs(30);

        assert_eq!(backoff(base, 0), Duration::from_secs(30));
        assert_eq!(backoff(base, 1), Duration::from_secs(60));
        assert_eq!(backoff(base, 3), Duration::from_secs(240));
        assert_eq!(backoff(base, 30), LONGEST_BACKOFF);
    }

    #[tokio::test]
    async fn a_folder_that_is_not_watched_never_fires_even_when_it_appears() {
        let directory = tempfile::tempdir().unwrap();
        let later = directory.path().join("later");
        let (mut watching, mut outcomes) = watching(&directory.path().join("data"));
        let id = automation();
        watching.set(HashMap::from([(id, later.clone())]));
        settle(&mut watching, &mut outcomes).await;
        std::fs::create_dir(&later).unwrap();

        let taken = watching.observe(Ok(created(&later.join("a"))), Instant::now(), |_| false);

        assert!(!taken);
        assert_eq!(watching.debounce.next_deadline(), None);
    }

    /// A watcher whose raw changes the test reads.
    fn heard_watching(
        data: &Path,
    ) -> (
        Watching,
        mpsc::UnboundedReceiver<Setup>,
        mpsc::UnboundedReceiver<Change>,
    ) {
        let (changes, received) = mpsc::unbounded_channel();
        let (setups, outcomes) = mpsc::unbounded_channel();
        (
            Watching::new(changes, setups, layout(data)),
            outcomes,
            received,
        )
    }

    /// Whether the watcher reports a change under `under` before [`crate::PATIENCE`]
    /// ends.
    async fn hears(changes: &mut mpsc::UnboundedReceiver<Change>, under: &Path) -> bool {
        let looking = async {
            while let Some(change) = changes.recv().await {
                if change.is_ok_and(|event| event.paths.iter().any(|path| path.starts_with(under)))
                {
                    return true;
                }
            }
            false
        };
        tokio::time::timeout(crate::PATIENCE, looking)
            .await
            .unwrap_or(false)
    }

    /// macOS has one stream for all a watcher watches, and watching one more
    /// path restarts it.
    #[tokio::test]
    async fn watching_another_folder_loses_no_change_of_a_watched_one() {
        let directory = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(directory.path()).unwrap();
        let (first, second) = (root.join("first"), root.join("second"));
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();
        let (mut watching, mut outcomes, mut changes) = heard_watching(&root.join("data"));
        let watched = automation();
        watching.set(HashMap::from([(watched, first.clone())]));
        settle(&mut watching, &mut outcomes).await;

        std::fs::write(first.join("a.txt"), "a").unwrap();
        watching.set(HashMap::from([
            (watched, first.clone()),
            (automation(), second),
        ]));

        assert!(hears(&mut changes, &first.join("a.txt")).await);
    }

    #[tokio::test]
    async fn dropping_a_folder_inside_another_leaves_the_outer_one_watched() {
        let directory = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(directory.path()).unwrap();
        let inner = root.join("inbox");
        std::fs::create_dir(&inner).unwrap();
        let (mut watching, mut outcomes, mut changes) = heard_watching(&root.join("data"));
        let (outer_id, inner_id) = (automation(), automation());
        watching.set(HashMap::from([
            (outer_id, root.clone()),
            (inner_id, inner.clone()),
        ]));
        settle(&mut watching, &mut outcomes).await;

        watching.set(HashMap::from([(outer_id, root.clone())]));
        settle(&mut watching, &mut outcomes).await;
        while changes.try_recv().is_ok() {}
        std::fs::write(inner.join("a.txt"), "a").unwrap();

        assert!(hears(&mut changes, &inner).await);
        assert_eq!(watching.problem(outer_id), None);
    }

    #[tokio::test]
    async fn a_folder_dropped_and_wanted_again_at_once_stays_watched() {
        let directory = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(directory.path()).unwrap();
        let (mut watching, mut outcomes, mut changes) = heard_watching(&root.join("data"));
        let id = automation();
        watching.set(HashMap::from([(id, root.clone())]));
        settle(&mut watching, &mut outcomes).await;

        watching.set(HashMap::new());
        watching.set(HashMap::from([(id, root.clone())]));
        settle(&mut watching, &mut outcomes).await;
        while changes.try_recv().is_ok() {}
        std::fs::write(root.join("a.txt"), "a").unwrap();

        assert!(hears(&mut changes, &root).await);
        assert_eq!(watching.problem(id), None);
    }

    #[tokio::test]
    async fn a_watched_folder_that_goes_away_is_a_problem_until_it_is_back() {
        use notify::event::{RemoveKind, RenameMode};

        let directory = tempfile::tempdir().unwrap();
        let inbox = directory.path().join("inbox");
        std::fs::create_dir(&inbox).unwrap();
        let (mut watching, mut outcomes) = watching(&directory.path().join("data"));
        let id = automation();
        watching.set(HashMap::from([(id, inbox.clone())]));
        settle(&mut watching, &mut outcomes).await;
        let now = Instant::now();
        let event = |kind, path: &Path| Ok(Event::new(kind).add_path(path.to_owned()));

        assert!(!watching.lost(
            &event(EventKind::Remove(RemoveKind::File), &inbox.join("a")),
            now
        ));
        std::fs::remove_dir(&inbox).unwrap();
        assert!(watching.lost(&event(EventKind::Remove(RemoveKind::Folder), &inbox), now));
        let problem = watching.problem(id).unwrap();
        assert!(problem.contains("isn't there"), "{problem}");
        std::fs::create_dir(&inbox).unwrap();
        assert!(watching.retry(now));
        settle(&mut watching, &mut outcomes).await;
        assert_eq!(watching.problem(id), None);
        // A directory moved into its place is watched again at once.
        let renamed = EventKind::Modify(ModifyKind::Name(RenameMode::To));
        assert!(watching.lost(&event(renamed, &inbox), now));
        assert_eq!(watching.settling(), HashSet::from([inbox]));
    }

    #[tokio::test]
    async fn an_automation_that_watches_another_folder_drops_the_old_ones_changes() {
        let directory = tempfile::tempdir().unwrap();
        let (a, b) = (directory.path().join("a"), directory.path().join("b"));
        let (mut watching, mut outcomes) = watching(&directory.path().join("data"));
        let id = automation();
        watching.set(HashMap::from([(id, a.clone())]));
        settle(&mut watching, &mut outcomes).await;
        watching.debounce.touch(id, Instant::now());

        watching.set(HashMap::from([(id, a)]));
        let kept = watching.debounce.next_deadline();
        watching.set(HashMap::from([(id, b)]));

        assert!(kept.is_some(), "the same Folder keeps its changes");
        assert_eq!(watching.debounce.next_deadline(), None);
    }

    #[tokio::test]
    async fn an_automation_that_stops_watching_drops_its_pending_changes() {
        let directory = tempfile::tempdir().unwrap();
        let (mut watching, mut outcomes) = watching(&directory.path().join("data"));
        let id = automation();
        watching.set(HashMap::from([(id, directory.path().to_owned())]));
        settle(&mut watching, &mut outcomes).await;
        let now = Instant::now();
        watching.observe(Ok(created(&directory.path().join("a"))), now, |_| false);

        watching.set(HashMap::new());

        assert_eq!(watching.debounce.next_deadline(), None);
        assert_eq!(watching.problem(id), None);
    }

    #[tokio::test]
    async fn a_watched_folder_that_goes_away_drops_the_changes_waiting_to_settle() {
        use notify::event::RemoveKind;

        let directory = tempfile::tempdir().unwrap();
        let (inbox, other) = (
            directory.path().join("inbox"),
            directory.path().join("other"),
        );
        std::fs::create_dir(&inbox).unwrap();
        std::fs::create_dir(&other).unwrap();
        let (mut watching, mut outcomes) = watching(&directory.path().join("data"));
        let (id, stays) = (automation(), automation());
        watching.set(HashMap::from([(id, inbox.clone()), (stays, other.clone())]));
        settle(&mut watching, &mut outcomes).await;
        let now = Instant::now();
        watching.observe(Ok(created(&inbox.join("a"))), now, |_| false);
        watching.observe(Ok(created(&other.join("b"))), now, |_| false);

        std::fs::remove_dir_all(&inbox).unwrap();
        let removed = Event::new(EventKind::Remove(RemoveKind::Folder)).add_path(inbox);
        assert!(watching.lost(&Ok(removed), now));

        assert_eq!(watching.debounce.settled(now + FORCE), [stays]);
    }
}
