//! Opening a file the user attaches, once, and checking it through that
//! handle (ADR 0026).
//!
//! A file in some Task's Scratch is opened from the Scratches directory one
//! name at a time, without following a link: a link there may be one a
//! sandbox made. Anywhere else links are followed, but a file reached
//! through one a Task could have made ([`links`]) is only copied if it
//! isn't one Concierge keeps out of every Task's reach ([`Kept`]). Nothing
//! in `/proc` is attached.

use std::fs::{self, File};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use concierge_protocol::Failure;
use rustix::fs::{Mode, OFlags};
use rustix::io::Errno;

use super::kept::Kept;
use super::links;
use super::{DIRECTORY_FLAGS, MAX_BYTES, failed, refused, too_large};

/// How a file the user picked is opened: without waiting for a writer.
const SOURCE_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::NONBLOCK)
    .union(OFlags::NOCTTY)
    .union(OFlags::CLOEXEC);

/// A file the user picked, open and checked.
pub(super) struct Source {
    pub(super) path: PathBuf,
    /// The name its copy takes.
    pub(super) name: String,
    pub(super) file: File,
}

/// The directory every Task's Scratch is in, as the daemon names it and
/// without links.
pub(super) struct Scratches {
    named: PathBuf,
    /// `None` while there is no Scratch yet, so nothing is in one.
    real: Option<PathBuf>,
}

impl Scratches {
    pub(super) fn new(named: &Path) -> Self {
        Self {
            named: named.to_owned(),
            real: fs::canonicalize(named).ok(),
        }
    }

    /// The directory without links, and `file`'s path in it, when `file`
    /// names a place in some Task's Scratch: as it is written, or once the
    /// links on the way to its directory are resolved.
    fn find(&self, file: &Path) -> Option<(&Path, PathBuf)> {
        let real = self.real.as_deref()?;
        if let Ok(relative) = file
            .strip_prefix(&self.named)
            .or_else(|_| file.strip_prefix(real))
        {
            return Some((real, relative.to_owned()));
        }
        let directory = fs::canonicalize(file.parent()?).ok()?;
        let relative = directory.strip_prefix(real).ok()?.join(file.file_name()?);
        Some((real, relative))
    }
}

/// Opens `file` once, without waiting for a writer if it's a FIFO, and
/// checks through that handle that it can be an Attachment.
pub(super) fn open_source(
    file: &Path,
    scratches: &Scratches,
    kept: &Kept,
) -> Result<Source, Failure> {
    if !file.is_absolute() {
        return Err(refused(format!(
            "{} isn't an absolute path; attach a file by its full path.",
            file.display()
        )));
    }
    // A name that isn't UTF-8 can't be stored or shown.
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            refused(format!(
                "{} has a name Concierge can't keep; rename it, then attach it again.",
                file.display()
            ))
        })?
        .to_owned();
    let in_scratch = scratches.find(file);
    let handle = if let Some((root, relative)) = &in_scratch {
        open_unlinked(root, relative, file)?
    } else {
        rustix::fs::open(file, SOURCE_FLAGS, Mode::empty())
            .map(File::from)
            .map_err(|errno| failed(file, &errno.into()))?
    };
    if platform::in_proc(&handle, file) {
        return Err(refused(format!(
            "{} is in /proc, which holds what running programs are doing, not files to attach.",
            file.display()
        )));
    }
    let metadata = handle.metadata().map_err(|error| failed(file, &error))?;
    if !metadata.is_file() {
        return Err(refused(format!(
            "{} isn't a file; only files can be attached.",
            file.display()
        )));
    }
    if metadata.len() > MAX_BYTES {
        return Err(too_large(file));
    }
    // In a Scratch no link was followed past the Scratches directory.
    if in_scratch.is_none() {
        check_links(file, &handle, &metadata, kept)?;
    }
    Ok(Source {
        path: file.to_owned(),
        name,
        file: handle,
    })
}

