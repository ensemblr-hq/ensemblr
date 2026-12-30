//! `config.json`'s service and the one writer of the file in the daemon
//! (phase 15, Builder A; phase 4 read it only).
//!
//! The service keeps the last good copy, the file's state, a revision and
//! the subscribers. The watcher's ticks for `config.json`'s directory are
//! debounced here once more ([`DEBOUNCE`]); then the file is read, hashed
//! and, if the hash moved, parsed and published as `config_changed`. The
//! daemon's own write sets the hash first, so its echo is dropped and each
//! write is published once. A file that doesn't parse keeps the last good
//! values and is never written (ADR 0107).
//!
//! [`patch`] applies changes a key at a time, under one lock, atomically
//! (`write`). Phase 12's `update_app_settings` goes through
//! [`patch_as_agent`], never a writer of its own.

pub(crate) mod write;

use std::hash::{BuildHasher as _, BuildHasherDefault, DefaultHasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::resolve::{Resolved, Source, resolve, setting_at, value_at};
use ensemblr_core::config::spec::{AgentAccess, SettingId};
use ensemblr_core::config::{self, Loaded, UserConfig};
use ensemblr_core::root::RootInfo;
use ensemblr_protocol::settings::{
    ConfigDiagnostic, ConfigSnapshot, FileState, SettingsFailure, SettingsResponse, SettingsUpdate,
};
use ensemblr_protocol::{Failure, RequestId, Response, Update};
use serde_json::Value;

use crate::config::Config;
use crate::outbox::{ConnectionId, Follower, Subscriber, unfollow};
use crate::shared::Shared;
use crate::state::lock;

/// How long the file must be quiet after a tick before it is read: an
/// editor's save is several events.
const DEBOUNCE: Duration = Duration::from_millis(150);

/// How long a subscriber whose queue was full waits for its next try.
const RETRY: Duration = Duration::from_millis(150);

/// The config service's state: the last good config with its raw value,
/// the file's state and hash, the revision, the root, the subscribers, and
/// the lock every write holds.
#[derive(Debug)]
pub(crate) struct Service {
    path: PathBuf,
    now: Mutex<Now>,
    /// Held across a patch.
    pub(crate) writing: tokio::sync::Mutex<()>,
}

/// What the service knows now.
#[derive(Debug)]
struct Now {
    /// The last copy that parsed; the defaults while there was none.
    good: Loaded,
    file: FileState,
    /// The bytes last seen: `None` before the first read.
    seen: Option<Seen>,
    revision: u64,
    last_good_at_ms: Option<u64>,
    root: RootInfo,
    subscribers: Vec<Follower>,
    /// A retry flush is on its way.
    planned: bool,
}

/// The file's bytes, as far as noticing a change goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    Missing,
    Bytes(u64),
}

impl Service {
    /// The service for a daemon run with `config`; it reads nothing until
    /// [`follow`] runs. The root is the configured one until then.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            path: config.places.config_file(),
            now: Mutex::new(Now {
                good: defaults(),
                file: FileState::Missing,
                seen: None,
                revision: 0,
                last_good_at_ms: None,
                root: RootInfo {
                    path: config.places.root.clone(),
                    source: ensemblr_core::root::RootSource::Default,
                },
                subscribers: Vec::new(),
                planned: false,
            }),
            writing: tokio::sync::Mutex::new(()),
        }
    }

    /// The root in use.
    pub(crate) fn root(&self) -> RootInfo {
        lock(&self.now).root.clone()
    }
}

/// Returns the effective update preference in `loaded`. An unreadable
/// schema or an invalid preference with no usable override leaves it off.
fn update_preference(loaded: &Loaded) -> bool {
    if loaded.diagnostics.iter().any(|note| {
        matches!(
            note.path.as_str(),
            "$" | "$.schemaVersion" | "$.app" | "$.app.general"
        )
    }) {
        return false;
    }
    let Some(setting) = resolve(loaded)
        .into_iter()
        .find(|setting| setting.id == SettingId::AutomaticUpdates)
    else {
        return false;
    };
    if setting.source == Source::BuiltIn {
        let raw = &loaded.raw;
        return raw.pointer("/app/general/automaticUpdates").is_none()
            && (!setting.locked
                || raw
                    .pointer("/managed/values/general/automaticUpdates")
                    .is_none());
    }
    setting.value == Value::Bool(true)
}

