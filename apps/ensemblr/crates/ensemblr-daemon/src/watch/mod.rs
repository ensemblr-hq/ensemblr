//! The one file watcher of the daemon, with a set of registrations per
//! open Workspace (ADR 0108): directories only, not ignored ones, nothing
//! from `.git/` but `HEAD`, `refs/`, `packed-refs`, `config` and the index,
//! debounced per Workspace. One `notify` watcher, not one per Workspace, so
//! the daemon never runs out of inotify instances (phase 4, Builder D).
//!
//! The watcher's callback only queues what it hears, into a bounded
//! channel; a queue that overflows counts as lost events, which means a
//! rescan. So does a change to what is watched on macOS, where `notify`
//! restarts its one stream and hears nothing meanwhile (ADR 0274). A thread
//! of its own routes each event to the Workspace whose
//! worktree holds it, drops what git ignores, and waits for each Workspace
//! to be quiet for [`QUIET`], or [`LONGEST`] at most, before it hands over
//! a [`Batch`]. The same watcher watches `config.json`'s directory.
//!
//! Git's paths are shared by every worktree of a Project, so every watched
//! path is counted by the registrations that hold it and let go of with
//! the last.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::WatchProblem;
use notify::event::{AccessKind, AccessMode, ModifyKind};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};
use tokio::sync::watch;

use crate::git::WorkspaceGit;
use crate::git::read::{self, Ignores};
use crate::state::lock;

/// How long a Workspace has to be quiet before its batch goes.
const QUIET: Duration = Duration::from_millis(100);

/// The longest a stream of changes holds a batch back.
const LONGEST: Duration = Duration::from_secs(1);

/// Events the callback may queue before the rest count as lost.
const QUEUE: usize = 4096;

/// Paths one batch may name before it becomes a rescan.
const MOST_PATHS: usize = 4096;

/// What changed in one Workspace over one debounce window.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each says one kind of thing a window saw, and any mix of them happens"
)]
pub(crate) struct Batch {
    /// Worktree paths that changed, relative to it, not ignored.
    pub(crate) paths: BTreeSet<PathBuf>,
    /// `HEAD`, a branch, a remote-tracking ref, `packed-refs` or the shared
    /// git `config` changed.
    pub(crate) refs: bool,
    /// The Workspace's git index was written: what is tracked, staged or in
    /// conflict may differ with no file in the worktree changing.
    pub(crate) index: bool,
    /// Events were lost, or a `.gitignore` changed which paths belong; work
    /// everything out again.
    pub(crate) rescan: bool,
    /// A file or folder appeared, went or was renamed in a folder git
    /// doesn't ignore, an ignored one too: All files lists again.
    pub(crate) entries: bool,
    /// A directory that appeared couldn't be watched.
    pub(crate) problem: Option<WatchProblem>,
}

impl Batch {
    /// Adds what `other` saw.
    pub(crate) fn merge(&mut self, other: Self) {
        self.refs |= other.refs;
        self.index |= other.index;
        self.rescan |= other.rescan;
        self.entries |= other.entries;
        self.problem = other.problem.or(self.problem);
        for path in other.paths {
            self.add(path);
        }
    }

    fn add(&mut self, path: PathBuf) {
        if self.rescan {
            return;
        }
        self.paths.insert(path);
        if self.paths.len() > MOST_PATHS {
            self.paths.clear();
            self.rescan = true;
        }
    }
}

/// Where a Workspace's batches go. It runs on the watcher's thread, so it
/// must not block.
pub(crate) type Sink = Box<dyn Fn(Batch) + Send>;

/// The watcher.
pub(crate) struct Watch {
    registry: Arc<Mutex<Registry>>,
}

impl fmt::Debug for Watch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Watch").finish_non_exhaustive()
    }
}

