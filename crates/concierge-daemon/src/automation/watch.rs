//! Watched Folders: inotify through `notify`, and a trailing debounce so a
//! burst of changes starts one Run (ADR 0021).
//!
//! One watcher serves every Automation. A change counts for each Automation
//! whose Folder holds the changed path, once it has been quiet for
//! [`QUIET`], or after [`FORCE`] of changes that never stop. Reads don't
//! count, and neither does anything the daemon writes itself: the history
//! database, Project directories and every Run's Scratch. A Run would
//! otherwise start itself again.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_core::AutomationId;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::layout::Layout;

/// How long a watched Folder has to be quiet before its Automation fires.
pub(super) const QUIET: Duration = Duration::from_secs(2);

/// The longest a stream of changes holds a Run back.
pub(super) const FORCE: Duration = Duration::from_secs(30);

/// What the watcher's thread sends the engine.
pub(super) type Change = notify::Result<Event>;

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

/// The watcher and what it watches.
pub(super) struct Watching {
    watcher: Result<RecommendedWatcher, String>,
    /// Each watched Folder, and why it couldn't be watched if it couldn't.
    folders: HashMap<PathBuf, Result<(), String>>,
    /// The Folder each Automation watches.
    automations: HashMap<AutomationId, PathBuf>,
    /// Whose own files don't count as a change.
    layout: Layout,
    pub(super) debounce: Debounce,
}

impl Watching {
    /// A watcher that sends its changes to `changes` and ignores the files
    /// `layout` says are the daemon's own. If inotify can't start, every
    /// watched Folder gets a problem saying so.
    pub(super) fn new(changes: mpsc::UnboundedSender<Change>, layout: Layout) -> Self {
        let watcher = notify::recommended_watcher(move |change: Change| {
            // The engine has stopped when nobody receives.
            let _stopped = changes.send(change);
        })
        .map_err(|error| format!("Concierge couldn't start watching Folders: {error}."));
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

    /// Watches exactly the Folders in `wanted`, one per Automation.
    pub(super) fn set(&mut self, wanted: HashMap<AutomationId, PathBuf>) {
        let folders: HashSet<PathBuf> = wanted.values().cloned().collect();
        let gone: Vec<PathBuf> = self
            .folders
            .keys()
            .filter(|folder| !folders.contains(*folder))
            .cloned()
            .collect();
        for folder in gone {
            if let Some(Ok(())) = self.folders.remove(&folder)
                && let Ok(watcher) = &mut self.watcher
                && let Err(error) = watcher.unwatch(&folder)
            {
                tracing::debug!(%error, folder = %folder.display(), "couldn't stop watching a Folder");
            }
        }
        for folder in folders {
            if !self.folders.contains_key(&folder) {
                let watched = self.watch(&folder);
                self.folders.insert(folder, watched);
            }
        }
        let kept: HashSet<AutomationId> = wanted.keys().copied().collect();
        self.debounce.retain(&kept);
        self.automations = wanted;
    }

    /// Tries again to watch every Folder that couldn't be watched, such as
    /// one that wasn't there. Answers whether any is watched now.
    pub(super) fn retry(&mut self) -> bool {
        let failed: Vec<PathBuf> = self
            .folders
            .iter()
            .filter(|(_, watched)| watched.is_err())
            .map(|(folder, _)| folder.clone())
            .collect();
        let mut recovered = false;
        for folder in failed {
            let watched = self.watch(&folder);
            recovered |= watched.is_ok();
            self.folders.insert(folder, watched);
        }
        recovered
    }

    /// Why `automation`'s Folder isn't watched, or `None` when it is.
    pub(super) fn problem(&self, automation: AutomationId) -> Option<String> {
        let folder = self.automations.get(&automation)?;
        match &self.watcher {
            Err(problem) => Some(problem.clone()),
            Ok(_) => self.folders.get(folder)?.clone().err(),
        }
    }

    /// Notes `change` at `now` for every Automation whose Folder it touched
    /// and that `busy` doesn't rule out. Answers whether any took it.
    pub(super) fn observe(
        &mut self,
        change: Change,
        now: Instant,
        busy: impl Fn(AutomationId) -> bool,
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
                event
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

    fn watch(&mut self, folder: &Path) -> Result<(), String> {
        let watcher = self.watcher.as_mut().map_err(|problem| problem.clone())?;
        watcher
            .watch(folder, RecursiveMode::Recursive)
            .map_err(|error| {
                let problem = describe(folder, &error);
                tracing::warn!(%problem, "couldn't watch a Folder");
                problem
            })
    }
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

    fn layout(data: &Path) -> Layout {
        Layout::new(data.to_owned(), data.to_owned())
    }

    #[test]
    fn changes_count_only_inside_the_folder_and_outside_the_daemons_own_files() {
        let (changes, _received) = mpsc::unbounded_channel();
        let directory = tempfile::tempdir().unwrap();
        let inbox = directory.path().join("inbox");
        let data = inbox.join("concierge");
        std::fs::create_dir_all(&data).unwrap();
        let mut watching = Watching::new(changes, layout(&data));
        let id = automation();
        watching.set(HashMap::from([(id, inbox.clone())]));
        let now = Instant::now();

        assert!(!watching.observe(
            Ok(created(&directory.path().join("elsewhere"))),
            now,
            |_| false
        ));
        assert!(!watching.observe(Ok(created(&data.join("scratch/x"))), now, |_| false));
        assert!(!watching.observe(Ok(created(&data.join("concierge.db-wal"))), now, |_| false));
        assert!(watching.observe(Ok(created(&data.join("notes.txt"))), now, |_| false));
        let read = Ok(Event::new(EventKind::Access(AccessKind::Any)).add_path(inbox.join("a")));
        assert!(!watching.observe(read, now, |_| false));
        assert!(!watching.observe(Ok(created(&inbox.join("a"))), now, |_| true));
        assert!(watching.observe(Ok(created(&inbox.join("a"))), now, |_| false));
        assert_eq!(watching.problem(id), None);
    }

    #[test]
    fn a_folder_that_is_not_there_is_a_problem_until_it_appears() {
        let (changes, _received) = mpsc::unbounded_channel();
        let directory = tempfile::tempdir().unwrap();
        let later = directory.path().join("later");
        let mut watching = Watching::new(changes, layout(&directory.path().join("data")));
        let id = automation();

        watching.set(HashMap::from([(id, later.clone())]));
        let problem = watching.problem(id).unwrap();
        std::fs::create_dir(&later).unwrap();

        assert!(problem.contains("isn't there"), "{problem}");
        assert!(watching.retry());
        assert_eq!(watching.problem(id), None);
    }

    #[test]
    fn an_automation_that_stops_watching_drops_its_pending_changes() {
        let (changes, _received) = mpsc::unbounded_channel();
        let directory = tempfile::tempdir().unwrap();
        let mut watching = Watching::new(changes, layout(&directory.path().join("data")));
        let id = automation();
        watching.set(HashMap::from([(id, directory.path().to_owned())]));
        let now = Instant::now();
        watching.observe(Ok(created(&directory.path().join("a"))), now, |_| false);

        watching.set(HashMap::new());

        assert_eq!(watching.debounce.next_deadline(), None);
        assert_eq!(watching.problem(id), None);
    }
}
