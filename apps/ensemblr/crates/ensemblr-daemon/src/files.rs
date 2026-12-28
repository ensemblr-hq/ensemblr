//! Files the daemon writes: atomically, through a temporary file in the same
//! directory, synced and renamed with the original's mode; and the size of
//! a tree, for the bytes an archive reclaims (phase 4, Builder C); and,
//! in `index`, each open Workspace's file index (phase 8); and the bounded
//! read of a file a repository controls.

pub(crate) mod index;

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use rustix::fs::{Mode, OFlags};

/// The most a repository's settings file or `.worktreeinclude` may hold.
pub(crate) const SMALL_FILE_MAX: u64 = 1 << 20;

/// Reads the file at `path`, which a repository or an agent controls, so
/// that no file can hang or exhaust the daemon: symlinks are followed, but
/// anything that isn't a regular file (a device such as `/dev/zero`, a
/// FIFO) is `None` without a byte read, and a file over `max` bytes is
/// refused with `FileTooLarge`.
pub(crate) fn read_small(path: &Path, max: u64) -> io::Result<Option<Vec<u8>>> {
    // Non-blocking, so opening a FIFO with no writer doesn't wait; it is
    // refused below, by the descriptor's own type, which can't be swapped.
    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let file = File::from(fd);
    if !file.metadata()?.is_file() {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    file.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max {
        return Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            format!("{} holds more than {max} bytes", path.display()),
        ));
    }
    Ok(Some(bytes))
}

/// [`read_small`] as UTF-8 text: `None` when the file is missing, isn't a
/// regular file, is too big, isn't UTF-8 or can't be read, each but the
/// first logged.
pub(crate) fn read_small_text(path: &Path, max: u64) -> Option<String> {
    match read_small(path, max) {
        Ok(Some(bytes)) => String::from_utf8(bytes)
            .inspect_err(|_| tracing::warn!(path = %path.display(), "not UTF-8; ignored"))
            .ok(),
        Ok(None) => {
            tracing::warn!(path = %path.display(), "not a regular file; ignored");
            None
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't read the file");
            None
        }
    }
}

/// Writes `bytes` to `path` so that a reader sees the old file or the new
/// one, never half of either: a temporary file beside it, synced, given the
/// old file's mode, renamed over it.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_checked(path, bytes, 0o666, || Ok(true)).map(|_| ())
}

/// Stages private config `bytes` for `path` and checks its revision with
/// `check` just before replacing it. An existing file keeps its mode.
/// Returns whether the rename took place, or an I/O error.
pub(crate) fn write_atomic_if(
    path: &Path,
    bytes: &[u8],
    check: impl FnOnce() -> io::Result<bool>,
) -> io::Result<bool> {
    write_atomic_checked(path, bytes, 0o600, check)
}

/// Stages and syncs `bytes` at `path` using `mode` for a new file, then
/// runs `check` immediately before renaming. Returns whether it renamed.
fn write_atomic_checked(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    check: impl FnOnce() -> io::Result<bool>,
) -> io::Result<bool> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent directory"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
    let (mut file, temporary) = create_temporary(directory, name, mode)?;
    let written: io::Result<bool> = (|| {
        file.write_all(bytes)?;
        if let Ok(old) = fs::metadata(path) {
            file.set_permissions(old.permissions())?;
        }
        file.sync_all()?;
        if !check()? {
            return Ok(false);
        }
        fs::rename(&temporary, path)?;
        Ok(true)
    })();
    if !matches!(written, Ok(true)) {
        let _gone = fs::remove_file(&temporary);
    }
    if written? {
        File::open(directory)?.sync_all()?;
        return Ok(true);
    }
    Ok(false)
}

