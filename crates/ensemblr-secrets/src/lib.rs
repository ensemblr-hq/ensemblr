//! Where an app keeps its users' secrets: tokens, client secrets, secret
//! environment variables (ADR 0125). One [`Store`] per daemon, opened once.
//!
//! - [`Store::open`]: the OS keyring. On Linux, the Secret Service over
//!   D-Bus (`org.freedesktop.secrets`, which gnome-keyring and `KWallet` both
//!   answer), each item tagged with the app and its [`Key`]. With no
//!   session bus or no service it fails with [`StoreError::NoKeyring`],
//!   and with a locked collection the user won't unlock with
//!   [`StoreError::Locked`]. On macOS, generic passwords in the login
//!   Keychain use the Product channel's service name and each [`Key`] as
//!   the account.
//! - [`Store::open_weak`]: the weaker file store, only after the user
//!   accepts it. The values are encrypted with a random key kept in a file
//!   beside them, both readable by the user alone: anyone who can read the
//!   user's files can read the secrets.
//! - [`Store::memory`]: nothing leaves the process; tests and the bench.
//!
//! This crate stores and fetches, nothing else: which secrets exist, and
//! when the weak store may be used, is the app's policy. No value appears in
//! an error, a `Debug` or a log line.

#[cfg(target_os = "linux")]
mod file;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod memory;
mod secret;

use std::path::Path;

pub use secret::Secret;

/// The name a secret is stored under: `linear:<account>:access`, say. The
/// app chooses the names; a prefix of one names a family
/// ([`Store::delete_prefix`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(String);

impl Key {
    /// The key `name`.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Its name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Which store answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoreKind {
    /// The Secret Service (Linux).
    SecretService,
    /// The login Keychain (macOS).
    Keychain,
    /// The weaker file store the user accepted.
    WeakFile,
    /// The process's memory.
    Memory,
}

/// Why the store couldn't answer. No variant carries a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// No keyring answers: no session bus or no Secret Service.
    #[error("no keyring answers")]
    NoKeyring,
    /// The keyring is locked, and wasn't unlocked when asked.
    #[error("the keyring is locked")]
    Locked,
    /// The keyring refused this app.
    #[error("the keyring refused")]
    Denied,
    /// The weak store's files are damaged or don't match their key.
    #[error("the secret store is damaged")]
    Corrupt,
    /// Reading or writing the weak store's files failed.
    #[error("the secret store couldn't be read or written ({0:?})")]
    Io(std::io::ErrorKind),
}

/// A store of secrets. Cheap to share behind an `Arc`; every call is
/// independent.
#[derive(Debug)]
pub struct Store {
    backend: Backend,
}

/// What answers behind a [`Store`].
///
/// Every oo7 call is boxed: its future is many KB, and unboxed it is part of
/// every caller's future up the stack (`clippy::large_futures`, Linux only).
#[derive(Debug)]
enum Backend {
    #[cfg(target_os = "linux")]
    SecretService(linux::Service),
    #[cfg(target_os = "linux")]
    WeakFile(file::Weak),
    #[cfg(target_os = "macos")]
    Keychain(macos::Service),
    Memory(memory::Memory),
    /// A memory store whose every call fails so: tests of a refusal.
    Failing(StoreError),
}

