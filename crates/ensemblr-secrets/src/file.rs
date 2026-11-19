//! The weaker file store: oo7's own encrypted keyring file
//! (`secrets.keyring`), its key 32 random bytes in `secrets.key` beside it.
//! Both are `0600`, in a `0700` folder, and written with a sync. Anyone who
//! can read the user's files can read the secrets: the user accepted that.

use std::fmt;
use std::fs::{self, File};
use std::io::{ErrorKind, Read as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use oo7::file::{Error, Item, UnlockedKeyring};
use rustix::fs::{Mode, OFlags};
use zeroize::Zeroizing;

use crate::{Key, Secret, StoreError};

/// The values, encrypted.
pub(crate) const KEYRING: &str = "secrets.keyring";
/// The key they are encrypted with.
pub(crate) const KEY_FILE: &str = "secrets.key";
/// How long the key is.
const KEY_LEN: usize = 32;
/// The attribute that names an item's [`Key`].
const KEY: &str = "ensemblr-key";

/// The open keyring file.
pub(crate) struct Weak {
    path: PathBuf,
    directory: File,
    keyring: UnlockedKeyring,
}

impl fmt::Debug for Weak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Weak")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Weak {
    /// Opens the store in `dir`, creating it and its key on first use.
    pub(crate) async fn open(dir: &Path) -> Result<Self, StoreError> {
        let directory = directory(dir)?;
        let path = dir.join(KEYRING);
        let keyring_exists = secure_file(&path)?.is_some();
        let key = key(&dir.join(KEY_FILE), keyring_exists, &directory)?;
        let keyring = UnlockedKeyring::load(&path, oo7::Secret::blob(&*key))
            .await
            .map_err(|error| failed(&error))?;
        Ok(Self {
            path,
            directory,
            keyring,
        })
    }

    pub(crate) async fn get(&self, key: &Key) -> Result<Option<Secret>, StoreError> {
        let items = self
            .keyring
            .search_items(&[(KEY, key.as_str())])
            .await
            .map_err(|error| failed(&error))?;
        Ok(items.into_iter().find_map(|item| match item {
            Item::Unlocked(item) => Some(Secret::from(item.secret().as_bytes().to_vec())),
            Item::Locked(_) => None,
        }))
    }

    pub(crate) async fn set(
        &self,
        key: &Key,
        label: &str,
        value: &Secret,
    ) -> Result<(), StoreError> {
        drop(secure_file(&self.path)?);
        self.keyring
            .create_item(
                label,
                &[(KEY, key.as_str())],
                oo7::Secret::blob(value.as_bytes()),
                true,
            )
            .await
            .map_err(|error| failed(&error))?;
        self.sync()
    }

    pub(crate) async fn delete(&self, key: &Key) -> Result<(), StoreError> {
        drop(secure_file(&self.path)?);
        self.keyring
            .delete(&[(KEY, key.as_str())])
            .await
            .map_err(|error| failed(&error))?;
        self.sync()
    }

    pub(crate) async fn delete_prefix(&self, prefix: &Key) -> Result<u32, StoreError> {
        let items = self.keyring.items().await.map_err(|error| failed(&error))?;
        let names: Vec<String> = items
            .into_iter()
            .filter_map(|item| match item {
                Ok(Item::Unlocked(item)) => item.attributes().get(KEY).cloned(),
                _ => None,
            })
            .filter(|name| name.starts_with(prefix.as_str()))
            .collect();
        for name in &names {
            self.delete(&Key::new(name.clone())).await?;
        }
        Ok(u32::try_from(names.len()).unwrap_or(u32::MAX))
    }

    pub(crate) async fn entries_prefix(
        &self,
        prefix: &Key,
    ) -> Result<Vec<(Key, Secret)>, StoreError> {
        let items = self.keyring.items().await.map_err(|error| failed(&error))?;
        let mut entries = Vec::new();
        for item in items {
            let item = item.map_err(|_| StoreError::Corrupt)?;
            match item {
                Item::Unlocked(item) => {
                    let Some(name) = item
                        .attributes()
                        .get(KEY)
                        .filter(|name| name.starts_with(prefix.as_str()))
                        .cloned()
                    else {
                        continue;
                    };
                    entries.push((
                        Key::new(name),
                        Secret::from(item.secret().as_bytes().to_vec()),
                    ));
                }
                Item::Locked(_) => return Err(StoreError::Locked),
            }
        }
        Ok(entries)
    }

    /// oo7 syncs its replacement file before renaming it; syncing the
    /// directory also makes that rename durable.
    fn sync(&self) -> Result<(), StoreError> {
        if let Some(file) = secure_file(&self.path)? {
            file.sync_all().map_err(io)?;
        }
        self.directory.sync_all().map_err(io)
    }
}

