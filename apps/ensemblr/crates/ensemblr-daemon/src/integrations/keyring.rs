//! Builder A: the one secret store, opened once (plan §2.2). With
//! [`StoreChoice::Os`] it is the OS keyring; when that doesn't answer,
//! every write is refused with `keyring_unavailable` until the user accepts
//! the weaker file store (`integrations_meta.secret_store = weak`, then
//! `Store::open_weak` under the data folder). Reads go through an
//! in-memory cache, dropped on every write, so a launch with twenty
//! Secret rows asks D-Bus nothing after the first.
//!
//! The frozen surface the other parts use: [`Keyring::get`],
//! [`Keyring::set`], [`Keyring::delete`], [`Keyring::delete_prefix`] and
//! [`Keyring::state`]. The store opens as the daemon starts, in the
//! background; a call made before it has waits for it.
//!
//! A store that didn't open isn't given up on: a daemon started with the
//! session often asks before the Secret Service answers. The next call
//! that needs it opens it again, one attempt at a time and at most every
//! [`RETRY_AFTER`]; a keyring the user left locked is asked again at most
//! every [`RETRY_LOCKED_AFTER`], or at once when the user asks
//! ([`Keyring::retry`]). An attempt runs on its own task and a call waits
//! for it [`ATTEMPT_WAIT`] at most, so an unlock prompt nobody answers
//! never holds a launch. A read that finds the keyring's session gone, as
//! a restarted Secret Service leaves it, opens it again and reads once
//! more. On Linux the Secret Service coming up on the session bus opens it
//! too (`late`). Nothing polls: each attempt follows a call or the service
//! coming up (ADR 0108).

#[cfg(any(test, target_os = "linux"))]
pub(crate) mod late;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use ensemblr_core::product::Product;
use ensemblr_core::setup::{CheckProblem, CheckState, Fix, SettingsPane};
use ensemblr_protocol::{Failure, IntegrationsFailure, KeyringProblem, KeyringState};
use ensemblr_secrets::{Key, Secret, Store, StoreError, StoreKind};
use tokio::sync::watch;
use tokio::time::Instant;

use super::StoreChoice;
use crate::config::Config;
use crate::setup::Outcome;
use crate::shared::Shared;
use crate::state::lock;

/// The weaker file store's folder, under the data folder.
const WEAK_DIR: &str = "secrets";

/// `integrations_meta`'s key for the store the user chose.
const STORE_KEY: &str = "secret_store";

/// Its value once the user accepted the weaker file store.
const WEAK: &str = "weak";

/// How long after one attempt to open the store ended the next may start.
const RETRY_AFTER: Duration = Duration::from_secs(2);

/// The same for a keyring the user left locked: asking again shows its
/// unlock prompt again.
const RETRY_LOCKED_AFTER: Duration = Duration::from_secs(60);

/// How long a call waits for an attempt to open the store: one that
/// answers opens in milliseconds, one that prompts can take minutes.
const ATTEMPT_WAIT: Duration = Duration::from_secs(3);

/// How long the user's own retry waits: they are there for the prompt.
const RETRY_WAIT: Duration = Duration::from_secs(30);

/// A store that opened, or why it didn't.
type Held = Result<Arc<Store>, StoreError>;

/// The store, or why there is none. A clone is the same store.
#[derive(Debug, Clone)]
pub(crate) struct Keyring {
    inner: Arc<Inner>,
    /// Never opens the store again: see [`Keyring::quiet`].
    quiet: bool,
}

/// The values read, and how many writes there have been: a read that
/// raced a write isn't kept.
#[derive(Debug, Default)]
struct Cache {
    values: HashMap<Key, Option<Secret>>,
    writes: u64,
}

impl Cache {
    /// Forgets the keys `forget` names, as a write does.
    fn write(&mut self, forget: &impl Fn(&Key) -> bool) {
        self.writes = self.writes.wrapping_add(1);
        self.values.retain(|key, _| !forget(key));
    }
}