/// Creates an exclusive empty file with `mode` beside `name` in `directory`.
/// Returns its descriptor and unpredictable path, or an I/O error.
fn create_temporary(
    directory: &Path,
    name: &std::ffi::OsStr,
    mode: u32,
) -> io::Result<(File, PathBuf)> {
    let mut attempts = 0_u8;
    loop {
        let mut temporary_name = std::ffi::OsString::from(".");
        temporary_name.push(name);
        temporary_name.push(format!(".{}.tmp", uuid::Uuid::now_v7().simple()));
        let temporary = directory.join(temporary_name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temporary)
        {
            Ok(file) => return Ok((file, temporary)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && attempts < 8 => {
                attempts += 1;
            }
            Err(error) => return Err(error),
        }
    }
}

/// The bytes the files under `path` take, symlinks counted as themselves
/// and never followed. What can't be read counts as nothing.
pub(crate) fn dir_size(path: &Path) -> u64 {
    let mut total = 0_u64;
    let mut pending = vec![path.to_owned()];
    while let Some(next) = pending.pop() {
        let Ok(metadata) = fs::symlink_metadata(&next) else {
            continue;
        };
        if metadata.is_dir() {
            if let Ok(entries) = fs::read_dir(&next) {
                pending.extend(entries.filter_map(|entry| entry.ok().map(|entry| entry.path())));
            }
        } else {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

/// The folders a copy whose originals are then removed wrote into, each to be
/// synced once when it ends.
#[derive(Debug, Default)]
pub(crate) struct Unsynced(BTreeSet<PathBuf>);

impl Unsynced {
    /// Adds `folder`, under `root`, with every folder from it up to `root` and
    /// the two above: each may hold the entry of one the copy made, and a
    /// Project's first archive makes its folder as well as `root`.
    pub(crate) fn note(&mut self, root: &Path, folder: &Path) {
        self.0.insert(folder.to_owned());
        let Ok(base) = fs::canonicalize(root) else {
            return;
        };
        let above = folder.ancestors().take_while(|dir| dir.starts_with(&base));
        self.0.extend(above.map(Path::to_owned));
        self.0
            .extend(base.ancestors().skip(1).take(2).map(Path::to_owned));
    }

    /// Syncs every folder noted, so that what was renamed or linked into them
    /// is on the disk.
    ///
    /// # Errors
    ///
    /// What opening or syncing a folder failed with.
    pub(crate) fn sync(self) -> io::Result<()> {
        self.0
            .iter()
            .try_for_each(|folder| File::open(folder)?.sync_all())
    }
}

/// Copies the file or symlink at `from` to `relative` under `root`, keeping
/// its mode; a symlink is copied as a symlink, and one already there with the
/// same target, byte for byte, counts as copied. `relative`'s directories are
/// made one at a time and no link is followed: a worktree's branch can commit
/// a link where a folder or the file goes, and writing through it would land
/// outside `root` (`InvalidInput`, `ELOOP`). `from` is opened before any
/// directory is made, so a source that can't be read leaves nothing behind. A
/// pipe or a device is refused rather than waited on.
///
/// With `unsynced`, for a copy whose original is then removed, the file's
/// bytes are synced and its folders noted there.
///
/// # Errors
///
/// What reading `from` or writing the copy failed with.
pub(crate) fn copy_file(
    from: &Path,
    root: &Path,
    relative: &Path,
    unsynced: Option<&mut Unsynced>,
) -> io::Result<()> {
    let (Some(parent), Some(name)) = (relative.parent(), relative.file_name()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} names no file", relative.display()),
        ));
    };
    let folder = || crate::context_files::dir_inside(root, parent, 0o777);
    let metadata = fs::symlink_metadata(from)?;
    let folder = if metadata.file_type().is_symlink() {
        let (target, folder) = (fs::read_link(from)?, folder()?);
        let to = folder.join(name);
        if !fs::read_link(&to).is_ok_and(|there| there.as_os_str() == target.as_os_str()) {
            std::os::unix::fs::symlink(target, to)?;
        }
        folder
    } else {
        let mut source = crate::context_files::open_plain(from)?;
        let folder = folder()?;
        let durable = unsynced.is_some();
        publish(
            &mut source,
            &folder.join(name),
            metadata.permissions(),
            durable,
        )?;
        folder
    };
    if let Some(unsynced) = unsynced {
        unsynced.note(root, &folder);
    }
    Ok(())
}

/// Puts everything `source` reads at `to` with `permissions`, whole or not at
/// all: written beside `to` and renamed over it, so a copy that stops midway
/// leaves no cut-off file for a retry to take for another one. With `durable`,
/// the bytes reach the disk before the rename. Anything at `to` but a regular
/// file is refused.
///
/// # Errors
///
/// What reading `source` or writing `to` failed with.
pub(crate) fn publish(
    source: &mut impl io::Read,
    to: &Path,
    permissions: fs::Permissions,
    durable: bool,
) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok_and(|there| !there.is_file()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is no regular file", to.display()),
        ));
    }
    ensemblr_host::replace::copy_replacing(source, to, permissions, durable)
}