/// Checks that `handle`, opened as `file`, is a file Concierge doesn't keep
/// out of every Task's reach, if a link a Task could have made led to it.
/// A file the user picks by its own path is theirs to attach, whatever it
/// is.
fn check_links(
    file: &Path,
    handle: &File,
    metadata: &fs::Metadata,
    kept: &Kept,
) -> Result<(), Failure> {
    // Still the file opened, so a link swapped in or out since doesn't
    // count.
    let is_opened = |path: &Path| {
        fs::symlink_metadata(path)
            .is_ok_and(|at_path| at_path.dev() == metadata.dev() && at_path.ino() == metadata.ino())
    };
    if links::resolved_through_system_links(file).is_some_and(|path| is_opened(&path)) {
        return Ok(());
    }
    let real = platform::real_path(handle).map_err(|error| failed(file, &error))?;
    // A file no longer at any path, such as a deleted one, can't be
    // checked; nor can one whose path now names another file.
    if !is_opened(&real) || kept.keeps_out(&real) {
        return Err(refused(format!(
            "{} is a link to a file Concierge keeps out of every Task's reach, so it wasn't \
             attached. Attach the file itself if you mean to share it.",
            file.display()
        )));
    }
    Ok(())
}

/// Opens `relative` in the directory `root`, without following a link on
/// the way or at its end. `file` is the path the user picked.
fn open_unlinked(root: &Path, relative: &Path, file: &Path) -> Result<File, Failure> {
    let components: Vec<Component<'_>> = relative.components().collect();
    let Some((Component::Normal(name), directories)) = components.split_last() else {
        return Err(linked(file));
    };
    let mut directory = rustix::fs::open(root, DIRECTORY_FLAGS, Mode::empty())
        .map_err(|errno| failed(file, &errno.into()))?;
    for component in directories {
        let Component::Normal(next) = component else {
            return Err(linked(file));
        };
        directory = rustix::fs::openat(&directory, *next, DIRECTORY_FLAGS, Mode::empty())
            .map_err(|errno| unfollowed(file, errno))?;
    }
    rustix::fs::openat(
        &directory,
        *name,
        SOURCE_FLAGS | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|errno| unfollowed(file, errno))
}

/// Why `file`, in a Scratch, didn't open without following a link.
fn unfollowed(file: &Path, errno: Errno) -> Failure {
    if errno == Errno::LOOP || errno == Errno::NOTDIR {
        linked(file)
    } else {
        failed(file, &errno.into())
    }
}

/// `file` is in a Task's Scratch and reached through a link, which may be
/// one a sandbox made.
fn linked(file: &Path) -> Failure {
    refused(format!(
        "{} is a link in a Task's scratch folder, or reached through one, so it wasn't attached. \
         Attach the file it points to instead.",
        file.display()
    ))
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs::{self, File};
    use std::io;
    use std::os::fd::AsRawFd;
    use std::path::{Path, PathBuf};

    /// The path of the file open as `file`, without links, as the kernel
    /// knows it.
    pub(super) fn real_path(file: &File) -> io::Result<PathBuf> {
        fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))
    }

    /// Whether `file`, opened as `path`, is in `/proc` or was reached
    /// through it, as `/dev/fd` is.
    pub(super) fn in_proc(file: &File, path: &Path) -> bool {
        let proc = rustix::fs::fstatfs(file)
            .is_ok_and(|statfs| statfs.f_type == rustix::fs::PROC_SUPER_MAGIC);
        proc || path
            .parent()
            .and_then(|parent| fs::canonicalize(parent).ok())
            .is_some_and(|parent| parent.starts_with("/proc"))
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::OsString;
    use std::fs::File;
    use std::io;
    use std::os::unix::ffi::OsStringExt;
    use std::path::{Path, PathBuf};

    /// The path of the file open as `file`, without links, as the kernel
    /// knows it.
    pub(super) fn real_path(file: &File) -> io::Result<PathBuf> {
        let path = rustix::fs::getpath(file)?;
        Ok(PathBuf::from(OsString::from_vec(path.into_bytes())))
    }

    /// macOS has no `/proc`.
    pub(super) fn in_proc(_file: &File, _path: &Path) -> bool {
        false
    }
}