/// How the store opens, again after it didn't.
#[derive(Debug, Clone)]
enum Opener {
    /// The OS keyring for the given build.
    Os(Product),
    /// The weaker file store the user accepted.
    Weak,
    /// Each attempt takes the next of these, `None` an unlock prompt
    /// dismissed after [`DISMISSED_AFTER`]; none left is no keyring.
    #[cfg(test)]
    Scripted(Script),
}

/// How long a scripted unlock prompt is up before it is dismissed: longer
/// than any wait.
#[cfg(test)]
const DISMISSED_AFTER: Duration = Duration::from_hours(1);

/// What each scripted attempt to open answers; `None` is an unlock prompt
/// dismissed after [`DISMISSED_AFTER`].
#[cfg(test)]
type Script = Arc<Mutex<std::collections::VecDeque<Option<Result<Store, StoreError>>>>>;

impl Opener {
    /// Opens the configured store, using `weak_dir` for the file store.
    async fn open(&self, weak_dir: &Path) -> Result<Store, StoreError> {
        match self {
            Self::Os(product) => {
                let service = ensemblr_core::product::keyring_service(*product)
                    .map_err(|_| StoreError::Denied)?;
                Store::open(service).await
            }
            Self::Weak => Store::open_weak(weak_dir).await,
            #[cfg(test)]
            Self::Scripted(attempts) => {
                let next = lock(attempts).pop_front();
                match next {
                    Some(Some(answer)) => answer,
                    Some(None) => {
                        tokio::time::sleep(DISMISSED_AFTER).await;
                        Err(StoreError::Locked)
                    }
                    None => Err(StoreError::NoKeyring),
                }
            }
        }
    }
}

/// The attempts to open the store again.
#[derive(Debug)]
struct Attempts {
    /// When the last one ended, or started while it runs; the first open
    /// counts. An unlock prompt can be up for longer than the wait after it.
    last: Instant,
    /// The one running: it says `true` once it has settled.
    running: Option<watch::Receiver<bool>>,
}

#[derive(Debug)]
struct Inner {
    /// The store once it opened, or why it didn't; `None` while opening.
    store: RwLock<Option<Result<Arc<Store>, StoreError>>>,
    /// Whether the first open finished.
    opened: watch::Sender<bool>,
    /// Counts the changes of which store answers, or why none does: the
    /// Integrations feed follows it.
    generation: watch::Sender<u64>,
    /// How the store opens again; `None` for memory, which always answers.
    opener: Mutex<Option<Opener>>,
    /// One attempt to open again at a time, and when the last one started.
    attempts: Mutex<Attempts>,
    /// Every value read this run, by key; `None` for none.
    cache: Mutex<Cache>,
    /// Serializes reads with writes whose metadata must commit or be
    /// compensated, so no caller observes their provisional value.
    changes: tokio::sync::Mutex<()>,
    /// Where the weaker file store goes.
    weak_dir: PathBuf,
}

impl Keyring {
    #[cfg(test)]
    pub(crate) async fn change_barrier(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.inner.changes.lock().await
    }

    /// The store `config` asks for: memory at once, the OS keyring or the
    /// accepted file store opening in the background.
    pub(crate) fn new(config: &Config) -> Self {
        let memory = config.integrations.secret_store == StoreChoice::Memory;
        let opener = (!memory).then(|| {
            if accepted_weak(&config.places.database()) {
                Opener::Weak
            } else {
                Opener::Os(config.product)
            }
        });
        Self::with(config.places.data_dir.join(WEAK_DIR), opener)
    }

    /// The store `opener` opens, in the background; memory with none.
    fn with(weak_dir: PathBuf, opener: Option<Opener>) -> Self {
        let memory = opener.is_none();
        let inner = Arc::new(Inner {
            store: RwLock::new(memory.then(|| Ok(Arc::new(Store::memory())))),
            opened: watch::channel(memory).0,
            generation: watch::channel(0).0,
            opener: Mutex::new(opener.clone()),
            attempts: Mutex::new(Attempts {
                last: Instant::now(),
                running: None,
            }),
            cache: Mutex::new(Cache::default()),
            changes: tokio::sync::Mutex::new(()),
            weak_dir,
        });
        if let Some(opener) = opener {
            match tokio::runtime::Handle::try_current() {
                Ok(runtime) => {
                    let opening = Arc::clone(&inner);
                    runtime.spawn(async move {
                        let store = opener.open(&opening.weak_dir).await;
                        opening.settle(store);
                    });
                }
                Err(_) => inner.settle(Err(StoreError::NoKeyring)),
            }
        }
        Self {
            inner,
            quiet: false,
        }
    }

