//! Staging trusts only owner-controlled directories and records. Copy entries
//! must also belong to the effective user. Their modes can preserve shared app
//! access because the parent directory controls reach and the updater verifies
//! the copy's contents before using it.
//! The install's parent may be shared. Its owner can replace the app directly,
//! and another process of the same user can change their staging permissions.
//! Both are outside this boundary. On macOS this checks Unix mode bits.
//! Extended ACLs are not checked because this crate has no safe handle-based API.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read as _, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Component, Path};
#[cfg(feature = "daemon")]
use std::sync::atomic::{AtomicU64, Ordering};

use rustix::fs::{self, AtFlags, CWD, Mode, OFlags};

const DIRECTORY: OFlags = OFlags::DIRECTORY.union(OFlags::RDONLY);
const NO_LINKS: OFlags = OFlags::CLOEXEC
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);
const PRIVATE_DIR: Mode = Mode::from_bits_truncate(0o700);
const PRIVATE_FILE: Mode = Mode::from_bits_truncate(0o600);

#[cfg(feature = "daemon")]
static TEMPORARY: AtomicU64 = AtomicU64::new(0);

/// An open, checked directory that can resolve its own private entries.
#[derive(Debug)]
pub(crate) struct PrivateDir(File);

impl PrivateDir {
    /// Opens the staging root at `path`, creating only that entry if requested.
    pub(crate) fn open(path: &Path, create: bool) -> io::Result<Self> {
        if create {
            Self::mkdir(CWD, path)?;
        }
        Self::checked(fs::open(path, DIRECTORY | NO_LINKS, Mode::empty())?)
    }

    /// Opens or creates each component of the relative directory `path`.
    pub(crate) fn child(&self, path: &Path, create: bool) -> io::Result<Self> {
        let mut directory = Self(self.0.try_clone()?);
        for component in path.components() {
            let Component::Normal(name) = component else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            if create {
                Self::mkdir(&directory.0, Path::new(name))?;
            }
            directory = Self::checked(fs::openat(
                &directory.0,
                name,
                DIRECTORY | NO_LINKS,
                Mode::empty(),
            )?)?;
        }
        Ok(directory)
    }

    /// Creates `name` relative to `parent` without changing an existing entry.
    fn mkdir(parent: impl std::os::fd::AsFd, name: &Path) -> io::Result<()> {
        match fs::mkdirat(parent, name, PRIVATE_DIR) {
            Err(error) if error != rustix::io::Errno::EXIST => Err(error.into()),
            _ => Ok(()),
        }
    }