fn directory(path: &Path) -> Result<File, StoreError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.file_type().is_dir() => return Err(StoreError::Corrupt),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {
            fs::create_dir_all(path).map_err(io)?;
        }
        Err(error) => return Err(io(error)),
    }
    let descriptor = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|error| io(error.into()))?;
    let directory = File::from(descriptor);
    directory
        .set_permissions(fs::Permissions::from_mode(0o700))
        .map_err(io)?;
    Ok(directory)
}

/// Open without following symlinks, and inspect the opened object before
/// reading it. Nonblocking prevents a substituted FIFO from hanging open.
fn secure_file(path: &Path) -> Result<Option<File>, StoreError> {
    let descriptor = match rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(descriptor) => descriptor,
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(error) => return Err(io(error.into())),
    };
    let file = File::from(descriptor);
    if !file.metadata().map_err(io)?.is_file() {
        return Err(StoreError::Corrupt);
    }
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(io)?;
    Ok(Some(file))
}

/// The key in `path`, made when there is none and no keyring needs an old
/// one (`keyring_exists`).
fn key(
    path: &Path,
    keyring_exists: bool,
    directory: &File,
) -> Result<Zeroizing<Vec<u8>>, StoreError> {
    match secure_file(path)? {
        Some(file) => read_key(file),
        // A keyring without its key can't be read again: never replace it.
        None if keyring_exists => Err(StoreError::Corrupt),
        None => create_key(path, directory),
    }
}

fn read_key(mut file: File) -> Result<Zeroizing<Vec<u8>>, StoreError> {
    let mut key = Zeroizing::new(Vec::with_capacity(KEY_LEN));
    file.read_to_end(&mut key).map_err(io)?;
    if key.len() == KEY_LEN {
        Ok(key)
    } else {
        Err(StoreError::Corrupt)
    }
}

/// The staging file's name beside `path`; the process id keeps two runs from
/// writing one inode.
fn staging_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{}.new", std::process::id()));
    PathBuf::from(name)
}

/// Writes a new key to a staging file, then links it to `path`, so `path`
/// never holds a short key. The link fails when `path` exists: that run won,
/// and its key is the one to read.
fn create_key(path: &Path, directory: &File) -> Result<Zeroizing<Vec<u8>>, StoreError> {
    let mut key = Zeroizing::new(vec![0_u8; KEY_LEN]);
    getrandom::fill(&mut key).map_err(|_| StoreError::Io(ErrorKind::Other))?;
    let staging = staging_path(path);
    let descriptor = rustix::fs::open(
        &staging,
        OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(|error| io(error.into()))?;
    let mut file = File::from(descriptor);
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(io)?;
    file.write_all(&key).map_err(io)?;
    file.sync_all().map_err(io)?;
    let linked = fs::hard_link(&staging, path);
    fs::remove_file(&staging).map_err(io)?;
    match linked {
        Ok(()) => {
            directory.sync_all().map_err(io)?;
            Ok(key)
        }
        Err(error) if error.kind() == ErrorKind::AlreadyExists => match secure_file(path)? {
            Some(file) => read_key(file),
            None => Err(StoreError::Corrupt),
        },
        Err(error) => Err(io(error)),
    }
}

#[expect(clippy::needless_pass_by_value, reason = "it is `map_err`'s function")]
fn io(error: std::io::Error) -> StoreError {
    StoreError::Io(error.kind())
}

/// Why the keyring file failed; nothing of it is kept.
fn failed(error: &Error) -> StoreError {
    match error {
        Error::Io(error) => StoreError::Io(error.kind()),
        Error::Locked => StoreError::Locked,
        _ => StoreError::Corrupt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_staging_file_left_by_an_interrupted_run_does_not_stop_the_key() {
        let temp = tempfile::tempdir().unwrap();
        let directory = directory(temp.path()).unwrap();
        let path = temp.path().join(KEY_FILE);
        fs::write(staging_path(&path), b"short").unwrap();

        let made = key(&path, false, &directory).unwrap();

        assert_eq!(made.len(), KEY_LEN);
        assert_eq!(fs::read(&path).unwrap(), *made);
        assert!(!staging_path(&path).exists());
    }
}