    /// The same keyring for work nobody at this Machine asked for: a call
    /// uses the store only while it is open and never opens it again, so it
    /// puts up no prompt (ADR 0259).
    pub(crate) fn quiet(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            quiet: true,
        }
    }

    /// Whether a store is open and serves a call without asking the user to
    /// unlock it. Asking opens and unlocks nothing.
    pub(crate) async fn unlocked(&self) -> bool {
        match self.inner.current() {
            Some(Ok(store)) => !store.is_locked().await,
            _ => false,
        }
    }

    /// Each change of which store answers, or why none does.
    pub(crate) fn changes(&self) -> watch::Receiver<u64> {
        self.inner.generation.subscribe()
    }

    /// Whether a store answers. Unlike [`Keyring::state`], asking opens none.
    pub(crate) fn answers(&self) -> bool {
        matches!(self.inner.current(), Some(Ok(_)))
    }

    /// Which store answers, for the Integrations pane. While the store
    /// still opens, as the daemon starts, there is none yet. One that
    /// didn't open is tried again in the background, as the pane asking is
    /// a call too; when it opens, [`Keyring::changes`] says so.
    pub(crate) fn state(&self) -> KeyringState {
        let store = self.inner.current();
        if let Some(Err(error)) = store {
            drop(self.attempt(error, false));
        }
        match store.as_ref() {
            Some(Ok(store)) => match store.kind() {
                StoreKind::SecretService => KeyringState::SecretService,
                StoreKind::Keychain => KeyringState::Keychain,
                StoreKind::WeakFile => KeyringState::WeakFile,
                StoreKind::Memory => KeyringState::Memory,
            },
            Some(Err(error)) => KeyringState::Unavailable {
                problem: problem(*error),
            },
            None => KeyringState::Unavailable {
                problem: KeyringProblem::NoKeyring,
            },
        }
    }

    /// The store, once it has opened; one that didn't is opened again
    /// when it is due, waiting [`ATTEMPT_WAIT`] for it at most.
    async fn store(&self) -> Result<Arc<Store>, Failure> {
        if !self.quiet {
            return self.reopened(false, ATTEMPT_WAIT).await;
        }
        match self.inner.current() {
            Some(Ok(store)) => Ok(store),
            Some(Err(error)) => Err(refused(error)),
            None => Err(refused(StoreError::NoKeyring)),
        }
    }

    /// Opens the store again now if it isn't open, as the user asked: a
    /// locked keyring shows its unlock prompt again. Waits
    /// [`RETRY_WAIT`] for it at most.
    pub(crate) async fn retry(&self) -> Result<(), Failure> {
        self.reopened(true, RETRY_WAIT).await.map(drop)
    }

    /// The store once it has first opened, else after an attempt to open it
    /// again (`force` skips the wait between attempts), waiting `wait` at
    /// most for that attempt.
    async fn reopened(&self, force: bool, wait: Duration) -> Result<Arc<Store>, Failure> {
        let mut opened = self.inner.opened.subscribe();
        // The sender lives in `inner`, so this ends once it is set.
        drop(opened.wait_for(|opened| *opened).await);
        let error = match self.inner.current() {
            Some(Ok(store)) => return Ok(store),
            Some(Err(error)) => error,
            None => StoreError::NoKeyring,
        };
        if let Some(mut settled) = self.attempt(error, force) {
            drop(tokio::time::timeout(wait, settled.wait_for(|settled| *settled)).await);
        }
        match self.inner.current() {
            Some(Ok(store)) => Ok(store),
            Some(Err(error)) => Err(refused(error)),
            None => Err(refused(StoreError::NoKeyring)),
        }
    }

    /// The attempt to open the store again that runs, or a new one when
    /// it is due after `error` (or `force`d); `None` when none runs.
    fn attempt(&self, error: StoreError, force: bool) -> Option<watch::Receiver<bool>> {
        let runtime = tokio::runtime::Handle::try_current().ok()?;
        let opener = lock(&self.inner.opener).clone()?;
        let mut attempts = lock(&self.inner.attempts);
        // One whose task ended without settling, as a panic would end it,
        // runs no more.
        let running = attempts.running.as_ref();
        if let Some(running) = running.filter(|running| running.has_changed().is_ok()) {
            return Some(running.clone());
        }
        let wait = if error == StoreError::Locked {
            RETRY_LOCKED_AFTER
        } else {
            RETRY_AFTER
        };
        if !force && attempts.last.elapsed() < wait {
            return None;
        }
        let (settled, running) = watch::channel(false);
        attempts.last = Instant::now();
        attempts.running = Some(running.clone());
        drop(attempts);
        let inner = Arc::clone(&self.inner);
        runtime.spawn(async move {
            let answer = Box::pin(opener.open(&inner.weak_dir)).await;
            let answers = answer.is_ok();
            // Only over no store: never over the file store the user just
            // accepted.
            let landed =
                inner.replace_when(answer.map(Arc::new), |held| !matches!(held, Some(Ok(_))));
            if landed && answers {
                tracing::info!("the secret store answers again");
            }
            *lock(&inner.attempts) = Attempts {
                last: Instant::now(),
                running: None,
            };
            settled.send_replace(true);
        });
        Some(running)
    }

    /// Marks an open keyring whose session is gone, which a call answered
    /// with `error`, as not open, so the next call opens it again. Whether
    /// it was one.
    fn lost(&self, store: &Arc<Store>, error: StoreError) -> bool {
        // Only the OS keyring answers a call so; the file store can't.
        if error != StoreError::NoKeyring {
            return false;
        }
        let same = |held: Option<&Held>| matches!(held, Some(Ok(held)) if Arc::ptr_eq(held, store));
        if self.inner.replace_when(Err(error), same) {
            tracing::info!("the keyring's session is gone; it opens again");
        }
        true
    }

    /// The secret under `key`.
    pub(crate) async fn get(&self, key: &Key) -> Result<Option<Secret>, Failure> {
        let _change = self.inner.changes.lock().await;
        self.get_unlocked(key).await
    }

    async fn get_unlocked(&self, key: &Key) -> Result<Option<Secret>, Failure> {
        let writes = {
            let cache = lock(&self.inner.cache);
            if let Some(held) = cache.values.get(key) {
                return Ok(held.clone());
            }
            cache.writes
        };
        let store = self.store().await?;
        let value = match store.get(key).await {
            Err(error) if self.lost(&store, error) => {
                self.store().await?.get(key).await.map_err(refused)?
            }
            read => read.map_err(refused)?,
        };
        let mut cache = lock(&self.inner.cache);
        if cache.writes == writes {
            cache.values.insert(key.clone(), value.clone());
        }
        Ok(value)
    }

    /// Stores `value` under `key`; `label` names it in a keyring browser.
    pub(crate) async fn set(&self, key: &Key, label: &str, value: &Secret) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        self.set_unlocked(key, label, value).await
    }

    async fn set_unlocked(&self, key: &Key, label: &str, value: &Secret) -> Result<(), Failure> {
        let store = self.store().await?;
        self.written(&store, |held| held == key, store.set(key, label, value))
            .await
    }

    /// Removes the secret under `key`.
    ///
    /// # Errors
    ///
    /// Returns a keyring failure if the secret could not be removed.
    pub(crate) async fn delete(&self, key: &Key) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        self.delete_unlocked(key).await
    }

    async fn delete_unlocked(&self, key: &Key) -> Result<(), Failure> {
        let store = self.store().await?;
        self.written(&store, |held| held == key, store.delete(key))
            .await
    }

    /// Removes every secret under `prefix`: how many.
    pub(crate) async fn delete_prefix(&self, prefix: &Key) -> Result<u32, Failure> {
        let _change = self.inner.changes.lock().await;
        self.delete_prefix_unlocked(prefix).await
    }

    /// Deletes secrets under `prefix` except `keep`, returning unit after cleanup.
    /// # Errors
    /// Returns keyring failures; already removed obsolete entries stay removed.
    pub(crate) async fn delete_prefix_except(
        &self,
        prefix: &Key,
        keep: &Key,
    ) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        let entries = self
            .store()
            .await?
            .entries_prefix(prefix)
            .await
            .map_err(refused)?;
        for (key, _) in entries {
            if key != *keep {
                self.delete_unlocked(&key).await?;
            }
        }
        Ok(())
    }

    async fn delete_prefix_unlocked(&self, prefix: &Key) -> Result<u32, Failure> {
        let store = self.store().await?;
        let family = |key: &Key| key.as_str().starts_with(prefix.as_str());
        self.written(&store, family, store.delete_prefix(prefix))
            .await
    }

    /// Stores a value and then commits its metadata. A failed commit puts
    /// the previous value back (or removes a newly created one) before any
    /// other keyring call can observe the provisional value. Uses `key`, `label` and
    /// `value` for the write, and returns the result of `commit` or the keyring operation.
    /// # Errors
    /// Returns keyring or metadata commit failures.
    pub(crate) async fn set_and_commit(
        &self,
        key: &Key,
        label: &str,
        value: &Secret,
        commit: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        let previous = self.get_unlocked(key).await?;
        self.set_unlocked(key, label, value).await?;
        let Err(failure) = commit() else {
            return Ok(());
        };
        let restored = match previous {
            Some(previous) => self.set_unlocked(key, label, &previous).await,
            None => self.delete_unlocked(key).await,
        };
        if let Err(cleanup) = restored {
            tracing::error!(%cleanup, family = key.as_str().split(':').next().unwrap_or("unknown"), "couldn't compensate a metadata write failure");
        }
        Err(failure)
    }

    /// Stores the two `(key, value)` entries in `pair` under `label`, then runs `commit`.
    /// Both old values are restored on failure before other keyring readers proceed.
    /// # Errors
    /// Returns a failed keyring operation or metadata commit.
    pub(crate) async fn set_pair_and_commit(
        &self,
        pair: [(&Key, &Secret); 2],
        label: &str,
        commit: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        let previous = [
            self.get_unlocked(pair[0].0).await?,
            self.get_unlocked(pair[1].0).await?,
        ];
        let outcome = async {
            for (key, value) in pair {
                self.set_unlocked(key, label, value).await?;
            }
            commit()
        }
        .await;
        if outcome.is_err() {
            for ((key, _), previous) in pair.into_iter().zip(previous) {
                let restored = match previous {
                    Some(value) => self.set_unlocked(key, label, &value).await,
                    None => self.delete_unlocked(key).await,
                };
                if let Err(cleanup) = restored {
                    tracing::error!(%cleanup, family = "linear", "couldn't compensate a token pair write");
                }
            }
        }
        outcome
    }

    /// Removes a value before committing its metadata removal. If the
    /// keyring refuses, `commit` is never called and the metadata remains
    /// available for a retry.
    pub(crate) async fn delete_and_commit(
        &self,
        key: &Key,
        label: &str,
        commit: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        let previous = self.get_unlocked(key).await?;
        if let Err(failure) = self.delete_unlocked(key).await {
            if let Some(previous) = previous
                && let Err(cleanup) = self.set_unlocked(key, label, &previous).await
            {
                tracing::error!(%cleanup, family = key.as_str().split(':').next().unwrap_or("unknown"), "couldn't compensate a failed keyring delete");
            }
            return Err(failure);
        }
        let Err(failure) = commit() else {
            return Ok(());
        };
        if let Some(previous) = previous
            && let Err(cleanup) = self.set_unlocked(key, label, &previous).await
        {
            tracing::error!(%cleanup, family = key.as_str().split(':').next().unwrap_or("unknown"), "couldn't compensate a metadata delete failure");
        }
        Err(failure)
    }

    /// Removes a family before committing its metadata removal. If the
    /// keyring refuses, `commit` is never called and the metadata remains
    /// available for a retry.
    pub(crate) async fn delete_prefix_and_commit(
        &self,
        prefix: &Key,
        commit: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        let previous = self
            .store()
            .await?
            .entries_prefix(prefix)
            .await
            .map_err(refused)?;
        if let Err(failure) = self.delete_prefix_unlocked(prefix).await {
            self.restore_family(&previous, "failed keyring family delete")
                .await;
            return Err(failure);
        }
        let Err(failure) = commit() else {
            return Ok(());
        };
        self.restore_family(&previous, "metadata family delete failure")
            .await;
        Err(failure)
    }

    /// Restores `previous` keys and values in this keyring, logging failed compensation
    /// under the operation classification `why`. Returns nothing.
    async fn restore_family(&self, previous: &[(Key, Secret)], why: &str) {
        for (key, value) in previous {
            if let Err(cleanup) = self.set_unlocked(key, key.as_str(), value).await {
                tracing::error!(%cleanup, family = key.as_str().split(':').next().unwrap_or("unknown"), %why, "couldn't compensate a family delete");
            }
        }
    }

    /// Runs `write`, forgetting what the cache holds of the keys `keys`
    /// names before and after it, so no read that raced it is kept.
    async fn written<T>(
        &self,
        store: &Arc<Store>,
        keys: impl Fn(&Key) -> bool,
        write: impl Future<Output = Result<T, StoreError>>,
    ) -> Result<T, Failure> {
        lock(&self.inner.cache).write(&keys);
        let written = write.await;
        lock(&self.inner.cache).write(&keys);
        written.map_err(|error| {
            self.lost(store, error);
            refused(error)
        })
    }

    /// Opens the weaker file store, as the user accepted, and keeps using
    /// it from now on, this run and the next. A keyring that answers is
    /// kept: its secrets stay where they are.
    pub(crate) async fn accept_weak(&self, shared: &Shared) -> Result<(), Failure> {
        let current = self.store().await.ok();
        if current.is_some_and(|store| store.kind() != StoreKind::Memory) {
            return Ok(());
        }
        let weak = Store::open_weak(&self.inner.weak_dir)
            .await
            .map_err(refused)?;
        let written = shared.state.store().local(|sql| {
            sql.execute(
                "INSERT INTO integrations_meta (key, value) VALUES (?1, ?2) \
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                [STORE_KEY, WEAK],
            )?;
            Ok(())
        });
        if let Err(error) = written {
            tracing::warn!(%error, "couldn't remember the weaker file store");
            return Err(Failure::Internal);
        }
        *lock(&self.inner.opener) = Some(Opener::Weak);
        self.inner.replace(Ok(Arc::new(weak)));
        tracing::info!("secrets go to the weaker file store from now on");
        Ok(())
    }

    /// Makes the store a locked one whose next opening would put up a prompt:
    /// tests of what must put up none. Returns the store it was, to put back
    /// with [`Keyring::replace_for_tests`], and the script of its openings.
    #[cfg(test)]
    pub(crate) fn lock_for_tests(&self) -> (Arc<Store>, Script) {
        let Some(Ok(store)) = self.inner.current() else {
            panic!("no store is open");
        };
        let script = Script::default();
        lock(&script).push_back(None);
        *lock(&self.inner.opener) = Some(Opener::Scripted(Arc::clone(&script)));
        lock(&self.inner.attempts).last = Instant::now()
            .checked_sub(RETRY_LOCKED_AFTER * 2)
            .unwrap_or_else(Instant::now);
        self.inner.replace(Err(StoreError::Locked));
        (store, script)
    }

    /// Puts `store` in place of whatever answers: tests of a refusal.
    #[cfg(test)]
    pub(crate) fn replace_for_tests(&self, store: impl Into<Arc<Store>>) {
        self.inner.replace(Ok(store.into()));
        self.inner.opened.send_replace(true);
    }
}

