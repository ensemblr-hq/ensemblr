//! Files below a directory an agent can write in, reached by handle.
//!
//! An agent can swap any directory below the one it was given for a link, at
//! any time, so a path that was checked can lead somewhere else by the time
//! it is used. Each operation here walks down from the root one name at a
//! time without following a link, and then works on the open directory.

use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io::{self, Read, Write};
use std::os::fd::OwnedFd;
use std::path::{Component, Path};

use ensemblr_event::BlobHash;
use rustix::fs::{AtFlags, Mode, OFlags};

use super::disk;

/// Opens a directory, and fails on a link or anything else in its place.
const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// What every file here is opened with: a link isn't followed, and a pipe
/// put in the file's place doesn't hold the caller up.
const FILE: OFlags = OFlags::NOFOLLOW
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// The file `relative` below `root`, opened for reading.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] for a path that isn't a plain relative
/// one; otherwise what opening failed with, which a link in the root's place
/// or anywhere below it makes it do.
pub fn open_below(root: &Path, relative: &Path) -> io::Result<File> {
    let (directory, name) = parent_below(root, relative, false)?;
    let file = rustix::fs::openat(&directory, name, OFlags::RDONLY | FILE, Mode::empty())?;
    Ok(File::from(file))
}

/// The hash of the file `relative` below `root`.
///
/// # Errors
///
/// As [`open_below`], and what reading it failed with.
pub fn hash_below(root: &Path, relative: &Path) -> io::Result<BlobHash> {
    disk::hash_open(&mut open_below(root, relative)?)
}

/// The file `relative` below `root`, opened for reading and appending.
///
/// # Errors
///
/// As [`open_below`].
pub fn append_below(root: &Path, relative: &Path) -> io::Result<File> {
    let (directory, name) = parent_below(root, relative, false)?;
    let flags = OFlags::RDWR | OFlags::APPEND | FILE;
    let file = rustix::fs::openat(&directory, name, flags, Mode::empty())?;
    Ok(File::from(file))
}

/// Puts what `source` reads at `relative` below `root`, through a new file
/// beside it, named with `prefix`, that is renamed into place. A link in the
/// file's place is replaced, never written through. A directory on the way
/// that is missing is created; `root` must be there. Returns the metadata of
/// the file as installed, which only the user may read.
///
/// # Errors
///
/// As [`open_below`], and what reading, writing or renaming failed with; no
/// temporary file stays.
pub fn install_below(
    source: &mut impl Read,
    root: &Path,
    relative: &Path,
    prefix: &str,
) -> io::Result<Metadata> {
    let (directory, name) = parent_below(root, relative, true)?;
    let temporary = disk::temporary_in(Path::new(""), prefix);
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | FILE;
    let created = rustix::fs::openat(&directory, &temporary, flags, Mode::RUSR | Mode::WUSR)?;
    let mut file = File::from(created);
    let installed = io::copy(source, &mut file)
        .and_then(|_| file.flush())
        .and_then(|()| file.metadata())
        .and_then(|metadata| {
            rustix::fs::renameat(&directory, &temporary, &directory, name)?;
            Ok(metadata)
        });
    if installed.is_err() {
        // Nothing to do if it isn't there.
        let _ = rustix::fs::unlinkat(&directory, &temporary, AtFlags::empty());
    }
    installed
}

/// Removes the file, or the link, at `relative` below `root`.
///
/// # Errors
///
/// As [`open_below`]; [`io::ErrorKind::NotFound`] when it is gone already.
pub fn remove_below(root: &Path, relative: &Path) -> io::Result<()> {
    let (directory, name) = parent_below(root, relative, false)?;
    rustix::fs::unlinkat(&directory, name, AtFlags::empty())?;
    Ok(())
}

