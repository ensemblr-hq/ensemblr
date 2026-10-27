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

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use ensemblr_core::product::Product;
use ensemblr_core::setup::{CheckProblem, CheckState, Fix, SettingsPane};
use ensemblr_protocol::{Failure, IntegrationsFailure, KeyringProblem, KeyringState};
use ensemblr_secrets::{Key, Secret, Store, StoreError, StoreKind};
use tokio::sync::watch;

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

/// The store, or why there is none. A clone is the same store.
#[derive(Debug, Clone)]
pub(crate) struct Keyring {
    inner: Arc<Inner>,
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

#[derive(Debug)]
struct Inner {
    /// The store once it opened, or why it didn't; `None` while opening.
    store: RwLock<Option<Result<Arc<Store>, StoreError>>>,
    /// Whether the first open finished.
    opened: watch::Sender<bool>,
    /// Every value read this run, by key; `None` for none.
    cache: Mutex<Cache>,
    /// Serializes reads with writes whose metadata must commit or be
    /// compensated, so no caller observes their provisional value.
    changes: tokio::sync::Mutex<()>,
    /// Where the weaker file store goes.
    weak_dir: PathBuf,
}

impl Keyring {
    /// The store `config` asks for: memory at once, the OS keyring or the
    /// accepted file store opening in the background.
    pub(crate) fn new(config: &Config) -> Self {
        let weak_dir = config.places.data_dir.join(WEAK_DIR);
        let memory = config.integrations.secret_store == StoreChoice::Memory;
        let inner = Arc::new(Inner {
            store: RwLock::new(memory.then(|| Ok(Arc::new(Store::memory())))),
            opened: watch::channel(memory).0,
            cache: Mutex::new(Cache::default()),
            changes: tokio::sync::Mutex::new(()),
            weak_dir,
        });
        if !memory {
            let weak = accepted_weak(&config.places.database());
            let service = service(config.product);
            match tokio::runtime::Handle::try_current() {
                Ok(runtime) => {
                    let opening = Arc::clone(&inner);
                    runtime.spawn(async move {
                        let store = if weak {
                            Store::open_weak(&opening.weak_dir).await
                        } else {
                            Store::open(service).await
                        };
                        opening.settle(store);
                    });
                }
                Err(_) => inner.settle(Err(StoreError::NoKeyring)),
            }
        }
        Self { inner }
    }

    /// Which store answers, for the Integrations pane. While the store
    /// still opens, as the daemon starts, there is none yet.
    pub(crate) fn state(&self) -> KeyringState {
        let store = self
            .inner
            .store
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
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

    /// The store, once it has opened.
    async fn store(&self) -> Result<Arc<Store>, Failure> {
        let mut opened = self.inner.opened.subscribe();
        // The sender lives in `inner`, so this ends once it is set.
        drop(opened.wait_for(|opened| *opened).await);
        let store = self
            .inner
            .store
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        match store {
            Some(Ok(store)) => Ok(store),
            Some(Err(error)) => Err(refused(error)),
            None => Err(refused(StoreError::NoKeyring)),
        }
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
        let value = self.store().await?.get(key).await.map_err(refused)?;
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
        self.written(|held| held == key, store.set(key, label, value))
            .await
    }

    /// Removes the secret under `key`.
    #[expect(
        dead_code,
        reason = "the frozen keyring seam includes single-key removal"
    )]
    pub(crate) async fn delete(&self, key: &Key) -> Result<(), Failure> {
        let _change = self.inner.changes.lock().await;
        self.delete_unlocked(key).await
    }

    async fn delete_unlocked(&self, key: &Key) -> Result<(), Failure> {
        let store = self.store().await?;
        self.written(|held| held == key, store.delete(key)).await
    }

    /// Removes every secret under `prefix`: how many.
    pub(crate) async fn delete_prefix(&self, prefix: &Key) -> Result<u32, Failure> {
        let _change = self.inner.changes.lock().await;
        self.delete_prefix_unlocked(prefix).await
    }

    async fn delete_prefix_unlocked(&self, prefix: &Key) -> Result<u32, Failure> {
        let store = self.store().await?;
        let family = |key: &Key| key.as_str().starts_with(prefix.as_str());
        self.written(family, store.delete_prefix(prefix)).await
    }

    /// Stores a value and then commits its metadata. A failed commit puts
    /// the previous value back (or removes a newly created one) before any
    /// other keyring call can observe the provisional value.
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
            tracing::error!(%cleanup, key = %key.as_str(), "couldn't compensate a metadata write failure");
        }
        Err(failure)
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
                tracing::error!(%cleanup, key = %key.as_str(), "couldn't compensate a failed keyring delete");
            }
            return Err(failure);
        }
        let Err(failure) = commit() else {
            return Ok(());
        };
        if let Some(previous) = previous
            && let Err(cleanup) = self.set_unlocked(key, label, &previous).await
        {
            tracing::error!(%cleanup, key = %key.as_str(), "couldn't compensate a metadata delete failure");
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

    async fn restore_family(&self, previous: &[(Key, Secret)], why: &str) {
        for (key, value) in previous {
            if let Err(cleanup) = self.set_unlocked(key, key.as_str(), value).await {
                tracing::error!(%cleanup, key = %key.as_str(), %why, "couldn't compensate a family delete");
            }
        }
    }

    /// Runs `write`, forgetting what the cache holds of the keys `keys`
    /// names before and after it, so no read that raced it is kept.
    async fn written<T>(
        &self,
        keys: impl Fn(&Key) -> bool,
        write: impl Future<Output = Result<T, StoreError>>,
    ) -> Result<T, Failure> {
        lock(&self.inner.cache).write(&keys);
        let written = write.await;
        lock(&self.inner.cache).write(&keys);
        written.map_err(refused)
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
        lock(&self.inner.cache).write(&|_| true);
        *self
            .inner
            .store
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Ok(Arc::new(weak)));
        tracing::info!("secrets go to the weaker file store from now on");
        Ok(())
    }

    /// Puts `store` in place of whatever answers: tests of a refusal.
    #[cfg(test)]
    pub(crate) fn replace_for_tests(&self, store: Store) {
        lock(&self.inner.cache).write(&|_| true);
        self.inner.settle(Ok(store));
    }
}

const fn service(product: Product) -> &'static str {
    product.channel.spec().service_name
}

impl Inner {
    /// The first open finished with `store`.
    fn settle(&self, store: Result<Store, StoreError>) {
        if let Err(error) = &store {
            tracing::info!(%error, "no keyring answers; secrets wait for the weaker file store");
        }
        *self
            .store
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(store.map(Arc::new));
        self.opened.send_replace(true);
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

#[cfg(test)]
mod tests {
    use ensemblr_core::product::{Channel, Product, UpdatePolicy};

    use super::service;

    #[test]
    fn each_channel_has_its_own_keyring_service() {
        let product = |channel| Product {
            channel,
            update_policy: UpdatePolicy::Developer,
        };
        assert_eq!(service(product(Channel::Release)), "ensemblr");
        assert_eq!(service(product(Channel::Canary)), "ensemblr-canary");
        assert_eq!(service(product(Channel::Dev)), "ensemblr-next");
    }
}
