//! Reading the Scratch files a Published copy shows, and putting their
//! bytes on the Sync server as blobs (ADR 0074, 0095).
//!
//! The Scratch is Claude's: a running Harness can swap a directory in it for
//! a link at any moment. So a file is opened by walking down from the
//! Scratch one name at a time, each step relative to the directory just
//! opened and refusing a link, and its bytes are read once from that handle
//! into a private file in the staging directory. They are hashed on the way,
//! and the upload sends that file, never the path in the Scratch again.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use concierge_event::BlobHash;
use concierge_sync::client::SyncError;
use concierge_sync::wire::PublishedFile;
use rustix::fs::{Mode, OFlags};

use super::blobs::{self, Outgoing, Sent};
use super::disk::{self, Hashing};
use crate::registry::Shared;
use crate::sync::ServerSession;

/// What reading one Scratch file found.
struct Read {
    /// Its path in the Scratch, parts joined by `/`.
    path: String,
    /// How many bytes the file held when it was opened.
    size: u64,
    /// The bytes held aside for the upload and their hash, or `None` for a
    /// file over the server's limit on one file, which isn't copied.
    held: Option<(BlobHash, PathBuf)>,
}

/// Reads each of `wanted` from `scratch` as it is now, and makes sure the
/// Account's server holds its bytes unless it is over the server's limit on
/// one file. `wanted` are paths in the Scratch, parts joined by `/`.
///
/// The result has one answer for each of them: `None` for a file that is gone,
/// is a link or is no file, which a copy leaves out. A file the server
/// wouldn't take is listed without its bytes.
///
/// # Errors
///
/// A [`SyncError`] when the server can't be used.
pub(crate) async fn stage(
    shared: &Shared,
    server: &ServerSession,
    scratch: &Path,
    wanted: Vec<String>,
) -> Result<Vec<Option<PublishedFile>>, SyncError> {
    let limit = shared.files.file_limit(server).await;
    let data = shared.layout.data().to_owned();
    let staging = disk::blocking(move || disk::staging(&data))
        .await
        .map_err(local)?
        .map_err(local)?;
    let mut found = Vec::with_capacity(wanted.len());
    for path in wanted {
        let (root, directory) = (scratch.to_owned(), staging.clone());
        let read = tokio::task::spawn_blocking(move || read_one(&root, path, limit, &directory))
            .await
            .map_err(local)?;
        found.push(match read {
            Some(read) => Some(upload(server, limit, read).await?),
            None => None,
        });
    }
    Ok(found)
}

/// Puts the bytes `read` held aside on the server and says how it went. The
/// bytes are deleted afterwards, whatever came of it.
async fn upload(
    server: &ServerSession,
    limit: Option<u64>,
    read: Read,
) -> Result<PublishedFile, SyncError> {
    let Read { path, size, held } = read;
    let Some((hash, place)) = held else {
        return Ok(PublishedFile {
            path,
            size,
            blob: None,
        });
    };
    let sent = blobs::send_one(
        server,
        limit,
        Outgoing {
            hash,
            size,
            path: place.clone(),
        },
    )
    .await;
    if let Err(error) = fs::remove_file(&place) {
        tracing::debug!(path = %place.display(), %error, "couldn't remove a held-aside file of a Published copy");
    }
    let blob = match sent? {
        Sent::Stored => Some(hash),
        Sent::TooLarge => None,
        Sent::Left => {
            tracing::warn!(%path, "the Sync server didn't take a file of a Published copy, so the copy lists it without its bytes");
            None
        }
    };
    Ok(PublishedFile { path, size, blob })
}

fn local(error: impl std::fmt::Display) -> SyncError {
    SyncError::Local {
        reason: error.to_string(),
    }
}

/// The file `path` below `root`, or `None` when it is gone, a link, or no
/// file. Its bytes go into a new private file in `staging` unless it holds
/// more than `limit`.
fn read_one(root: &Path, path: String, limit: Option<u64>, staging: &Path) -> Option<Read> {
    let mut file = left_out(&path, open_below(root, &path))?;
    let metadata = left_out(&path, file.metadata())?;
    if !metadata.is_file() {
        tracing::debug!(%path, "a Published copy leaves out a Scratch file that is no file");
        return None;
    }
    let size = metadata.len();
    if limit.is_some_and(|limit| size > limit) {
        return Some(Read {
            path,
            size,
            held: None,
        });
    }
    let held = left_out(&path, hold(&mut file, size, staging))?;
    Some(Read {
        path,
        size: held.2,
        held: Some((held.0, held.1)),
    })
}

/// `read`'s answer, or `None` after saying why a Published copy leaves
/// `path` out. A file that isn't there, or is a link, is expected and said
/// quietly; anything else, such as a permission or disk error, is a warning.
fn left_out<T>(path: &str, read: io::Result<T>) -> Option<T> {
    match read {
        Ok(found) => Some(found),
        Err(error) if expected(&error) => {
            tracing::debug!(%path, %error, "a Published copy leaves out a Scratch file that is gone or a link");
            None
        }
        Err(error) => {
            tracing::warn!(%path, %error, "a Published copy leaves out a Scratch file it couldn't read");
            None
        }
    }
}

/// Whether `error` is what a file that is gone, or a link, gives.
fn expected(error: &io::Error) -> bool {
    let code = error.raw_os_error();
    error.kind() == io::ErrorKind::NotFound
        || code == Some(rustix::io::Errno::LOOP.raw_os_error())
        || code == Some(rustix::io::Errno::NOTDIR.raw_os_error())
        || error.kind() == io::ErrorKind::InvalidInput
}