/// Reads the automatic update preference at `path` before startup
/// recovery. Only a usable config or an absent file may enable updates.
pub(crate) fn startup_updates_enabled(path: &Path) -> bool {
    read_loaded(path).is_some_and(|loaded| update_preference(&loaded))
}

/// Every setting as the last good copy resolves it.
pub(crate) fn resolved(shared: &Shared) -> Vec<Resolved> {
    resolve(&lock(&shared.settings.config.now).good)
}

/// An empty file's config: every built-in value.
fn defaults() -> Loaded {
    Loaded {
        config: UserConfig::default(),
        raw: Value::Object(serde_json::Map::new()),
        diagnostics: Vec::new(),
    }
}

/// Opens a config subscription → `ConfigSubscribed`, then `config_changed`
/// updates.
#[expect(
    clippy::unnecessary_wraps,
    reason = "settings_ops answers every subscription with a Result"
)]
pub(crate) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Result<Response, Failure> {
    let service = &shared.settings.config;
    let mut now = lock(&service.now);
    now.subscribers.push(Follower {
        subscriber,
        dirty: false,
    });
    Ok(Response::Settings(SettingsResponse::ConfigSubscribed {
        snapshot: Box::new(snapshot(&service.path, &now)),
    }))
}

/// Ends `subscription` on `connection`, if it is a config subscription.
/// Whether it was.
pub(crate) fn unsubscribe(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let mut now = lock(&shared.settings.config.now);
    unfollow(&mut now.subscribers, connection, subscription)
}

/// Ends every config subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Arc<Shared>, connection: ConnectionId) {
    lock(&shared.settings.config.now)
        .subscribers
        .retain(|follower| follower.subscriber.connection() != connection);
}

/// Applies `changes` from the user, all or none: the new revision. Reloads
/// from disk so a more recent editor save wins.
///
/// # Errors
///
/// `settings_unparseable` for a file that doesn't parse, whose bytes stay
/// as they were; `setting_locked`, `invalid_setting`,
/// `config_changed_on_disk`, `write_failed`.
pub(crate) async fn patch(
    shared: &Arc<Shared>,
    changes: Vec<ConfigChange>,
) -> Result<u64, Failure> {
    let service = &shared.settings.config;
    let _writing = service.writing.lock().await;
    let path = service.path.clone();
    let written = tokio::task::spawn_blocking(move || write::patch(&path, &changes))
        .await
        .map_err(|_| Failure::Internal)??;
    match written {
        Some(_) => {
            let shared = Arc::clone(shared);
            tokio::task::spawn_blocking(move || reload(&shared))
                .await
                .map_err(|_| Failure::Internal)
        }
        None => Ok(lock(&service.now).revision),
    }
}

/// [`patch`] for an agent, through phase 12's `update_app_settings`: a
/// change to a setting whose `AgentAccess` isn't `ReadWrite` is refused
/// with `setting_not_writable`, and nothing is written.
///
/// # Errors
///
/// As [`patch`], and `setting_not_writable`.
pub(crate) async fn patch_as_agent(
    shared: &Arc<Shared>,
    changes: Vec<ConfigChange>,
) -> Result<u64, Failure> {
    if let Some(refused) = changes.iter().find(|change| !agent_may_write(change.id)) {
        return Err(Failure::Settings(SettingsFailure::SettingNotWritable {
            id: refused.id,
        }));
    }
    patch(shared, changes).await
}

/// Whether an agent may change `id` (phase 12 row 52): never the compute
/// queue, the read-only tool lists, the environment or the executables.
fn agent_may_write(id: SettingId) -> bool {
    id.spec()
        .is_some_and(|spec| spec.agent == AgentAccess::ReadWrite)
}

