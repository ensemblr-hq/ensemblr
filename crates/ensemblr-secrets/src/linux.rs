//! The Secret Service over D-Bus (`org.freedesktop.secrets`), which
//! gnome-keyring and `KWallet` both answer, through oo7. Every item sits in
//! the default collection with the attributes `application` and
//! `ensemblr-key`, labelled `Ensemblr: <name>`.

use std::fmt;

use oo7::dbus::{Collection, Error, Service as Dbus, ServiceError};

use crate::{Key, Secret, StoreError};

/// The attribute every item of the app carries.
const APPLICATION: &str = "application";
/// The attribute that names an item's [`Key`].
const KEY: &str = "ensemblr-key";
/// What a keyring browser shows before an item's name.
const LABEL: &str = "Ensemblr";

/// The default collection, unlocked, for one app.
pub(crate) struct Service {
    app: &'static str,
    // Held so the session the collection's secrets travel in stays open.
    _session: Dbus,
    collection: Collection,
}

impl fmt::Debug for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Service")
            .field("app", &self.app)
            .finish_non_exhaustive()
    }
}

impl Service {
    /// Connects to the session bus and the default collection, unlocking it
    /// (the desktop asks the user) when it is locked.
    pub(crate) async fn open(app: &'static str) -> Result<Self, StoreError> {
        let service = Dbus::new().await.map_err(|error| opening(&error))?;
        let collection = service
            .default_collection()
            .await
            .map_err(|error| opening(&error))?;
        if collection
            .is_locked()
            .await
            .map_err(|error| failed(&error))?
        {
            collection
                .unlock(None)
                .await
                .map_err(|error| failed(&error))?;
            if collection
                .is_locked()
                .await
                .map_err(|error| failed(&error))?
            {
                return Err(StoreError::Locked);
            }
        }
        Ok(Self {
            app,
            _session: service,
            collection,
        })
    }

    fn attributes<'a>(&'a self, key: &'a Key) -> [(&'a str, &'a str); 2] {
        [(APPLICATION, self.app), (KEY, key.as_str())]
    }

    /// Whether the collection is locked, without unlocking it. A collection
    /// that can't say counts as locked.
    pub(crate) async fn is_locked(&self) -> bool {
        self.collection.is_locked().await.unwrap_or(true)
    }

    pub(crate) async fn get(&self, key: &Key) -> Result<Option<Secret>, StoreError> {
        let items = self
            .collection
            .search_items(&self.attributes(key))
            .await
            .map_err(|error| failed(&error))?;
        let Some(item) = items.first() else {
            return Ok(None);
        };
        if item.is_locked().await.map_err(|error| failed(&error))? {
            item.unlock(None).await.map_err(|error| failed(&error))?;
        }
        let secret = item.secret().await.map_err(|error| failed(&error))?;
        Ok(Some(Secret::from(secret.as_bytes().to_vec())))
    }

    pub(crate) async fn set(
        &self,
        key: &Key,
        label: &str,
        value: &Secret,
    ) -> Result<(), StoreError> {
        let label = format!("{LABEL}: {label}");
        self.collection
            .create_item(
                &label,
                &self.attributes(key),
                oo7::Secret::blob(value.as_bytes()),
                true,
                None,
            )
            .await
            .map(drop)
            .map_err(|error| failed(&error))
    }

    pub(crate) async fn delete(&self, key: &Key) -> Result<(), StoreError> {
        let items = self
            .collection
            .search_items(&self.attributes(key))
            .await
            .map_err(|error| failed(&error))?;
        for item in items {
            item.delete(None).await.map_err(|error| failed(&error))?;
        }
        Ok(())
    }

    pub(crate) async fn delete_prefix(&self, prefix: &Key) -> Result<u32, StoreError> {
        let items = self
            .collection
            .search_items(&[(APPLICATION, self.app)])
            .await
            .map_err(|error| failed(&error))?;
        let mut deleted = 0_u32;
        for item in items {
            let attributes = item.attributes().await.map_err(|error| failed(&error))?;
            let named = attributes
                .get(KEY)
                .is_some_and(|name| name.starts_with(prefix.as_str()));
            if named {
                item.delete(None).await.map_err(|error| failed(&error))?;
                deleted = deleted.saturating_add(1);
            }
        }
        Ok(deleted)
    }

    pub(crate) async fn entries_prefix(
        &self,
        prefix: &Key,
    ) -> Result<Vec<(Key, Secret)>, StoreError> {
        let items = self
            .collection
            .search_items(&[(APPLICATION, self.app)])
            .await
            .map_err(|error| failed(&error))?;
        let mut entries = Vec::new();
        for item in items {
            let attributes = item.attributes().await.map_err(|error| failed(&error))?;
            let Some(name) = attributes
                .get(KEY)
                .filter(|name| name.starts_with(prefix.as_str()))
                .cloned()
            else {
                continue;
            };
            if item.is_locked().await.map_err(|error| failed(&error))? {
                item.unlock(None).await.map_err(|error| failed(&error))?;
            }
            let secret = item.secret().await.map_err(|error| failed(&error))?;
            entries.push((Key::new(name), Secret::from(secret.as_bytes().to_vec())));
        }
        Ok(entries)
    }
}

/// Why opening failed: no bus or no service is no keyring.
fn opening(error: &Error) -> StoreError {
    match error {
        Error::ZBus(_) | Error::IO(_) | Error::NotFound(_) => StoreError::NoKeyring,
        other => failed(other),
    }
}

/// Why a call failed. oo7's errors can't carry a value, but they aren't
/// logged anyway: only the kind crosses.
fn failed(error: &Error) -> StoreError {
    match error {
        Error::Dismissed | Error::Service(ServiceError::IsLocked(_)) => StoreError::Locked,
        Error::Service(ServiceError::NoSession(_)) | Error::ZBus(_) => StoreError::NoKeyring,
        Error::IO(error) => StoreError::Io(error.kind()),
        Error::Crypto(_) => StoreError::Corrupt,
        _ => StoreError::Denied,
    }
}
