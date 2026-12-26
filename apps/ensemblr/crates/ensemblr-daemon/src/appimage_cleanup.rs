//! Sweeps private extraction directories left by earlier AppImage daemon starts.

use ensemblr_core::paths::Places;
use rustix::fs::{Mode, OFlags};
use std::fs::{self, File, Metadata};
use std::io;
use std::os::fd::AsRawFd as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MIN_AGE: Duration = Duration::from_hours(1);

/// Sweeps `places` while the caller holds both the instance and data locks.
/// The data lock excludes even a daemon using a different socket. A helper
/// left by an old daemon can keep using its loaded files, but cannot start
/// more programs from a removed copy. The sweep assumes other programs of
/// this user do not replace ancestors during deletion. Recursive removal
/// does not follow symlinks inside an extraction. A one-hour grace gives
/// AppImage runtimes that have yet to start a daemon time to unpack.
pub(crate) fn sweep(places: &Places) {
    if let Err(error) = extraction(places)
        .and_then(|copy| copy.map_or(Ok(()), |copy| copy.sweep(SystemTime::now())))
    {
        tracing::warn!(%error, "could not sweep AppImage extractions");
    }
}

struct Extraction {
    root: PathBuf,
    _root_handle: File,
    own: Option<PathBuf>,
    uid: u32,
}

/// Finds the cache and the daemon's copy for `places` in the real environment.
fn extraction(places: &Places) -> io::Result<Option<Extraction>> {
    let root = places.app_cache_dir().join("appimage");
    let uid = rustix::process::geteuid().as_raw();
    let unpacked = ensemblr_base::appimage::is_extracted(std::env::var_os("APPDIR").as_deref());
    Extraction::open(&root, &std::env::current_exe()?, unpacked, uid)
}

impl Extraction {
    /// Checks `root` and identifies the directory containing `exe`. Refuses
    /// an unpacked launch whose copy cannot be identified for `uid`.
    fn open(root: &Path, exe: &Path, unpacked: bool, uid: u32) -> io::Result<Option<Self>> {
        let Some(handle) = open_root(root)? else {
            return Ok(None);
        };
        if !private_dir(&handle.metadata()?, uid) {
            return Err(io::Error::other("unsafe AppImage cache root"));
        }
        let pinned = PathBuf::from(format!("/proc/self/fd/{}", handle.as_raw_fd()));
        let root = pinned.read_link()?;
        let exe = exe.canonicalize()?;
        let own = own_copy(&root, &exe, uid);
        if own.is_none()
            && (unpacked
                || exe
                    .ancestors()
                    .any(|path| ensemblr_base::appimage::is_extracted(path.file_name())))
        {
            return Err(io::Error::other(
                "cannot identify this daemon's AppImage extraction",
            ));
        }
        let own = own
            .and_then(|path| path.strip_prefix(&root).ok())
            .map(|path| pinned.join(path));
        Ok(Some(Self {
            root: pinned,
            _root_handle: handle,
            own,
            uid,
        }))
    }

    /// Removes the old copies in this cache as of `now`, keeping its own.
    fn sweep(&self, now: SystemTime) -> io::Result<()> {
        for version in self.root.read_dir()? {
            let path = version?.path();
            if !path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(is_version)
                || !private_dir(&path.symlink_metadata()?, self.uid)
            {
                continue;
            }
            for entry in path.read_dir()? {
                let path = entry?.path();
                let meta = path.symlink_metadata()?;
                if self.own.as_ref() != Some(&path)
                    && copy_name(&path)
                    && private_dir(&meta, self.uid)
                    && now
                        .duration_since(meta.modified()?)
                        .is_ok_and(|age| age > MIN_AGE)
                    && let Err(error) = remove_copy(&path, self.uid)
                {
                    tracing::warn!(%error, path = %path.display(), "could not remove AppImage extraction");
                }
            }
        }
        Ok(())
    }
}

/// Pins the extraction root at `root`, after securing its cache parent.
/// Returns its handle, or `None` when either folder is missing. Follows no
/// link at `root` itself.
///
/// # Errors
///
/// A `root` with no parent, an unsafe cache parent, or an I/O failure.
fn open_root(root: &Path) -> io::Result<Option<File>> {
    match root.symlink_metadata() {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let Some(cache) = root.parent() else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let cache = match ensemblr_core::appimage::secure_cache(cache) {
        Ok(cache) => cache,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    match rustix::fs::openat(
        &cache,
        "appimage",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => Ok(Some(File::from(fd))),
        Err(rustix::io::Errno::NOENT) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// The private copy under `root` that the canonical `exe` runs from, or
/// `None` when no folder above `exe` is one that belongs to `uid`.
fn own_copy<'a>(root: &Path, exe: &'a Path, uid: u32) -> Option<&'a Path> {
    exe.ancestors().find_map(|image| {
        let daemon = image.parent()?;
        let version = daemon.parent()?;
        (ensemblr_base::appimage::is_extracted(Some(image.file_name()?))
            && version.parent()? == root
            && version.file_name()?.to_str().is_some_and(is_version)
            && copy_name(daemon)
            && private_dir(&version.symlink_metadata().ok()?, uid)
            && private_dir(&daemon.symlink_metadata().ok()?, uid))
        .then_some(daemon)
    })
}

/// Removes the verified candidate at `path` if it is still owned by `uid`.
/// Missing files are expected if an AppImage runtime already removed them.
fn remove_copy(path: &Path, uid: u32) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(meta) if copy_name(path) && private_dir(&meta, uid) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
        Ok(_) => return Err(io::Error::other("unsafe AppImage extraction directory")),
    }
    match fs::remove_dir_all(path) {
        Ok(()) => tracing::info!(path = %path.display(), "removed AppImage extraction"),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(io::Error::other(format!("{}: {error}", path.display()))),
    }
    Ok(())
}