/// The wizard is done: `app.onboarding.completedAt` becomes now, by the
/// daemon's clock, through [`patch`].
///
/// # Errors
///
/// As [`patch`].
pub(crate) async fn finish_onboarding(shared: &Arc<Shared>) -> Result<(), Failure> {
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    patch(
        shared,
        vec![ConfigChange {
            id: SettingId::OnboardingCompletedAt,
            value: Some(Value::String(now)),
        }],
    )
    .await
    .map(drop)
}

/// The config at `path`: the defaults when there is no file, `None` when it
/// can't be read or doesn't parse, so the caller keeps what it had.
pub(crate) fn read(path: &Path) -> Option<UserConfig> {
    read_loaded(path).map(|loaded| loaded.config)
}

/// Parses the file at `path`, yielding defaults for an absent file or
/// `None` if the read or parse failed.
fn read_loaded(path: &Path) -> Option<Loaded> {
    let text = match read_file(path) {
        Ok(Some(text)) => text,
        Ok(None) => return Some(defaults()),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't read config.json; keeping the last good copy");
            return None;
        }
    };
    match config::parse(&text) {
        Ok(loaded) => Some(loaded),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "keeping the last good config.json");
            None
        }
    }
}

/// Reads the text at `path`. Returns `None` only when the directory entry
/// is absent, so a dangling symlink leaves updates disabled.
///
/// # Errors
///
/// Returns any read error for a path whose absence wasn't confirmed.
fn read_file(path: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match std::fs::symlink_metadata(path) {
                Err(missing) if missing.kind() == io::ErrorKind::NotFound => Ok(None),
                _ => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

/// Reads `config.json` now, then again after every quiet spell of the
/// watcher's ticks, until the daemon stops; and settles the root.
pub(crate) fn follow(shared: &Arc<Shared>) {
    crate::root::started(shared);
    reload(shared);
    let weak: Weak<Shared> = Arc::downgrade(shared);
    let mut changes = shared.live.config_changes();
    let task = tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            // Debounce: wait until the ticks stop for a while.
            loop {
                tokio::select! {
                    ticked = changes.changed() => if ticked.is_err() { return },
                    () = tokio::time::sleep(DEBOUNCE) => break,
                }
            }
            let Some(shared) = weak.upgrade() else {
                return;
            };
            let reading = Arc::clone(&shared);
            let _done = tokio::task::spawn_blocking(move || reload(&reading)).await;
        }
    });
    shared.state.keep_task(task.abort_handle());
}

/// Reads the file and takes it in, if it changed: the watcher's ticks,
/// "Check again" on Settings' banner for a file that doesn't parse, and
/// each patch once written. Reads under the config lock so a concurrent
/// read can't publish stale bytes. Returns the revision.
pub(crate) fn reload(shared: &Arc<Shared>) -> u64 {
    let service = &shared.settings.config;
    let path = &service.path;
    let now = lock(&service.now);
    match read_file(path) {
        Ok(text) => take_held(shared, now, text.as_deref()),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't read config.json; keeping what it was");
            shared.updates.set_enabled(false);
            now.revision
        }
    }
}

/// Takes in the file's `text` (`None`: there is none), with the lock on
/// what is now held: a change is parsed, kept, handed to the daemon's
/// readers and published; the same bytes again, such as the echo of the
/// daemon's own write, are dropped. The revision now.
fn take_held(shared: &Arc<Shared>, mut now: MutexGuard<'_, Now>, text: Option<&str>) -> u64 {
    let service = &shared.settings.config;
    let seen = text.map_or(Seen::Missing, |text| Seen::Bytes(hash(text.as_bytes())));
    if now.seen == Some(seen) {
        shared.updates.set_enabled(updates_enabled(&now));
        return now.revision;
    }
    now.seen = Some(seen);
    match text.map(config::parse) {
        None => {
            now.good = defaults();
            now.file = FileState::Missing;
        }
        Some(Ok(loaded)) => {
            for diagnostic in &loaded.diagnostics {
                tracing::warn!(%diagnostic, path = %service.path.display(), "config.json");
            }
            now.good = loaded;
            now.file = FileState::Parsed;
            now.last_good_at_ms = Some(now_ms());
        }
        Some(Err(unparseable)) => {
            tracing::warn!(error = %unparseable, path = %service.path.display(), "keeping the last good config.json");
            now.file = FileState::Unparseable {
                line: unparseable.line,
                column: unparseable.column,
            };
        }
    }
    shared.updates.set_enabled(updates_enabled(&now));
    let remembered = crate::memory::on(shared);
    shared.state.set_user_config(now.good.config.clone());
    crate::terminals::config_changed(shared);
    if !remembered {
        crate::memory::import::start(shared);
    }
    if remembered != crate::memory::on(shared) {
        crate::memory::changed(shared);
    }
    publish(shared, &mut now)
}