impl Watch {
    /// Prepares a watcher on the canonical `config_dir` and starts a thread
    /// that waits for the returned sender before routing events. `ticks`
    /// signals changes to `config.json`. With `watching` off it registers
    /// nothing, so it hears nothing.
    ///
    /// # Errors
    ///
    /// Returns an error if the watcher, its registration or its thread cannot start.
    pub(crate) fn prepare(
        config_dir: &Path,
        ticks: watch::Sender<u64>,
        watching: bool,
    ) -> notify::Result<(Self, mpsc::Sender<()>)> {
        let (events, received) = mpsc::sync_channel(QUEUE);
        let (start, prepared) = mpsc::channel();
        let lost = Arc::new(AtomicBool::new(false));
        let overflowed = Arc::clone(&lost);
        let deliver = move |event: notify::Result<Event>| {
            if let Err(TrySendError::Full(_)) = events.try_send(event) {
                overflowed.store(true, Ordering::Relaxed);
            }
        };
        let mut watcher = notify::recommended_watcher(deliver.clone())?;
        if watching {
            watcher.watch(config_dir, RecursiveMode::NonRecursive)?;
        }
        let registry = Arc::new(Mutex::new(Registry {
            watches: Watches {
                watcher: Some((watcher, Box::new(deliver))),
                watching,
                held: HashMap::new(),
            },
            workspaces: HashMap::new(),
            unheard: None,
            generation: 0,
        }));
        let shared = Arc::clone(&registry);
        let config = config_dir.join(ensemblr_core::config::FILE);
        thread::Builder::new()
            .name("ensemblr-watch".to_owned())
            .spawn(move || {
                if prepared.recv().is_err() {
                    return;
                }
                Router {
                    received,
                    lost,
                    registry: shared,
                    config,
                    ticks,
                    pending: HashMap::new(),
                    repos: HashMap::new(),
                }
                .run();
            })
            .map_err(notify::Error::io)?;
        Ok((Self { registry }, start))
    }

    /// Starts watching `workspace`'s worktree and git, sending its batches
    /// to `sink`, in place of whatever it watched before. Blocks while it
    /// walks the worktree. Git's `refs` folder is watched whole, so the first
    /// ref of a remote never fetched is heard. Git's paths are watched first,
    /// so they are watched even past the limit.
    ///
    /// # Errors
    ///
    /// Why it watches only part of it, or nothing: the watch limit, or a
    /// worktree that can't be read.
    pub(crate) fn open(
        &self,
        workspace: WorkspaceId,
        git: &WorkspaceGit,
        sink: Sink,
    ) -> Result<(), WatchProblem> {
        let real = |path: &Path| path.canonicalize().map_err(|_| WatchProblem::Failed);
        let worktree = real(&git.worktree)?;
        let git_dir = real(&git.git_dir)?;
        let common = real(&git.common_dir)?;
        let heads = common.join("refs/heads");
        let remotes = common.join("refs/remotes").join(&git.remote);
        let mut wanted = vec![
            (git_dir.clone(), RecursiveMode::NonRecursive),
            (common.clone(), RecursiveMode::NonRecursive),
            (common.join("refs"), RecursiveMode::Recursive),
        ];
        wanted.extend(platform::worktree(&worktree));

        let mut registry = lock(&self.registry);
        if registry.watches.watcher.is_none() {
            return Err(WatchProblem::Failed);
        }
        registry.close(workspace);
        registry.generation += 1;
        let mut registration = Registration {
            generation: registry.generation,
            worktree,
            head: git_dir.join("HEAD"),
            index: git_dir.join("index"),
            packed_refs: common.join("packed-refs"),
            config: common.join("config"),
            refs: [heads, remotes],
            holds: HashSet::new(),
            sink,
        };
        let problem = registry.watches.hold(&mut registration.holds, wanted);
        registry.watches_changed();
        registry.workspaces.insert(workspace, registration);
        problem.map_or(Ok(()), Err)
    }

    /// Stops watching `workspace`. Blocks while it lets go of its watches.
    pub(crate) fn close(&self, workspace: WorkspaceId) {
        lock(&self.registry).close(workspace);
    }

    /// Whether `workspace` is registered.
    #[cfg(test)]
    pub(crate) fn is_open(&self, workspace: WorkspaceId) -> bool {
        lock(&self.registry).workspaces.contains_key(&workspace)
    }

    /// Stops the watcher: its thread ends once the watcher is gone.
    pub(crate) fn stop(&self) {
        let mut registry = lock(&self.registry);
        registry.workspaces.clear();
        registry.watches.held.clear();
        registry.watches.watcher = None;
    }
}

/// Everything watched, shared by the watcher's thread and the Workspaces'
/// workers.
struct Registry {
    watches: Watches,
    workspaces: HashMap<WorkspaceId, Registration>,
    /// Set once events may have gone unheard, with the Workspaces that were
    /// open then, for the router to have them worked out again.
    unheard: Option<HashSet<WorkspaceId>>,
    /// Counts registrations, so the thread knows a reopened Workspace.
    generation: u64,
}