/// Matches the exact name generated by the client's tempfile builder.
fn copy_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.as_encoded_bytes().strip_prefix(b"daemon-"))
        .is_some_and(|suffix| suffix.len() == 6 && suffix.iter().all(u8::is_ascii_alphanumeric))
}

/// Recognizes Cargo's version directory names, including prerelease and build suffixes.
fn is_version(name: &str) -> bool {
    let mut sections = name.splitn(2, ['-', '+']);
    let mut numbers = sections.next().unwrap_or_default().split('.');
    (0..3).all(|_| {
        numbers.next().is_some_and(|number| {
            number.parse::<u64>().is_ok()
                && number.bytes().all(|byte| byte.is_ascii_digit())
                && (number == "0" || !number.starts_with('0'))
        })
    }) && numbers.next().is_none()
        && sections.next().is_none_or(|suffix| {
            !suffix.is_empty()
                && suffix
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'))
        })
}

/// Accepts real directories owned by `uid` and writable only by their owner.
fn private_dir(metadata: &Metadata, uid: u32) -> bool {
    metadata.is_dir() && metadata.uid() == uid && metadata.mode() & 0o022 == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{FileTimes, Permissions};
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    /// Creates a directory at `path` with the exact fixture `mode`.
    fn mkdir(path: &Path, mode: u32) {
        fs::create_dir(path).unwrap();
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    }

    /// Sets `path`'s modification time to `time`.
    fn age(path: &Path, time: SystemTime) {
        File::open(path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(time))
            .unwrap();
    }

    /// Sweeps old copies without removing the running daemon or stopping at an undeletable copy.
    #[test]
    fn appimage_sweep_keeps_its_own_copy_and_continues_after_failure() {
        let scratch = tempfile::tempdir().unwrap();
        let places = Places::under(scratch.path());
        let cache = places.app_cache_dir();
        fs::create_dir_all(&places.data_dir).unwrap();
        mkdir(&cache, 0o775);
        let root = cache.join("appimage");
        mkdir(&root, 0o700);
        let version = root.join("0.3.0");
        mkdir(&version, 0o700);
        let [stale, own, fresh, alias, other] = [
            "daemon-stale1",
            "daemon-own123",
            "daemon-fresh1",
            "daemon-alias1",
            "backup",
        ]
        .map(|name| version.join(name));
        for path in [&stale, &own, &fresh, &other] {
            mkdir(path, 0o700);
        }
        symlink(&other, &alias).unwrap();
        let image = own.join("appimage_extracted_fixture");
        mkdir(&image, 0o700);
        let exe = image.join("ensemblr-daemon");
        File::create(&exe).unwrap();
        let now = SystemTime::now();
        for path in [&stale, &own, &other] {
            age(path, now - Duration::from_hours(2));
        }
        age(&fresh, now - Duration::from_mins(59));
        let uid = rustix::process::geteuid().as_raw();
        let error = Extraction::open(&root, &image, true, uid + 1)
            .err()
            .unwrap();
        assert_eq!(error.to_string(), "unsafe AppImage cache root");
        let error = Extraction::open(&root, &other, true, uid).err().unwrap();
        assert_eq!(
            error.to_string(),
            "cannot identify this daemon's AppImage extraction"
        );
        assert!(stale.is_dir());
        let copy = Extraction::open(&root, &exe, true, uid).unwrap().unwrap();
        let blocked = version.join("daemon-block1");
        mkdir(&blocked, 0o700);
        let inside = blocked.join("inside");
        mkdir(&inside, 0o700);
        File::create(inside.join("file")).unwrap();
        fs::set_permissions(&inside, Permissions::from_mode(0o500)).unwrap();
        age(&blocked, now - Duration::from_hours(2));
        let _socket = ensemblr_socket::local::SocketLock::take(&places.socket).unwrap();
        let _data = ensemblr_socket::local::DataLock::take(&places.data_dir).unwrap();
        let result = copy.sweep(now);
        if inside.is_dir() {
            fs::set_permissions(&inside, Permissions::from_mode(0o700)).unwrap();
        }
        result.unwrap();
        if !rustix::process::geteuid().is_root() {
            assert!(inside.join("file").is_file());
        }
        assert!(!stale.exists());
        assert!(own.is_dir() && fresh.is_dir() && other.is_dir() && alias.is_symlink());
    }
}