/// Whether the settings in use came from the user: a `config.json` that
/// parsed at least once, or one that isn't there. Until then they are the
/// defaults standing in for a file that doesn't parse.
pub(crate) fn known(shared: &Shared) -> bool {
    let now = lock(&shared.settings.config.now);
    now.last_good_at_ms.is_some() || !matches!(now.file, FileState::Unparseable { .. })
}

/// Whether the current read in `now` allows automatic updates.
fn updates_enabled(now: &Now) -> bool {
    matches!(now.file, FileState::Parsed | FileState::Missing) && update_preference(&now.good)
}

/// The root changed: subscribers hear of it with the config.
pub(crate) fn set_root(shared: &Arc<Shared>, root: RootInfo) {
    let service = &shared.settings.config;
    let mut now = lock(&service.now);
    if now.root != root {
        now.root = root;
        publish(shared, &mut now);
    }
}

/// A new revision, sent to every subscriber. A client whose queue is full
/// keeps the latest state to hear and gets it
/// from a retry [`RETRY`] later, the outbox's contract.
fn publish(shared: &Arc<Shared>, now: &mut Now) -> u64 {
    now.revision += 1;
    for follower in &mut now.subscribers {
        follower.dirty = true;
    }
    send_dirty(&shared.settings.config.path, now);
    plan(Arc::downgrade(shared), now);
    now.revision
}

/// Sends the snapshot of `path` as `now` holds it to every subscriber that
/// hasn't heard it; a full queue stays dirty and a gone client is forgotten.
fn send_dirty(path: &Path, now: &mut Now) {
    if !now.subscribers.iter().any(|follower| follower.dirty) {
        return;
    }
    let update = Update::Settings(SettingsUpdate::ConfigChanged {
        snapshot: Box::new(snapshot(path, now)),
    });
    now.subscribers
        .retain_mut(|follower| follower.retell(|| update.clone()));
}

/// Plans one retry [`RETRY`] from now, unless one is planned or nobody
/// waits for one.
fn plan(shared: Weak<Shared>, now: &mut Now) {
    let waiting = now.subscribers.iter().any(|follower| follower.dirty);
    crate::outbox::plan_once(shared, RETRY, (&mut now.planned, waiting), retry);
}

/// The planned retry: the snapshot as it is now, same revision.
fn retry(shared: &Arc<Shared>) {
    let service = &shared.settings.config;
    let mut now = lock(&service.now);
    now.planned = false;
    send_dirty(&service.path, &mut now);
    plan(Arc::downgrade(shared), &mut now);
}

/// What a subscriber gets.
fn snapshot(path: &Path, now: &Now) -> ConfigSnapshot {
    let raw = &now.good.raw;
    ConfigSnapshot {
        revision: now.revision,
        path: path.to_owned(),
        file: now.file,
        last_good_at_ms: now.last_good_at_ms,
        values: resolve(&now.good),
        diagnostics: now
            .good
            .diagnostics
            .iter()
            .map(|diagnostic| ConfigDiagnostic {
                setting: setting_at(&diagnostic.path),
                found: value_at(raw, &diagnostic.path).cloned(),
                diagnostic: diagnostic.clone(),
            })
            .collect(),
        root: now.root.clone(),
    }
}

fn hash(bytes: &[u8]) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(bytes)
}

/// Now, in ms since the epoch.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests;