impl Store {
    /// The OS keyring, for a Product channel's `service` (`ensemblr`,
    /// say): its items carry it, so two channels never read each other's.
    ///
    /// # Errors
    ///
    /// [`StoreError::NoKeyring`] with no keyring, [`StoreError::Locked`]
    /// when it stays locked, [`StoreError::Denied`] when it refuses.
    #[cfg_attr(
        target_os = "macos",
        expect(
            clippy::unused_async,
            clippy::unused_async_trait_impl,
            reason = "the shared constructor is async; the Keychain itself opens lazily"
        )
    )]
    pub async fn open(service: &'static str) -> Result<Self, StoreError> {
        #[cfg(target_os = "linux")]
        {
            let service = linux::Service::open(service).await?;
            Ok(Self {
                backend: Backend::SecretService(service),
            })
        }
        #[cfg(target_os = "macos")]
        {
            Ok(Self {
                backend: Backend::Keychain(macos::Service::new(service)),
            })
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = service;
            Err(StoreError::NoKeyring)
        }
    }

    /// The weaker file store in `dir`, created on first use: the values
    /// in `secrets.keyring`, the key in `secrets.key`, both `0600` in a
    /// `0700` `dir`. Only after the user accepted it. Linux only until
    /// phase 18: elsewhere [`StoreError::NoKeyring`].
    ///
    /// # Errors
    ///
    /// [`StoreError::Corrupt`] for damaged files, [`StoreError::Io`] when
    /// they can't be read or written.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(
            clippy::unused_async,
            clippy::unused_async_trait_impl,
            reason = "the file store is Linux's until phase 18"
        )
    )]
    pub async fn open_weak(dir: &Path) -> Result<Self, StoreError> {
        #[cfg(target_os = "linux")]
        {
            let weak = file::Weak::open(dir).await?;
            Ok(Self {
                backend: Backend::WeakFile(weak),
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = dir;
            Err(StoreError::NoKeyring)
        }
    }

    /// A store in this process's memory, empty.
    #[must_use]
    pub fn memory() -> Self {
        Self {
            backend: Backend::Memory(memory::Memory::default()),
        }
    }

    /// A memory store whose every call fails with `error`: how a test
    /// stands in for a keyring that stopped answering.
    #[must_use]
    pub const fn memory_failing(error: StoreError) -> Self {
        Self {
            backend: Backend::Failing(error),
        }
    }

    /// Which store this is.
    #[must_use]
    pub const fn kind(&self) -> StoreKind {
        match self.backend {
            #[cfg(target_os = "linux")]
            Backend::SecretService(_) => StoreKind::SecretService,
            #[cfg(target_os = "linux")]
            Backend::WeakFile(_) => StoreKind::WeakFile,
            #[cfg(target_os = "macos")]
            Backend::Keychain(_) => StoreKind::Keychain,
            Backend::Memory(_) | Backend::Failing(_) => StoreKind::Memory,
        }
    }

    /// Whether a call would have to unlock the store first, or can't be
    /// served at all. Asking unlocks nothing: a caller that must put up no
    /// prompt asks this before it reads.
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "macos")),
        expect(
            clippy::unused_async,
            clippy::unused_async_trait_impl,
            reason = "only an OS keyring is asked"
        )
    )]
    pub async fn is_locked(&self) -> bool {
        match &self.backend {
            #[cfg(target_os = "linux")]
            Backend::SecretService(service) => Box::pin(service.is_locked()).await,
            #[cfg(target_os = "macos")]
            Backend::Keychain(_) => macos::is_locked().await,
            Backend::Failing(_) => true,
            _ => false,
        }
    }

    /// The secret under `key`, if there is one.
    ///
    /// # Errors
    ///
    /// A [`StoreError`] when the store can't be read.
    pub async fn get(&self, key: &Key) -> Result<Option<Secret>, StoreError> {
        match &self.backend {
            #[cfg(target_os = "linux")]
            Backend::SecretService(service) => Box::pin(service.get(key)).await,
            #[cfg(target_os = "linux")]
            Backend::WeakFile(weak) => Box::pin(weak.get(key)).await,
            #[cfg(target_os = "macos")]
            Backend::Keychain(service) => service.get(key).await,
            Backend::Memory(memory) => Ok(memory.get(key)),
            Backend::Failing(error) => Err(*error),
        }
    }

    /// Stores `value` under `key`, replacing what was there; `label` is
    /// what a keyring browser shows (never the value).
    ///
    /// # Errors
    ///
    /// A [`StoreError`] when the store can't be written.
    pub async fn set(&self, key: &Key, label: &str, value: &Secret) -> Result<(), StoreError> {
        match &self.backend {
            #[cfg(target_os = "linux")]
            Backend::SecretService(service) => Box::pin(service.set(key, label, value)).await,
            #[cfg(target_os = "linux")]
            Backend::WeakFile(weak) => Box::pin(weak.set(key, label, value)).await,
            #[cfg(target_os = "macos")]
            Backend::Keychain(service) => service.set(key, label, value).await,
            Backend::Memory(memory) => {
                memory.set(key, value);
                Ok(())
            }
            Backend::Failing(error) => Err(*error),
        }
    }

    /// Removes the secret under `key`; none there is fine.
    ///
    /// # Errors
    ///
    /// A [`StoreError`] when the store can't be written.
    pub async fn delete(&self, key: &Key) -> Result<(), StoreError> {
        match &self.backend {
            #[cfg(target_os = "linux")]
            Backend::SecretService(service) => Box::pin(service.delete(key)).await,
            #[cfg(target_os = "linux")]
            Backend::WeakFile(weak) => Box::pin(weak.delete(key)).await,
            #[cfg(target_os = "macos")]
            Backend::Keychain(service) => service.delete(key).await,
            Backend::Memory(memory) => {
                memory.delete(key);
                Ok(())
            }
            Backend::Failing(error) => Err(*error),
        }
    }

    /// Removes every secret whose key starts with `prefix`: how many.
    ///
    /// # Errors
    ///
    /// A [`StoreError`] when the store can't be written.
    pub async fn delete_prefix(&self, prefix: &Key) -> Result<u32, StoreError> {
        match &self.backend {
            #[cfg(target_os = "linux")]
            Backend::SecretService(service) => Box::pin(service.delete_prefix(prefix)).await,
            #[cfg(target_os = "linux")]
            Backend::WeakFile(weak) => Box::pin(weak.delete_prefix(prefix)).await,
            #[cfg(target_os = "macos")]
            Backend::Keychain(service) => service.delete_prefix(prefix).await,
            Backend::Memory(memory) => Ok(memory.delete_prefix(prefix)),
            Backend::Failing(error) => Err(*error),
        }
    }

    /// Every key and value whose key starts with `prefix`.
    ///
    /// # Errors
    ///
    /// A [`StoreError`] when the store can't enumerate or read the family.
    pub async fn entries_prefix(&self, prefix: &Key) -> Result<Vec<(Key, Secret)>, StoreError> {
        match &self.backend {
            #[cfg(target_os = "linux")]
            Backend::SecretService(service) => Box::pin(service.entries_prefix(prefix)).await,
            #[cfg(target_os = "linux")]
            Backend::WeakFile(weak) => Box::pin(weak.entries_prefix(prefix)).await,
            #[cfg(target_os = "macos")]
            Backend::Keychain(service) => service.entries_prefix(prefix).await,
            Backend::Memory(memory) => Ok(memory.entries_prefix(prefix)),
            Backend::Failing(error) => Err(*error),
        }
    }
}

#[cfg(test)]
mod tests;