/// Copies the first `size` bytes of `file` into a new private file in
/// `staging`, and returns their hash, where they are and how many came. A
/// file that grew since it was opened is cut where it was.
fn hold(file: &mut File, size: u64, staging: &Path) -> io::Result<(BlobHash, PathBuf, u64)> {
    let place = disk::temporary_in(staging);
    let copied = disk::create_private(&place).and_then(|held| {
        let mut hashing = Hashing::new(held);
        let copied = io::copy(&mut file.take(size), &mut hashing)?;
        Ok((hashing.finish(), copied))
    });
    match copied {
        Ok((hash, copied)) => Ok((hash, place, copied)),
        Err(error) => {
            // Nothing to do if it isn't there.
            let _ = fs::remove_file(&place);
            Err(error)
        }
    }
}

/// The file `path` below `root`, opened by walking down one name at a time
/// from a handle on `root`. No name may be a link, so a directory swapped
/// for one after this started leads nowhere. The file is opened without
/// blocking, since a pipe in its place would otherwise hold this up.
fn open_below(root: &Path, path: &str) -> io::Result<File> {
    let mut directory: OwnedFd = rustix::fs::open(
        root,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if part.is_empty() || part == "." || part == ".." {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a plain path",
            ));
        }
        let last = parts.peek().is_none();
        let flags = if last {
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC
        } else {
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC
        };
        let opened = rustix::fs::openat(&directory, part, flags, Mode::empty())?;
        if last {
            return Ok(File::from(opened));
        }
        directory = opened;
    }
    Err(io::Error::new(io::ErrorKind::InvalidInput, "no path"))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use super::read_one;

    fn read(root: &Path, path: &str, limit: Option<u64>, staging: &Path) -> Option<super::Read> {
        read_one(root, path.to_owned(), limit, staging)
    }

    #[test]
    fn a_plain_file_is_held_aside_with_its_hash_and_size() {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("sub")).unwrap();
        std::fs::write(directory.path().join("sub/a.txt"), b"abc").unwrap();

        let read = read(directory.path(), "sub/a.txt", None, staging.path()).unwrap();

        assert_eq!(read.size, 3);
        let (hash, place) = read.held.unwrap();
        assert_eq!(hash, concierge_event::BlobHash::of(b"abc"));
        assert_eq!(std::fs::read(place).unwrap(), b"abc");
    }

    #[test]
    fn a_file_over_the_limit_is_listed_and_not_copied() {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("big.bin"), b"abcdef").unwrap();

        let read = read(directory.path(), "big.bin", Some(5), staging.path()).unwrap();

        assert_eq!(read.size, 6);
        assert!(read.held.is_none());
        assert_eq!(std::fs::read_dir(staging.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_link_a_directory_and_a_missing_file_are_not_read() {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.txt"), b"secret").unwrap();
        symlink(
            outside.path().join("secret.txt"),
            directory.path().join("link.txt"),
        )
        .unwrap();
        symlink(outside.path(), directory.path().join("dir-link")).unwrap();
        std::fs::create_dir(directory.path().join("folder")).unwrap();

        for path in [
            "link.txt",
            "dir-link/secret.txt",
            "folder",
            "missing.txt",
            "../x",
        ] {
            assert!(
                read(directory.path(), path, None, staging.path()).is_none(),
                "{path} was read"
            );
        }
        assert_eq!(std::fs::read_dir(staging.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_parent_directory_swapped_for_a_link_publishes_nothing_from_outside() {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("notes")).unwrap();
        std::fs::write(directory.path().join("notes/a.txt"), b"mine").unwrap();
        std::fs::write(outside.path().join("a.txt"), b"not mine").unwrap();
        // What the Harness does between a check and the open.
        std::fs::remove_dir_all(directory.path().join("notes")).unwrap();
        symlink(outside.path(), directory.path().join("notes")).unwrap();

        let read = read(directory.path(), "notes/a.txt", None, staging.path());

        assert!(read.is_none());
        assert_eq!(std::fs::read_dir(staging.path()).unwrap().count(), 0);
    }

    #[test]
    fn the_bytes_held_aside_are_the_ones_read_even_if_the_file_is_replaced_after() {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("a.txt"), b"first").unwrap();

        let read = read(directory.path(), "a.txt", None, staging.path()).unwrap();
        std::fs::write(directory.path().join("a.txt"), b"second!").unwrap();

        let (hash, place) = read.held.unwrap();
        assert_eq!(hash, concierge_event::BlobHash::of(b"first"));
        assert_eq!(std::fs::read(place).unwrap(), b"first");
    }

    #[test]
    fn a_missing_file_and_a_link_are_expected_and_a_permission_or_disk_error_is_not() {
        let error = |code| std::io::Error::from_raw_os_error(code);

        assert!(super::expected(&error(
            rustix::io::Errno::NOENT.raw_os_error()
        )));
        assert!(super::expected(&error(
            rustix::io::Errno::LOOP.raw_os_error()
        )));
        assert!(super::expected(&error(
            rustix::io::Errno::NOTDIR.raw_os_error()
        )));
        assert!(!super::expected(&error(
            rustix::io::Errno::ACCESS.raw_os_error()
        )));
        assert!(!super::expected(&error(
            rustix::io::Errno::IO.raw_os_error()
        )));
        assert!(!super::expected(&error(
            rustix::io::Errno::NOSPC.raw_os_error()
        )));
    }

    #[test]
    fn a_file_that_cant_be_read_is_left_out_of_the_copy() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let path = directory.path().join("private.txt");
        std::fs::write(&path, b"x").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();

        let read = read(directory.path(), "private.txt", None, staging.path());

        // Root reads it anyway, which leaves nothing to test.
        if std::fs::read(&path).is_err() {
            assert!(read.is_none());
        }
    }
}