impl Registry {
    /// Forgets `workspace` and lets go of its watches, if it is open.
    fn close(&mut self, workspace: WorkspaceId) {
        if let Some(registration) = self.workspaces.remove(&workspace) {
            self.watches.release(registration.holds);
            self.watches_changed();
        }
    }

    /// The entry at `gone` in `workspace`'s worktree appeared, went or was
    /// renamed, so a watch held there or below may be on a directory that is
    /// no longer at its path: its registration lets go of them, and the next
    /// hold watches what is there now.
    fn forget_watches(&mut self, workspace: WorkspaceId, gone: &Path) {
        if !self.watches.held.contains_key(gone) {
            return;
        }
        if let Some(registration) = self.workspaces.get_mut(&workspace) {
            let stale = registration
                .holds
                .extract_if(|path| path.starts_with(gone))
                .collect();
            self.watches.release(stale);
        }
    }

    /// Call it after the watched paths changed: where that restarts the
    /// stream, what the open Workspaces wrote meanwhile was never heard.
    fn watches_changed(&mut self) {
        if platform::CHANGES_LOSE_EVENTS && self.watches.watching {
            self.unheard
                .get_or_insert_default()
                .extend(self.workspaces.keys().copied());
            self.watches.wake();
        }
    }

    /// The open Workspace whose worktree holds `path`, the innermost if
    /// worktrees nest, and `path` relative to it. Nothing for its root or
    /// for anything in a `.git` inside it.
    fn owner(&self, path: &Path) -> Option<(WorkspaceId, PathBuf)> {
        let (workspace, _, relative) = self
            .workspaces
            .iter()
            .filter_map(|(id, registration)| {
                let relative = path.strip_prefix(&registration.worktree).ok()?;
                Some((*id, registration.worktree.as_os_str().len(), relative))
            })
            .max_by_key(|(_, depth, _)| *depth)?;
        let first = relative.components().next()?;
        (first.as_os_str() != ".git").then(|| (workspace, relative.to_path_buf()))
    }
}

/// Queues an event for the router, or counts it as lost.
type Deliver = Box<dyn Fn(notify::Result<Event>) + Send>;

/// The watcher, and how many registrations hold each path it watches.
struct Watches {
    /// Off, registrations are accepted and nothing is watched.
    watching: bool,
    /// The watcher and what hands the router an event, gone together so the
    /// router's channel closes.
    watcher: Option<(RecommendedWatcher, Deliver)>,
    held: HashMap<PathBuf, usize>,
}

impl Watches {
    /// Has the router run a round though nothing was heard.
    fn wake(&self) {
        if let Some((_, deliver)) = &self.watcher {
            deliver(Ok(Event::new(EventKind::Other)));
        }
    }

    /// Holds each of `wanted` for one registration, whose holds are
    /// `holds`, watching each the first time anyone holds it. One it holds
    /// already is watched again: a directory that was removed and made
    /// again needs a new watch. A path that isn't there is skipped; the
    /// watch limit stops it.
    fn hold(
        &mut self,
        holds: &mut HashSet<PathBuf>,
        wanted: Vec<(PathBuf, RecursiveMode)>,
    ) -> Option<WatchProblem> {
        let Self {
            watcher,
            watching,
            held,
        } = self;
        if !*watching {
            return None;
        }
        let (watcher, _) = watcher.as_mut()?;
        let mut paths = watcher.paths_mut();
        let mut problem = None;
        for (path, mode) in wanted {
            let again = holds.contains(&path);
            if again || !held.contains_key(&path) {
                match paths.add(&path, mode) {
                    Ok(()) => {}
                    Err(error) if matches!(error.kind, notify::ErrorKind::PathNotFound) => continue,
                    Err(error) if matches!(error.kind, notify::ErrorKind::MaxFilesWatch) => {
                        problem = Some(WatchProblem::WatchLimit);
                        break;
                    }
                    Err(error) => {
                        tracing::warn!(%error, path = %path.display(), "couldn't watch a directory");
                        problem.get_or_insert(WatchProblem::Failed);
                        continue;
                    }
                }
            }
            if !again {
                *held.entry(path.clone()).or_insert(0) += 1;
                holds.insert(path);
            }
        }
        if let Err(error) = paths.commit() {
            tracing::warn!(%error, "couldn't apply new watches");
            problem.get_or_insert(WatchProblem::Failed);
        }
        problem
    }