impl Inner {
    /// The first open finished with `store`.
    fn settle(&self, store: Result<Store, StoreError>) {
        if let Err(error) = &store {
            tracing::info!(%error, "no keyring answers yet; the next call that needs it tries again");
        }
        lock(&self.attempts).last = Instant::now();
        self.replace(store.map(Arc::new));
        self.opened.send_replace(true);
    }

    /// The store, or why there is none; `None` while it first opens.
    fn current(&self) -> Option<Result<Arc<Store>, StoreError>> {
        self.store
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Puts `store` in place.
    fn replace(&self, store: Held) {
        self.replace_when(store, |_| true);
    }

    /// Puts `store` in place if `when` holds for what is there, checked
    /// under the same lock; then forgets every value read, and says so to
    /// [`Keyring::changes`] when what answers changed. Whether it did.
    fn replace_when(&self, store: Held, when: impl FnOnce(Option<&Held>) -> bool) -> bool {
        let seen = |held: &Held| {
            held.as_ref()
                .map(|store| store.kind())
                .map_err(|error| *error)
        };
        let after = seen(&store);
        let mut held = self
            .store
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !when(held.as_ref()) {
            return false;
        }
        let before = held.replace(store).map(|held| seen(&held));
        drop(held);
        lock(&self.cache).write(&|_| true);
        if before != Some(after) {
            self.generation
                .send_modify(|count| *count = count.wrapping_add(1));
        }
        true
    }
}

/// Whether the user accepted the weaker file store, as the store at
/// `database` remembers. Read once, as the daemon starts, before the
/// store's own connection is shared.
pub(super) fn accepted_weak(database: &Path) -> bool {
    let read = || -> rusqlite::Result<Option<String>> {
        let db = rusqlite::Connection::open_with_flags(
            database,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let mut statement = db.prepare("SELECT value FROM integrations_meta WHERE key = ?1")?;
        let mut rows = statement.query([STORE_KEY])?;
        rows.next()?.map(|row| row.get(0)).transpose()
    };
    match read() {
        Ok(value) => value.as_deref() == Some(WEAK),
        Err(error) => {
            tracing::warn!(%error, "couldn't read which secret store was chosen");
            false
        }
    }
}

/// The setup check's verdict on the keyring (phase 15's `Keyring`).
pub(crate) async fn check(shared: &Shared) -> Outcome {
    let keyring = &shared.integrations.keyring;
    drop(keyring.store().await);
    let fixes = || {
        vec![Fix::OpenPane {
            pane: SettingsPane::Integrations,
        }]
    };
    match keyring.state() {
        KeyringState::SecretService | KeyringState::Keychain | KeyringState::Memory => {
            Outcome::passed(Vec::new())
        }
        KeyringState::WeakFile => Outcome {
            state: CheckState::Warning(CheckProblem::KeyringFallback),
            ..Outcome::passed(Vec::new())
        },
        KeyringState::Unavailable { .. } => {
            Outcome::failed(CheckProblem::KeyringUnavailable, fixes())
        }
    }
}

/// The pane's word for `error`.
const fn problem(error: StoreError) -> KeyringProblem {
    match error {
        StoreError::Locked => KeyringProblem::Locked,
        StoreError::Denied => KeyringProblem::Denied,
        StoreError::NoKeyring | StoreError::Corrupt | StoreError::Io(_) => {
            KeyringProblem::NoKeyring
        }
    }
}

fn refused(error: StoreError) -> Failure {
    tracing::warn!(%error, "the secret store refused");
    Failure::Integrations(IntegrationsFailure::KeyringUnavailable {
        keyring: problem(error),
    })
}

/// Returns the credential key bound to Kaneo `account` and its exact `api_address`.
pub(crate) fn kaneo_key(
    account: ensemblr_core::integrations::KaneoAccountId,
    api_address: &str,
) -> Key {
    Key::new(format!(
        "kaneo:{account}:credential:{}",
        url::form_urlencoded::byte_serialize(api_address.as_bytes()).collect::<String>()
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ensemblr_protocol::{KeyringProblem, KeyringState};
    use ensemblr_secrets::{Key, Secret, Store, StoreError};

    use super::{ATTEMPT_WAIT, Keyring, Opener, RETRY_AFTER, RETRY_LOCKED_AFTER, Script};
    use crate::state::lock;

    /// A keyring whose attempts to open answer `attempts`, in order, and
    /// the answers left.
    pub(super) async fn scripted(
        attempts: Vec<Option<Result<Store, StoreError>>>,
    ) -> (Keyring, Script) {
        let attempts: Script = Arc::new(Mutex::new(attempts.into()));
        let dir = std::env::temp_dir();
        let keyring = Keyring::with(dir, Some(Opener::Scripted(Arc::clone(&attempts))));
        let mut opened = keyring.inner.opened.subscribe();
        drop(opened.wait_for(|opened| *opened).await);
        (keyring, attempts)
    }

    /// A memory store that holds `kept` under [`key`].
    pub(super) async fn filled() -> Store {
        let store = Store::memory();
        store
            .set(&key(), "test", &Secret::from("kept".to_owned()))
            .await
            .unwrap();
        store
    }

    fn key() -> Key {
        Key::new("infisical:test:client-secret")
    }

    async fn read(keyring: &Keyring) -> Option<String> {
        let secret = keyring.get(&key()).await.ok()??;
        secret.as_str().map(str::to_owned)
    }

    #[tokio::test(start_paused = true)]
    async fn a_keyring_that_didnt_answer_at_start_opens_at_a_later_call() {
        // The Secret Service wasn't up yet as the daemon started.
        let (keyring, attempts) = scripted(vec![
            Some(Err(StoreError::Denied)),
            Some(Ok(filled().await)),
        ])
        .await;
        let changes = keyring.changes();
        assert_eq!(
            keyring.state(),
            KeyringState::Unavailable {
                problem: KeyringProblem::Denied
            }
        );

        tokio::time::advance(RETRY_AFTER).await;
        assert_eq!(read(&keyring).await.as_deref(), Some("kept"));
        assert_eq!(keyring.state(), KeyringState::Memory);
        assert!(changes.has_changed().unwrap());
        assert!(lock(&attempts).is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn attempts_to_open_again_are_spaced_and_the_user_can_ask_at_once() {
        let (keyring, attempts) = scripted(vec![
            Some(Err(StoreError::NoKeyring)),
            Some(Err(StoreError::NoKeyring)),
            Some(Ok(filled().await)),
        ])
        .await;

        // Too soon after the first open: nothing is tried.
        assert_eq!(read(&keyring).await, None);
        assert_eq!(lock(&attempts).len(), 2);
        tokio::time::advance(RETRY_AFTER).await;
        assert_eq!(read(&keyring).await, None);
        assert_eq!(lock(&attempts).len(), 1);

        keyring.retry().await.unwrap();
        assert_eq!(read(&keyring).await.as_deref(), Some("kept"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_locked_keyring_is_asked_again_rarely_unless_the_user_asks() {
        let (keyring, attempts) = scripted(vec![
            Some(Err(StoreError::Locked)),
            Some(Ok(filled().await)),
        ])
        .await;

        tokio::time::advance(RETRY_AFTER).await;
        assert_eq!(read(&keyring).await, None);
        assert_eq!(lock(&attempts).len(), 1);

        tokio::time::advance(RETRY_LOCKED_AFTER).await;
        assert_eq!(read(&keyring).await.as_deref(), Some("kept"));
    }

    #[tokio::test(start_paused = true)]
    async fn an_unlock_prompt_nobody_answers_holds_no_call() {
        let (keyring, attempts) = scripted(vec![
            Some(Err(StoreError::Locked)),
            // The next attempt shows the unlock prompt; nobody is there.
            None,
            Some(Ok(filled().await)),
        ])
        .await;

        tokio::time::advance(RETRY_LOCKED_AFTER).await;
        let started = tokio::time::Instant::now();
        assert_eq!(read(&keyring).await, None);
        assert!(started.elapsed() <= ATTEMPT_WAIT);
        // Later calls share the prompt that is up rather than raise more.
        tokio::time::advance(RETRY_LOCKED_AFTER).await;
        assert_eq!(read(&keyring).await, None);
        assert_eq!(lock(&attempts).len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_keyring_whose_session_is_gone_opens_again_and_reads_once_more() {
        // It opened, then the Secret Service restarted: every call on the
        // old session fails as no keyring would.
        let (keyring, attempts) = scripted(vec![
            Some(Ok(Store::memory_failing(StoreError::NoKeyring))),
            Some(Ok(filled().await)),
        ])
        .await;

        tokio::time::advance(RETRY_AFTER).await;
        assert_eq!(read(&keyring).await.as_deref(), Some("kept"));
        assert!(lock(&attempts).is_empty());
    }
}
