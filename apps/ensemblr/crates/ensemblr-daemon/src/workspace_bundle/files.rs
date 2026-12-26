//! The file helpers only a bundle uses, copied from the former sync crate's
//! (this repository's own Apache-2.0 code), so the daemon doesn't depend on
//! it. The private files and folders it makes are `ensemblr-host`'s.
//!
//! The directories a bundle works in are often ones an agent can write in,
//! so a file it makes is new, under a name with random digits, readable by
//! the user alone, and a file it places never lands outside its root.

use std::collections::HashMap;
use std::fs::{self, DirBuilder};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Component, Path, PathBuf};

use ensemblr_host::files::{create_private, private_directory};

/// Fails when `path` is a link.
///
/// # Errors
///
/// [`io::ErrorKind::InvalidInput`] for a link, or what looking failed with.
pub(super) fn refuse_link(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is a link", path.display()),
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Fails when `root`, or a directory between it and `entry`, is a link.
///
/// # Errors
///
/// As [`refuse_link`].
pub(super) fn refuse_links(root: &Path, entry: &Path) -> io::Result<()> {
    refuse_link(root)?;
    let mut at = root.to_owned();
    for part in entry
        .strip_prefix(root)
        .unwrap_or(Path::new(""))
        .components()
    {
        at.push(part);
        refuse_link(&at)?;
    }
    Ok(())
}

/// A name in `directory` for a file that is written whole and then renamed
/// into place, starting with `prefix`. Its digits are random, so nothing can
/// be planted at it ahead of time, and [`create_private`] refuses a file
/// that is there anyway.
pub(super) fn temporary_in(directory: &Path, prefix: &str) -> PathBuf {
    directory.join(format!("{prefix}{}.part", uuid::Uuid::now_v7().simple()))
}

/// Writes `bytes` to `path` through a temporary file beside it, named with
/// `prefix`, that is renamed into place, so a reader never sees half of
/// them. The file is readable by the user alone.
///
/// # Errors
///
/// What writing or renaming failed with; no temporary file stays.
pub(super) fn write_whole(path: &Path, bytes: &[u8], prefix: &str) -> io::Result<()> {
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let temporary = temporary_in(directory, prefix);
    let written = create_private(&temporary).and_then(|mut file| {
        file.write_all(bytes)?;
        file.flush()
    });
    match written.and_then(|()| fs::rename(&temporary, path)) {
        Ok(()) => Ok(()),
        Err(error) => {
            // Nothing to do if it isn't there.
            let _ = fs::remove_file(&temporary);
            Err(error)
        }
    }
}

/// Whether `path` is a path a file may have: relative, not empty, and made
/// only of names, so it can't climb out of the directory it is relative to.
fn is_relative_safe(path: &Path) -> bool {
    path.components().next().is_some()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

/// Why [`place_inside`] put nothing there.
#[derive(Debug)]
pub(super) enum Unplaceable {
    /// The path isn't a plain relative one: it could leave the root.
    Outside(PathBuf),
    /// Something on the way, or in the file's place, is a link.
    Link(PathBuf),
    /// A file is where a directory on the way should be.
    File(PathBuf),
    /// The file system failed.
    Disk {
        /// What was being done, as a verb: `make` or `look at`.
        action: &'static str,
        /// The directory.
        path: PathBuf,
        /// What the system said.
        source: io::Error,
    },
}

/// Where `relative` is under `root`, ready for a file to be put there:
/// every directory on the way exists, made private if it didn't. Nothing
/// on the way may be a link or a file, so a file never lands outside
/// `root`, whatever an agent put in it.
///
/// # Errors
///
/// [`Unplaceable`]: nothing is made for a path that climbs out.
pub(super) fn place_inside(root: &Path, relative: &Path) -> Result<PathBuf, Unplaceable> {
    if !is_relative_safe(relative) {
        return Err(Unplaceable::Outside(relative.to_owned()));
    }
    let disk = |action, path: &Path, source| Unplaceable::Disk {
        action,
        path: path.to_owned(),
        source,
    };
    private_directory(root).map_err(|error| disk("make", root, error))?;
    let mut current = root.to_owned();
    let mut components = relative.components().peekable();
    while let Some(component) = components.next() {
        current.push(component);
        let last = components.peek().is_none();
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(Unplaceable::Link(current));
            }
            Ok(metadata) if !last && !metadata.is_dir() => return Err(Unplaceable::File(current)),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if !last {
                    DirBuilder::new()
                        .mode(0o700)
                        .create(&current)
                        .map_err(|error| disk("make", &current, error))?;
                }
            }
            Err(error) => return Err(disk("look at", &current, error)),
        }
    }
    Ok(current)
}

/// The names put in a directory so far, by their lower case: two that
/// differ only by case are one file on a volume that ignores case.
#[derive(Debug, Default)]
pub(super) struct Placed {
    by_fold: HashMap<String, Vec<PathBuf>>,
}

impl Placed {
    /// Notes that the file at `relative` is here, or is to be.
    pub(super) fn add(&mut self, relative: &Path) {
        let names = self.by_fold.entry(fold(relative)).or_default();
        if !names.iter().any(|name| name == relative) {
            names.push(relative.to_owned());
        }
    }

    /// Whether `relative`, under `root`, is the same file on this computer
    /// as a name added before that differs from it only by case: writing
    /// `relative` would replace that file.
    pub(super) fn shadowed(&self, root: &Path, relative: &Path) -> bool {
        self.by_fold.get(&fold(relative)).is_some_and(|names| {
            names.iter().any(|other| {
                other != relative && same_file(&root.join(other), &root.join(relative))
            })
        })
    }
}

/// `path` in lower case, to compare names that differ only by case.
fn fold(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Whether `a` and `b` are one file: both there, and the same inode on the
/// same volume.
fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}