    /// Lets go of `holds`, unwatching each path nobody holds any more.
    fn release(&mut self, holds: HashSet<PathBuf>) {
        let Self { watcher, held, .. } = self;
        let mut unheld = Vec::new();
        for path in holds {
            if let Some(count) = held.get_mut(&path) {
                *count -= 1;
                if *count == 0 {
                    held.remove(&path);
                    unheld.push(path);
                }
            }
        }
        let Some((watcher, _)) = watcher.as_mut() else {
            return;
        };
        let mut paths = watcher.paths_mut();
        for path in &unheld {
            // A directory that is gone took its watch with it.
            let _gone = paths.remove(path);
        }
        if let Err(error) = paths.commit() {
            tracing::warn!(%error, "couldn't drop watches");
        }
    }
}

/// One open Workspace.
struct Registration {
    generation: u64,
    /// Its worktree, canonical.
    worktree: PathBuf,
    /// `<git_dir>/HEAD`.
    head: PathBuf,
    /// `<git_dir>/index`.
    index: PathBuf,
    /// `<common>/packed-refs`.
    packed_refs: PathBuf,
    /// `<common>/config`, shared by every worktree: a remote's address lives
    /// there.
    config: PathBuf,
    /// `<common>/refs/heads` and `<common>/refs/remotes/<remote>`.
    refs: [PathBuf; 2],
    /// The paths it holds.
    holds: HashSet<PathBuf>,
    sink: Sink,
}

impl Registration {
    /// Whether a change at `path` can move a ref: `HEAD`, the packed refs,
    /// the config, a ref of `refs`, or the folder of every remote's refs
    /// appearing.
    fn is_ref(&self, path: &Path) -> bool {
        path == self.head
            || path == self.packed_refs
            || path == self.config
            || self.refs.iter().any(|refs| path.starts_with(refs))
            || self.refs[1].parent() == Some(path)
    }
}

/// What a debounce window is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Config,
    Workspace(WorkspaceId),
}

/// Changes waiting to settle.
struct Pending {
    first: Instant,
    last: Instant,
    batch: Batch,
}

impl Pending {
    fn deadline(&self) -> Instant {
        (self.last + QUIET).min(self.first + LONGEST)
    }
}

/// The watcher's thread.
struct Router {
    received: Receiver<notify::Result<Event>>,
    lost: Arc<AtomicBool>,
    registry: Arc<Mutex<Registry>>,
    /// `config.json`, canonical.
    config: PathBuf,
    ticks: watch::Sender<u64>,
    pending: HashMap<Key, Pending>,
    /// Each open Workspace's repository, for its ignore rules, by the
    /// generation it was opened for. gix's repositories stay on the thread
    /// that opened them.
    repos: HashMap<WorkspaceId, (u64, gix::Repository)>,
}