    /// Validates the open directory's type, owner and mode.
    fn checked(open: std::os::fd::OwnedFd) -> io::Result<Self> {
        let file = File::from(open);
        let metadata = file.metadata()?;
        if !metadata.is_dir() || !trusted(metadata.uid(), metadata.mode(), 0o077) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "untrusted update directory",
            ));
        }
        Ok(Self(file))
    }

    /// Opens a single file `name` in this directory with a bounded size and checked metadata.
    pub(crate) fn file(&self, name: &OsStr, flags: OFlags, limit: u64) -> io::Result<File> {
        self.open_file(name, flags, limit, 0o022)
    }

    /// Opens an owned executable copy under this private directory.
    /// Its digest or signature, rather than its mode, establishes its contents.
    pub(crate) fn copy_file(&self, name: &OsStr, limit: u64) -> io::Result<File> {
        self.open_file(name, OFlags::RDONLY, limit, 0)
    }

    /// Opens `name` with `flags` and verifies its owner, size and forbidden mode bits.
    fn open_file(
        &self,
        name: &OsStr,
        flags: OFlags,
        limit: u64,
        forbidden: u32,
    ) -> io::Result<File> {
        let path = Path::new(name);
        if path.file_name() != Some(name) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let file = File::from(fs::openat(&self.0, name, flags | NO_LINKS, PRIVATE_FILE)?);
        let metadata = file.metadata()?;
        if !metadata.is_file() || !trusted(metadata.uid(), metadata.mode(), forbidden) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "untrusted update file",
            ));
        }
        if metadata.len() > limit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "update file exceeds its size limit",
            ));
        }
        Ok(file)
    }

    /// Reads a trusted file `name` of at most `limit` bytes.
    pub(crate) fn read(&self, name: &OsStr, limit: u64) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.file(name, OFlags::RDONLY, limit)?
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(bytes)
    }

    /// Writes `bytes` to `name` atomically, durably, and without replacing untrusted files.
    pub(crate) fn write(&self, name: &OsStr, bytes: &[u8], limit: u64) -> io::Result<()> {
        if bytes.len() as u64 > limit {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.check_optional(name, limit)?;
        let mut temporary = name.to_owned();
        temporary.push(".tmp");
        self.remove(&temporary, limit)?;
        let mut file = self.file(
            &temporary,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL,
            limit,
        )?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::renameat(&self.0, &temporary, &self.0, name)?;
        self.sync()
    }

    /// Removes the trusted file `name` if present, then syncs the directory.
    pub(crate) fn remove(&self, name: &OsStr, limit: u64) -> io::Result<()> {
        if self.check_optional(name, limit)? {
            fs::unlinkat(&self.0, name, AtFlags::empty())?;
        }
        self.sync()
    }

    /// Checks an existing entry, treating only a missing file as absent.
    pub(crate) fn check_optional(&self, name: &OsStr, limit: u64) -> io::Result<bool> {
        match self.file(name, OFlags::RDONLY, limit) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Checks whether the entry `name` is absent, without following links.
    #[cfg(any(feature = "daemon", test))]
    pub(crate) fn entry_missing(&self, name: &OsStr) -> io::Result<bool> {
        if Path::new(name).file_name() != Some(name) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        match fs::statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(_) => Ok(false),
            Err(rustix::io::Errno::NOENT) => Ok(true),
            Err(error) => Err(error.into()),
        }
    }

    /// Persists changes to entries in this directory.
    pub(crate) fn sync(&self) -> io::Result<()> {
        self.0.sync_all()
    }

    /// Creates an anonymous, private scratch file in this directory.
    #[cfg(feature = "daemon")]
    pub(crate) fn temporary(&self) -> io::Result<File> {
        let name = format!(
            "self-check-{}-{}-{}",
            std::process::id(),
            crate::marker::now_secs(),
            TEMPORARY.fetch_add(1, Ordering::Relaxed),
        );
        let file = self.file(
            name.as_ref(),
            OFlags::RDWR | OFlags::CREATE | OFlags::EXCL,
            0,
        )?;
        fs::unlinkat(&self.0, name.as_str(), AtFlags::empty())?;
        Ok(file)
    }

    /// Reads the device of this verified directory.
    pub(crate) fn device(&self) -> io::Result<u64> {
        Ok(self.0.metadata()?.dev())
    }

    /// Renames the trusted file `source` to `destination` in this directory.
    pub(crate) fn rename_file(
        &self,
        source: &OsStr,
        destination: &OsStr,
        limit: u64,
    ) -> io::Result<()> {
        self.file(source, OFlags::RDONLY, limit)?;
        self.check_optional(destination, limit)?;
        fs::renameat(&self.0, source, &self.0, destination)?;
        self.sync()
    }

    /// Removes the private tree at `name` by handle without traversing any symlink.
    pub(crate) fn remove_tree(&self, name: &Path) -> io::Result<()> {
        match self.child(name, false) {
            Ok(directory) => {
                empty(&directory.0)?;
                fs::unlinkat(&self.0, name, AtFlags::REMOVEDIR)?;
                self.sync()
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Moves `name` into `other` as `destination`, optionally exchanging both entries.
    pub(crate) fn relocate(
        &self,
        name: &OsStr,
        other: &File,
        destination: &OsStr,
        flags: fs::RenameFlags,
    ) -> io::Result<()> {
        fs::renameat_with(&self.0, name, other, destination, flags)?;
        Ok(())
    }

    /// Moves the verified file `name` across private directories and syncs both.
    pub(crate) fn move_file(
        &self,
        name: &OsStr,
        other: &Self,
        destination: &OsStr,
        limit: u64,
    ) -> io::Result<()> {
        self.file(name, OFlags::RDONLY, limit)?;
        other.check_optional(destination, limit)?;
        fs::renameat(&self.0, name, &other.0, destination)?;
        self.sync()?;
        other.sync()
    }

    /// Removes the already verified copy `name` without following links.
    pub(crate) fn remove_copy(&self, name: &OsStr, limit: u64) -> io::Result<()> {
        let open = fs::openat(&self.0, name, DIRECTORY | NO_LINKS, Mode::empty());
        match open {
            Ok(open) => {
                let folder = File::from(open);
                let metadata = folder.metadata()?;
                if !trusted(metadata.uid(), metadata.mode(), 0) {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                empty(&folder)?;
                fs::unlinkat(&self.0, name, AtFlags::REMOVEDIR)?;
                self.sync()
            }
            Err(error) if error == rustix::io::Errno::NOTDIR => {
                self.copy_file(name, limit)?;
                fs::unlinkat(&self.0, name, AtFlags::empty())?;
                self.sync()
            }
            Err(error) if error == rustix::io::Errno::NOENT => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// Whether `path` still names this verified directory.
    pub(crate) fn still_at(&self, path: &Path) -> io::Result<bool> {
        let current = Self::open(path, false)?.0.metadata()?;
        let locked = self.0.metadata()?;
        Ok(current.dev() == locked.dev() && current.ino() == locked.ino())
    }

    /// Lists the names in this verified directory without following entries.
    pub(crate) fn names(&self) -> io::Result<Vec<std::ffi::OsString>> {
        use std::os::unix::ffi::OsStringExt as _;

        let mut names = Vec::new();
        for entry in fs::Dir::read_from(&self.0)? {
            let entry = entry?;
            let bytes = entry.file_name().to_bytes();
            if !matches!(bytes, b"." | b"..") {
                names.push(std::ffi::OsString::from_vec(bytes.to_owned()));
            }
        }
        Ok(names)
    }
}

/// Deletes a verified private tree's contents, including links shipped in signed bundles.
fn empty(directory: &File) -> io::Result<()> {
    for child in fs::Dir::read_from(directory)? {
        let child = child?;
        let bytes = child.file_name().to_bytes();
        if matches!(bytes, b"." | b"..") {
            continue;
        }
        let name = OsStr::from_bytes(bytes);
        match fs::openat(directory, name, DIRECTORY | NO_LINKS, Mode::empty()) {
            Ok(open) => {
                empty(&File::from(open))?;
                fs::unlinkat(directory, name, AtFlags::REMOVEDIR)?;
            }
            Err(rustix::io::Errno::NOTDIR | rustix::io::Errno::LOOP) => {
                fs::unlinkat(directory, name, AtFlags::empty())?;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Checks `uid` against the effective user and excludes every bit in `forbidden`.
fn trusted(uid: u32, mode: u32, forbidden: u32) -> bool {
    uid == rustix::process::geteuid().as_raw() && mode & forbidden == 0
}

#[cfg(test)]
mod tests {
    #[test]
    fn private_modes_cannot_make_a_foreign_owner_trusted() {
        let uid = rustix::process::geteuid().as_raw();
        for (mode, forbidden) in [(0o700, 0o077), (0o600, 0o022)] {
            assert!(super::trusted(uid, mode, forbidden));
            assert!(!super::trusted(uid ^ 1, mode, forbidden));
        }
    }
}