/// Copies the tree at `from` into `relative` under `root`, which it makes,
/// file by file as [`copy_file`] does, never entering a link, and syncs it: an
/// archive and a Restore remove the original afterwards. A missing `from`
/// copies nothing; a pipe, a socket or a device is skipped.
///
/// # Errors
///
/// What reading `from`, or writing or syncing the copy, failed with.
pub(crate) fn copy_tree(from: &Path, root: &Path, relative: &Path) -> io::Result<()> {
    let mut unsynced = Unsynced::default();
    let mut pending = vec![from.to_owned()];
    while let Some(next) = pending.pop() {
        let metadata = match fs::symlink_metadata(&next) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let target = relative.join(next.strip_prefix(from).unwrap_or(&next));
        if metadata.is_dir() {
            let made = crate::context_files::dir_inside(root, &target, 0o777)?;
            unsynced.note(root, &made);
            for entry in fs::read_dir(&next)? {
                pending.push(entry?.path());
            }
        } else if metadata.is_file() || metadata.is_symlink() {
            copy_file(&next, root, &target, Some(&mut unsynced))?;
        } else {
            tracing::info!(path = %next.display(), "not a file, a folder or a link; not copied");
        }
    }
    unsynced.sync()
}

/// Every file and symlink under `root`, relative to it, for copying back
/// what [`copy_tree`] kept.
pub(crate) fn files_under(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(next) = pending.pop() {
        let metadata = match fs::symlink_metadata(&next) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if metadata.is_dir() {
            for entry in fs::read_dir(&next)? {
                pending.push(entry?.path());
            }
        } else if let Ok(relative) = next.strip_prefix(root) {
            found.push(relative.to_owned());
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::{
        copy_file, copy_tree, dir_size, files_under, read_small, read_small_text, write_atomic,
    };

    #[test]
    fn an_atomic_write_never_follows_a_link_planted_at_the_old_temporary_name() {
        let temp = tempfile::tempdir().unwrap();
        let outside = temp.path().join("outside.txt");
        fs::write(&outside, "precious").unwrap();
        let path = temp.path().join("settings.toml");
        let planted = temp
            .path()
            .join(format!(".settings.toml.{}.tmp", std::process::id()));
        std::os::unix::fs::symlink(&outside, &planted).unwrap();

        write_atomic(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&outside).unwrap(), "precious");
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    }

    #[test]
    fn an_atomic_write_replaces_the_file_and_keeps_its_mode() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.toml");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();

        write_atomic(&path, b"new").unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        let left: Vec<_> = fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(
            (fs::read_to_string(&path).unwrap(), mode, left),
            (
                "new".to_owned(),
                0o640,
                vec![std::ffi::OsString::from("settings.toml")]
            )
        );
    }

    #[test]
    fn a_tree_is_measured_copied_and_listed() {
        let temp = tempfile::tempdir().unwrap();
        let from = temp.path().join("from");
        fs::create_dir_all(from.join("a/b")).unwrap();
        fs::write(from.join("a/b/f"), "12345").unwrap();
        fs::write(from.join("g"), "123").unwrap();
        std::os::unix::fs::symlink("g", from.join("link")).unwrap();

        assert_eq!(dir_size(&from), 9);
        copy_tree(&from, temp.path(), std::path::Path::new("to")).unwrap();
        let mut copied = files_under(&temp.path().join("to")).unwrap();
        copied.sort();

        assert_eq!(copied, ["a/b/f", "g", "link"].map(std::path::PathBuf::from));
        assert_eq!(
            fs::read_link(temp.path().join("to/link")).unwrap(),
            std::path::Path::new("g")
        );
    }

    #[test]
    fn a_pipe_or_a_socket_in_the_tree_is_skipped_rather_than_waited_on() {
        let temp = tempfile::tempdir().unwrap();
        let from = temp.path().join("from");
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("note.md"), "kept").unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(from.join("pipe"))
            .status()
            .unwrap();
        assert!(made.success());
        let _socket = std::os::unix::net::UnixListener::bind(from.join("socket")).unwrap();

        copy_tree(&from, temp.path(), std::path::Path::new("to")).unwrap();

        assert_eq!(
            files_under(&temp.path().join("to")).unwrap(),
            [std::path::PathBuf::from("note.md")]
        );
        assert!(
            copy_file(
                &from.join("pipe"),
                temp.path(),
                std::path::Path::new("p"),
                None
            )
            .is_err()
        );
    }

    #[test]
    fn a_tree_with_a_link_copies_again_over_itself() {
        let temp = tempfile::tempdir().unwrap();
        let (from, root) = (temp.path().join("from"), temp.path().join("root"));
        for dir in [&from, &root] {
            fs::create_dir_all(dir).unwrap();
        }
        std::os::unix::fs::symlink("elsewhere", from.join("link")).unwrap();

        for _ in 0..2 {
            copy_tree(&from, &root, std::path::Path::new(".context")).unwrap();
        }

        let copied = fs::read_link(root.join(".context/link")).unwrap();
        assert_eq!(copied, std::path::Path::new("elsewhere"));
    }

    #[test]
    fn a_copy_never_writes_through_a_link_the_target_tree_holds() {
        let temp = tempfile::tempdir().unwrap();
        let (from, root, outside) = (
            temp.path().join("from"),
            temp.path().join("root"),
            temp.path().join("outside"),
        );
        for dir in [&from, &root, &outside] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(from.join("local.env"), "secret").unwrap();
        fs::write(outside.join("precious"), "kept").unwrap();
        // A branch that commits `config` and `.context` as links out of the worktree.
        std::os::unix::fs::symlink(&outside, root.join("config")).unwrap();
        std::os::unix::fs::symlink(&outside, root.join(".context")).unwrap();
        std::os::unix::fs::symlink(outside.join("precious"), root.join("precious")).unwrap();

        let relative = std::path::Path::new;
        assert!(
            copy_file(
                &from.join("local.env"),
                &root,
                relative("config/local.env"),
                None
            )
            .is_err()
        );
        assert!(copy_tree(&from, &root, relative(".context")).is_err());
        assert!(copy_file(&from.join("local.env"), &root, relative("precious"), None).is_err());

        let mut left: Vec<_> = fs::read_dir(&outside)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, [std::ffi::OsString::from("precious")]);
        assert_eq!(
            fs::read_to_string(outside.join("precious")).unwrap(),
            "kept"
        );
    }

    #[test]
    fn a_small_read_follows_a_symlink_to_a_regular_file() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("real"), "hello").unwrap();
        std::os::unix::fs::symlink("real", temp.path().join("link")).unwrap();

        let read = read_small(&temp.path().join("link"), 5).unwrap();

        assert_eq!(read.as_deref(), Some(&b"hello"[..]));
    }

    #[test]
    fn a_small_read_refuses_a_device_a_fifo_and_a_file_over_the_limit() {
        let temp = tempfile::tempdir().unwrap();
        let zero = temp.path().join("zero");
        std::os::unix::fs::symlink("/dev/zero", &zero).unwrap();
        let fifo = temp.path().join("fifo");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        let big = temp.path().join("big");
        fs::write(&big, "123456").unwrap();

        assert_eq!(read_small(&zero, 1024).unwrap(), None);
        assert_eq!(read_small(&fifo, 1024).unwrap(), None);
        assert_eq!(
            read_small(&big, 5).unwrap_err().kind(),
            std::io::ErrorKind::FileTooLarge
        );
        assert_eq!(read_small_text(&big, 5), None);
        assert_eq!(read_small_text(&temp.path().join("missing"), 5), None);
    }

    #[test]
    fn a_copy_whose_original_goes_notes_every_folder_it_wrote_into_once() {
        let temp = tempfile::tempdir().unwrap();
        let (from, root) = (temp.path().join("from"), temp.path().join("root"));
        fs::create_dir_all(from.join("a/b")).unwrap();
        fs::create_dir_all(&root).unwrap();
        fs::write(from.join("a/b/one"), "1").unwrap();
        std::os::unix::fs::symlink("one", from.join("a/b/link")).unwrap();
        let mut unsynced = super::Unsynced::default();

        for name in ["a/b/one", "a/b/link"] {
            let relative = std::path::Path::new(name);
            copy_file(&from.join(name), &root, relative, Some(&mut unsynced)).unwrap();
        }

        let root = fs::canonicalize(&root).unwrap();
        let folders = [
            root.parent().unwrap().parent().unwrap(),
            root.parent().unwrap(),
            &root,
            &root.join("a"),
            &root.join("a/b"),
        ];
        assert!(unsynced.0.iter().eq(folders), "{:?}", unsynced.0);
        unsynced.sync().unwrap();
    }

    #[test]
    fn a_link_that_differs_by_a_trailing_slash_is_not_taken_for_copied() {
        let temp = tempfile::tempdir().unwrap();
        let (from, root) = (temp.path().join("from"), temp.path().join("root"));
        for dir in [&from, &root] {
            fs::create_dir_all(dir).unwrap();
        }
        std::os::unix::fs::symlink("config/", from.join("link")).unwrap();
        std::os::unix::fs::symlink("config", root.join("link")).unwrap();
        let relative = std::path::Path::new("link");

        assert!(copy_file(&from.join("link"), &root, relative, None).is_err());
    }
}