/// The open directory that holds `relative` below `root`, and the file's name
/// in it. With `create`, a directory on the way that is missing is created,
/// private.
///
/// # Errors
///
/// As [`open_below`].
fn parent_below<'a>(
    root: &Path,
    relative: &'a Path,
    create: bool,
) -> io::Result<(OwnedFd, &'a OsStr)> {
    let plain = disk::is_relative_safe(relative);
    let Some(name) = relative.file_name().filter(|_| plain) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a plain path",
        ));
    };
    let mut directory = rustix::fs::open(root, DIRECTORY, Mode::empty())?;
    let parents = relative.parent().into_iter().flat_map(Path::components);
    for part in parents.map(Component::as_os_str) {
        if create {
            match rustix::fs::mkdirat(&directory, part, Mode::RWXU) {
                Ok(()) | Err(rustix::io::Errno::EXIST) => {}
                Err(error) => return Err(error.into()),
            }
        }
        directory = rustix::fs::openat(&directory, part, DIRECTORY, Mode::empty())?;
    }
    Ok((directory, name))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Read as _, Write as _};
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    use std::path::{Path, PathBuf};

    use super::{append_below, install_below, open_below, remove_below};

    const PREFIX: &str = ".app-sync.";

    /// A root holding `sub`, a link to a directory outside it that holds
    /// `secret`: what an agent leaves after swapping a directory. Returns the
    /// root and the outside directory.
    fn swapped() -> (tempfile::TempDir, tempfile::TempDir) {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret"), "mine").unwrap();
        symlink(outside.path(), root.path().join("sub")).unwrap();
        (root, outside)
    }

    /// The text of the file `relative` below `root`.
    fn text(root: &Path, relative: &str) -> String {
        let mut text = String::new();
        open_below(root, Path::new(relative))
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    /// What `directory` holds, by name.
    fn names(directory: &Path) -> Vec<PathBuf> {
        let mut names: Vec<PathBuf> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| PathBuf::from(entry.unwrap().file_name()))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn nothing_is_read_appended_or_removed_through_a_swapped_directory() {
        let (root, outside) = swapped();
        let through = Path::new("sub/secret");

        assert!(open_below(root.path(), through).is_err());
        assert!(append_below(root.path(), through).is_err());
        assert!(remove_below(root.path(), through).is_err());
        assert_eq!(
            fs::read_to_string(outside.path().join("secret")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn nothing_is_written_or_made_through_a_swapped_directory() {
        let (root, outside) = swapped();

        for through in ["sub/secret", "sub/new/file"] {
            let installed =
                install_below(&mut &b"theirs"[..], root.path(), Path::new(through), PREFIX);
            assert!(installed.is_err(), "{through}");
        }

        assert_eq!(names(outside.path()), [PathBuf::from("secret")]);
        assert_eq!(
            fs::read_to_string(outside.path().join("secret")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn a_root_that_is_a_link_and_a_path_that_climbs_out_are_refused() {
        let (root, _outside) = swapped();
        let linked = root.path().join("sub");

        assert!(open_below(&linked, Path::new("secret")).is_err());
        assert!(remove_below(&linked, Path::new("secret")).is_err());
        assert!(open_below(root.path(), Path::new("../x")).is_err());
        assert!(open_below(root.path(), Path::new("")).is_err());
    }

    #[test]
    fn a_file_is_installed_whole_replacing_a_link_in_its_place() {
        let (root, outside) = swapped();
        symlink(outside.path().join("secret"), root.path().join("a.md")).unwrap();

        let metadata =
            install_below(&mut &b"new"[..], root.path(), Path::new("a.md"), PREFIX).unwrap();
        install_below(&mut &b"deep"[..], root.path(), Path::new("x/y/b"), PREFIX).unwrap();

        assert_eq!(metadata.len(), 3);
        assert_eq!(metadata.permissions().mode() & 0o777, 0o600);
        assert_eq!(text(root.path(), "a.md"), "new");
        assert_eq!(text(root.path(), "x/y/b"), "deep");
        assert_eq!(
            fs::read_to_string(outside.path().join("secret")).unwrap(),
            "mine"
        );
        assert_eq!(names(&root.path().join("x/y")), [PathBuf::from("b")]);
    }

    #[test]
    fn a_plain_file_is_appended_to_and_removed() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("a"), "one").unwrap();

        append_below(root.path(), Path::new("a"))
            .unwrap()
            .write_all(b"two")
            .unwrap();
        assert_eq!(text(root.path(), "a"), "onetwo");

        remove_below(root.path(), Path::new("a")).unwrap();
        assert!(!root.path().join("a").exists());
    }
}