impl Router {
    fn run(mut self) {
        loop {
            let first = match self.pending.values().map(Pending::deadline).min() {
                Some(deadline) => self
                    .received
                    .recv_timeout(deadline.saturating_duration_since(Instant::now())),
                None => self
                    .received
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
            };
            let mut round = Vec::new();
            match first {
                Ok(event) => round.extend(keep(event)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            round.extend(self.received.try_iter().take(QUEUE).filter_map(keep));
            let lost =
                self.lost.swap(false, Ordering::Relaxed) || round.iter().any(Event::need_rescan);
            let now = Instant::now();
            self.route(&round, lost, now);
            self.flush(now);
        }
    }

    /// Takes in one `round` of events heard by `now`; with `lost`, some went
    /// unheard.
    fn route(&mut self, round: &[Event], lost: bool, now: Instant) {
        let registry = Arc::clone(&self.registry);
        let mut registry = lock(&registry);
        let mut refs = HashSet::new();
        let mut indexes = HashSet::new();
        let mut seen: HashMap<WorkspaceId, Vec<(PathBuf, bool)>> = HashMap::new();
        for event in round {
            let moved = moves_entries(event.kind);
            for path in &event.paths {
                if *path == self.config {
                    self.touch(Key::Config, now);
                }
                refs.extend(
                    registry
                        .workspaces
                        .iter()
                        .filter(|(_, registration)| registration.is_ref(path))
                        .map(|(id, _)| *id),
                );
                indexes.extend(
                    registry
                        .workspaces
                        .iter()
                        .filter(|(_, registration)| registration.index == *path)
                        .map(|(id, _)| *id),
                );
                if let Some((workspace, relative)) = registry.owner(path) {
                    if moved && platform::WATCHES_FOLLOW_DIRECTORIES {
                        registry.forget_watches(workspace, path);
                    }
                    seen.entry(workspace).or_default().push((relative, moved));
                }
            }
        }
        let mut unheard = registry.unheard.take();
        if lost {
            unheard = Some(registry.workspaces.keys().copied().collect());
        }
        if let Some(unheard) = unheard {
            self.touch(Key::Config, now);
            for workspace in unheard {
                let batch = &mut self.touch(Key::Workspace(workspace), now).batch;
                batch.refs = true;
                batch.rescan = true;
            }
        }
        for workspace in refs {
            self.touch(Key::Workspace(workspace), now).batch.refs = true;
        }
        for workspace in indexes {
            self.touch(Key::Workspace(workspace), now).batch.index = true;
            self.watch_tracked(&mut registry, workspace, now);
        }
        for (workspace, paths) in seen {
            self.seen(&mut registry, workspace, paths, now);
        }
    }

    /// Watches the directories of `workspace` in `registry` that hold a
    /// tracked file and aren't watched, as `git add --force` makes an ignored
    /// one do. What goes wrong rides the batch pending at `now`.
    fn watch_tracked(&mut self, registry: &mut Registry, workspace: WorkspaceId, now: Instant) {
        let Some(registration) = registry.workspaces.get_mut(&workspace) else {
            return;
        };
        let repo = self.repo(workspace, registration.generation, &registration.worktree);
        let missing = platform::tracked(repo, &registration.worktree, &registration.holds);
        if missing.is_empty() {
            return;
        }
        if let Some(problem) = registry.watches.hold(&mut registration.holds, missing) {
            self.touch(Key::Workspace(workspace), now).batch.problem = Some(problem);
        }
    }

    /// Takes in `paths` that changed in `workspace`'s worktree, each with
    /// whether its event can mean it appeared, went or was renamed: drops
    /// what git ignores, notes entries that moved in a folder it doesn't,
    /// and watches directories that appeared. What goes wrong rides the batch
    /// pending at `now`.
    ///
    /// A `.gitignore` in a folder git doesn't ignore asks for a rescan, one
    /// that ignores itself too, and the folder is looked at again for
    /// directories its rules let in.
    ///
    /// An ignored entry counts where Linux watches: in the root or a folder
    /// git doesn't ignore, as macOS hears deeper.
    fn seen(
        &mut self,
        registry: &mut Registry,
        workspace: WorkspaceId,
        paths: Vec<(PathBuf, bool)>,
        now: Instant,
    ) {
        let Some(registration) = registry.workspaces.get(&workspace) else {
            return;
        };
        let worktree = registration.worktree.clone();
        let generation = registration.generation;
        let (kept, entries, rules, directories) = {
            let repo = self.repo(workspace, generation, &worktree);
            let mut ignores = repo.and_then(|repo| Ignores::new(repo).ok());
            let mut ignored = |path: &Path, is_dir: bool| {
                ignores
                    .as_mut()
                    .is_some_and(|ignores| ignores.ignores(path, is_dir))
            };
            let mut kept = Vec::new();
            let mut entries = false;
            let mut rules = false;
            let mut directories = Vec::new();
            for (path, moved) in paths {
                let full = worktree.join(&path);
                let is_dir = fs::symlink_metadata(&full).is_ok_and(|meta| meta.is_dir());
                let skipped = ignored(&path, is_dir);
                let mut reached =
                    || !skipped || path.parent().is_none_or(|parent| !ignored(parent, true));
                if moved && !entries {
                    entries = reached();
                }
                if path.file_name().is_some_and(|name| name == ".gitignore") && reached() {
                    rules = true;
                    directories.extend(full.parent().map(Path::to_path_buf));
                }
                if skipped {
                    continue;
                }
                if is_dir {
                    directories.push(full);
                }
                kept.push(path);
            }
            (
                kept,
                entries,
                rules,
                platform::created(repo, &worktree, &directories),
            )
        };
        let problem = match registry.workspaces.get_mut(&workspace) {
            Some(registration) if !directories.is_empty() => {
                registry.watches.hold(&mut registration.holds, directories)
            }
            _ => None,
        };
        if kept.is_empty() && !entries && !rules && problem.is_none() {
            return;
        }
        let batch = &mut self.touch(Key::Workspace(workspace), now).batch;
        batch.entries |= entries;
        batch.problem = problem.or(batch.problem);
        for path in kept {
            batch.add(path);
        }
        batch.rescan |= rules;
    }

    /// `workspace`'s repository as of `generation`, opened on this thread.
    fn repo(
        &mut self,
        workspace: WorkspaceId,
        generation: u64,
        worktree: &Path,
    ) -> Option<&gix::Repository> {
        if self
            .repos
            .get(&workspace)
            .is_none_or(|(opened, _)| *opened != generation)
        {
            match read::open(worktree) {
                Ok(repo) => {
                    self.repos.insert(workspace, (generation, repo));
                }
                Err(error) => {
                    tracing::warn!(%error, %workspace, "couldn't read a Workspace's ignore rules");
                    self.repos.remove(&workspace);
                }
            }
        }
        self.repos.get(&workspace).map(|(_, repo)| repo)
    }

    fn touch(&mut self, key: Key, now: Instant) -> &mut Pending {
        self.pending
            .entry(key)
            .and_modify(|pending| pending.last = now)
            .or_insert_with(|| Pending {
                first: now,
                last: now,
                batch: Batch::default(),
            })
    }

    /// Hands over every batch that has settled by `now`.
    fn flush(&mut self, now: Instant) {
        let settled: Vec<Key> = self
            .pending
            .iter()
            .filter(|(_, pending)| pending.deadline() <= now)
            .map(|(key, _)| *key)
            .collect();
        if settled.is_empty() {
            return;
        }
        let registry = lock(&self.registry);
        for key in settled {
            let Some(pending) = self.pending.remove(&key) else {
                continue;
            };
            match key {
                Key::Config => self.ticks.send_modify(|tick| *tick = tick.wrapping_add(1)),
                Key::Workspace(workspace) => {
                    if let Some(registration) = registry.workspaces.get(&workspace) {
                        (registration.sink)(pending.batch);
                    }
                }
            }
        }
        self.repos.retain(|workspace, (generation, _)| {
            registry
                .workspaces
                .get(workspace)
                .is_some_and(|registration| registration.generation == *generation)
        });
    }
}

/// Whether an event of `kind` can mean an entry appeared, went or was
/// renamed: an edit doesn't.
const fn moves_entries(kind: EventKind) -> bool {
    matches!(
        kind,
        EventKind::Any
            | EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Name(_))
    )
}

/// The event, if it can mean a change: reads don't.
fn keep(event: notify::Result<Event>) -> Option<Event> {
    match event {
        Ok(event) if event.need_rescan() => Some(event),
        Ok(event) => (!matches!(
            event.kind,
            EventKind::Access(access) if access != AccessKind::Close(AccessMode::Write)
        ))
        .then_some(event),
        Err(error) => {
            tracing::warn!(%error, "the file watcher failed");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::Duration;

    use ensemblr_core::WorkspaceId;
    use notify::RecursiveMode;
    use tokio::sync::watch;

    use super::{Batch, Watch};
    use crate::git::WorkspaceGit;
    use crate::git::read::tests::git;
    use crate::stats::tests::repo;

    const QUIET_ENOUGH: Duration = Duration::from_millis(600);

    fn workspace(n: u8) -> WorkspaceId {
        format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
            .parse()
            .unwrap()
    }

    struct Watching {
        watch: Watch,
        _config: tempfile::TempDir,
    }

    fn watching() -> Watching {
        let config = tempfile::tempdir().unwrap();
        let config_dir = config.path().canonicalize().unwrap();
        let (watch, start) = Watch::prepare(&config_dir, watch::channel(0).0, true).unwrap();
        start.send(()).unwrap();
        Watching {
            watch,
            _config: config,
        }
    }

    fn open(watch: &Watch, id: WorkspaceId, git: &WorkspaceGit) -> mpsc::Receiver<Batch> {
        let (sender, batches) = mpsc::channel();
        watch
            .open(id, git, Box::new(move |batch| sender.send(batch).unwrap()))
            .unwrap();
        batches
    }

    /// The next batch that names `path`, or panics.
    fn naming(batches: &mpsc::Receiver<Batch>, path: &str) -> Batch {
        loop {
            let batch = batches
                .recv_timeout(crate::PATIENCE)
                .expect("no batch came");
            if batch.paths.contains(Path::new(path)) {
                return batch;
            }
        }
    }

    /// The one stream macOS has restarts to watch another worktree.
    #[cfg(target_os = "macos")]
    #[test]
    fn watching_another_workspace_has_the_open_ones_worked_out_again() {
        let (first, second) = (repo("bach"), repo("liszt"));
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &first.git);

        let others = open(&watching.watch, workspace(2), &second.git);

        let batch = batches
            .recv_timeout(crate::PATIENCE)
            .expect("no batch came");
        assert!(batch.rescan && batch.refs);
        assert!(others.recv_timeout(QUIET_ENOUGH).is_err());
    }

    #[test]
    fn editing_a_file_sends_its_path() {
        let repo = repo("bach");
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        fs::write(repo.git.worktree.join("a.txt"), "edited\n").unwrap();

        let batch = naming(&batches, "a.txt");
        assert!(!batch.refs && !batch.rescan);
    }

    #[test]
    fn a_new_file_moves_the_entries() {
        let repo = repo("bach");
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        fs::write(repo.git.worktree.join("new.txt"), "new\n").unwrap();

        assert!(naming(&batches, "new.txt").entries);
    }

    #[test]
    fn an_ignored_folder_appearing_moves_the_entries_but_names_nothing() {
        let repo = repo("bach");
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        fs::create_dir(repo.git.worktree.join("target")).unwrap();

        let batch = batches
            .recv_timeout(crate::PATIENCE)
            .expect("no batch came");
        assert!(batch.entries);
        assert!(batch.paths.is_empty(), "git ignores it: {:?}", batch.paths);
    }

    #[test]
    fn writes_in_ignored_trees_and_git_objects_send_nothing() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        fs::create_dir_all(worktree.join("node_modules/pkg")).unwrap();
        fs::create_dir_all(worktree.join("target/debug")).unwrap();
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        fs::write(worktree.join("node_modules/pkg/index.js"), "x\n").unwrap();
        fs::write(worktree.join("target/debug/out"), "x\n").unwrap();
        fs::create_dir_all(worktree.join("target/release")).unwrap();
        fs::create_dir_all(repo.root.join(".git/objects/ff")).unwrap();
        fs::write(repo.root.join(".git/objects/ff/00"), "x\n").unwrap();
        fs::write(repo.root.join(".git/index.lock"), "x\n").unwrap();

        assert_eq!(batches.recv_timeout(QUIET_ENOUGH).ok(), None);
    }

    /// Waits for a batch of `batches` that `wanted` takes, or panics.
    fn until(batches: &mpsc::Receiver<Batch>, wanted: impl Fn(&Batch) -> bool) {
        while !wanted(
            &batches
                .recv_timeout(crate::PATIENCE)
                .expect("no batch came"),
        ) {}
    }

    #[test]
    fn a_gitignore_that_ignores_itself_still_asks_for_a_rescan() {
        let repo = repo("bach");
        let folder = repo.git.worktree.join("sub");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join(".gitignore"), ".gitignore\n").unwrap();
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        fs::write(folder.join(".gitignore"), ".gitignore\n*.log\n").unwrap();

        until(&batches, |batch| batch.rescan);
    }

    #[test]
    fn a_gitignore_in_a_folder_another_one_let_in_asks_for_a_rescan() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        fs::create_dir(worktree.join("target")).unwrap();
        fs::write(worktree.join("target/a.log"), "a\n").unwrap();
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        fs::write(worktree.join(".gitignore"), "node_modules/\n").unwrap();
        assert!(naming(&batches, ".gitignore").rescan);
        fs::write(worktree.join("target/.gitignore"), "*.log\n").unwrap();

        assert!(naming(&batches, "target/.gitignore").rescan);
    }

    #[test]
    fn a_file_force_added_after_opening_is_watched() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        fs::create_dir(worktree.join("target")).unwrap();
        fs::write(worktree.join("target/keep.txt"), "kept\n").unwrap();
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        git(worktree, &["add", "--force", "target/keep.txt"]);
        until(&batches, |batch| batch.index);
        fs::write(worktree.join("target/keep.txt"), "edited\n").unwrap();

        naming(&batches, "target/keep.txt");
    }

    #[test]
    fn a_file_force_added_in_a_recreated_folder_is_watched() {
        let repo = repo("bach");
        let worktree = &repo.git.worktree;
        fs::create_dir(worktree.join("target")).unwrap();
        fs::write(worktree.join("target/keep.txt"), "kept\n").unwrap();
        git(worktree, &["add", "--force", "target/keep.txt"]);
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        git(worktree, &["rm", "--quiet", "--cached", "target/keep.txt"]);
        until(&batches, |batch| batch.index);
        fs::remove_dir_all(worktree.join("target")).unwrap();
        fs::create_dir(worktree.join("target")).unwrap();
        fs::write(worktree.join("target/keep.txt"), "again\n").unwrap();
        until(&batches, |batch| batch.entries);
        git(worktree, &["add", "--force", "target/keep.txt"]);
        until(&batches, |batch| batch.index);
        fs::write(worktree.join("target/keep.txt"), "edited\n").unwrap();

        naming(&batches, "target/keep.txt");
    }

    #[test]
    fn a_folder_that_went_takes_its_watches_out_of_the_holds() {
        let repo = repo("bach");
        let worktree = repo.git.worktree.canonicalize().unwrap();
        let watching = watching();
        let _batches = open(&watching.watch, workspace(1), &repo.git);
        let gone = worktree.join("target");
        let below = gone.join("debug");
        fs::create_dir_all(&below).unwrap();
        let mut registry = super::lock(&watching.watch.registry);
        let registry = &mut *registry;
        let holds = &mut registry.workspaces.get_mut(&workspace(1)).unwrap().holds;
        let wanted = [&gone, &below].map(|path| (path.clone(), RecursiveMode::NonRecursive));
        assert_eq!(registry.watches.hold(holds, wanted.to_vec()), None);

        registry.forget_watches(workspace(1), &gone);

        let holds = &registry.workspaces[&workspace(1)].holds;
        for path in [&gone, &below] {
            assert!(!holds.contains(path) && !registry.watches.held.contains_key(path));
        }
        assert!(!holds.is_empty());
    }

    #[test]
    fn a_commit_sends_a_ref_batch() {
        let repo = repo("bach");
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        fs::write(repo.git.worktree.join("a.txt"), "edited\n").unwrap();
        git(
            &repo.git.worktree,
            &["commit", "--quiet", "--all", "--message", "edit"],
        );

        while !batches
            .recv_timeout(crate::PATIENCE)
            .expect("no batch came")
            .refs
        {}
    }

    #[test]
    fn the_first_ref_of_a_remote_never_fetched_sends_a_ref_batch() {
        let repo = repo("bach");
        fs::remove_dir_all(repo.root.join(".git/refs/remotes")).unwrap();
        let watching = watching();
        let batches = open(&watching.watch, workspace(1), &repo.git);

        git(
            &repo.git.worktree,
            &["update-ref", "refs/remotes/origin/bach", "HEAD"],
        );

        while !batches
            .recv_timeout(crate::PATIENCE)
            .expect("no batch came")
            .refs
        {}
    }

    #[test]
    fn workspaces_of_one_project_share_its_git_directory() {
        let repo = repo("bach");
        let other = repo.root.parent().unwrap().join("handel");
        git(
            &repo.root,
            &[
                "worktree",
                "add",
                "--quiet",
                "-b",
                "handel",
                other.to_str().unwrap(),
                "main",
            ],
        );
        let second = WorkspaceGit {
            worktree: other,
            git_dir: repo.root.join(".git/worktrees/handel"),
            ..repo.git.clone()
        };
        let refs = repo.root.join(".git/refs").canonicalize().unwrap();
        let holders = |watch: &Watch| {
            super::lock(&watch.registry)
                .watches
                .held
                .get(&refs)
                .copied()
        };
        let watching = watching();
        let first = open(&watching.watch, workspace(1), &repo.git);
        let _second = open(&watching.watch, workspace(2), &second);
        assert_eq!(holders(&watching.watch), Some(2));

        watching.watch.close(workspace(1));
        assert_eq!(holders(&watching.watch), Some(1));
        git(
            &second.worktree,
            &["commit", "--quiet", "--allow-empty", "--message", "e"],
        );
        assert_eq!(
            first.recv_timeout(QUIET_ENOUGH).ok(),
            None,
            "closed means no batches"
        );

        watching.watch.close(workspace(2));
        assert_eq!(holders(&watching.watch), None);
    }
}
