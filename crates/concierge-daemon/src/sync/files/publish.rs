//! Reading the Scratch files a Published copy shows, sealing them under
//! the copy's key and putting the ciphertext on the Sync server as blobs
//! (ADR 0074, 0095, 0098).
//!
//! The Scratch is Claude's: a running Harness can swap a directory in it for
//! a link at any moment. So a file is opened by walking down from the
//! Scratch one name at a time, each step relative to the directory just
//! opened and refusing a link, and its bytes are read once from that handle.
//! Those bytes are what the page previews and what is sealed; the upload
//! sends the ciphertext from a private file in the staging directory, never
//! the path in the Scratch again.

use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use concierge_crypto::PublishedKey;
use concierge_event::BlobHash;
use concierge_published::Preview;
use concierge_sync::client::SyncError;
use concierge_sync::wire::{ErrorKind, PublishedFile};
use rustix::fs::{Mode, OFlags};

use super::disk;
use crate::registry::Shared;
use crate::sync::ServerSession;

/// What sealing adds to a file: a nonce and a tag.
const SEAL_OVERHEAD: u64 = 12 + 16;

/// A file of a Published copy, as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Staged {
    /// The file. Its blob is the one that holds its sealed bytes, or `None`
    /// when the server doesn't hold them.
    pub(crate) file: PublishedFile,
    /// What the page shows of it.
    pub(crate) preview: Preview,
}

/// What reading one Scratch file found.
struct Read {
    /// Its path in the Scratch, parts joined by `/`.
    path: String,
    /// How many bytes the file held when it was opened.
    size: u64,
    /// Its bytes, or `None` for a file over the server's limit on one
    /// file, which isn't read.
    bytes: Option<Vec<u8>>,
}

/// A file read and, unless it was too large, sealed into the staging
/// directory.
struct Sealed {
    path: String,
    size: u64,
    /// The preview, the hash of the sealed bytes and where they are.
    held: Option<(Preview, BlobHash, PathBuf)>,
}

/// Reads each of `wanted` from `scratch` as it is now, seals it under `key`
/// and makes sure the Account's server holds the ciphertext, unless it is
/// over the server's limit on one file. `wanted` are paths in the Scratch,
/// parts joined by `/`.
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
    (copy_id, key): (&str, &PublishedKey),
) -> Result<Vec<Option<Staged>>, SyncError> {
    let limit = shared
        .files
        .file_limit(server)
        .await
        .map(|limit| limit.saturating_sub(SEAL_OVERHEAD));
    let data = shared.layout.data().to_owned();
    let staging = disk::blocking(move || disk::staging(&data))
        .await
        .map_err(local)?
        .map_err(local)?;
    let mut found: Vec<Option<Staged>> = Vec::with_capacity(wanted.len());
    for path in wanted {
        // A copy numbers the files it keeps in this order (`draft::finish`),
        // so the next one's number is how many it has kept, and it is
        // sealed for that place alone.
        let number = u32::try_from(found.iter().flatten().count()).unwrap_or(u32::MAX);
        let (root, directory, key) = (scratch.to_owned(), staging.clone(), key.clone());
        let id = copy_id.to_owned();
        let sealed = tokio::task::spawn_blocking(move || {
            read_one(&root, path, limit).map(|read| seal(read, (&id, number, &key), &directory))
        })
        .await
        .map_err(local)?;
        found.push(match sealed {
            Some(sealed) => Some(upload(server, sealed).await?),
            None => None,
        });
    }
    Ok(found)
}

/// Seals the bytes `read` holds into a new private file in `staging`, with
/// the page's preview of them. A file that can't be sealed or written is
/// listed without its bytes.
fn seal(read: Read, (copy_id, number, key): (&str, u32, &PublishedKey), staging: &Path) -> Sealed {
    let Read { path, size, bytes } = read;
    let held = bytes.and_then(|bytes| {
        let preview = concierge_published::preview(&path, &bytes);
        let sealed = key
            .seal_file(copy_id, number, &bytes)
            .map_err(|error| io::Error::other(error.to_string()));
        match sealed.and_then(|sealed| hold(&sealed, staging)) {
            Ok((hash, place)) => Some((preview, hash, place)),
            Err(error) => {
                tracing::warn!(%path, %error, "couldn't seal a file of a Published copy, so the copy lists it without its bytes");
                None
            }
        }
    });
    Sealed { path, size, held }
}

/// Writes `sealed` to a new private file in `staging`, and returns its hash
/// and where it is.
fn hold(sealed: &[u8], staging: &Path) -> io::Result<(BlobHash, PathBuf)> {
    let place = disk::temporary_in(staging);
    let written = disk::create_private(&place).and_then(|mut file| file.write_all(sealed));
    match written {
        Ok(()) => Ok((BlobHash::of(sealed), place)),
        Err(error) => {
            // Nothing to do if it isn't there.
            let _ = fs::remove_file(&place);
            Err(error)
        }
    }
}

/// Puts the sealed bytes on the server and says how it went. The staged
/// file is deleted afterwards, whatever came of it.
async fn upload(server: &ServerSession, sealed: Sealed) -> Result<Staged, SyncError> {
    let Sealed { path, size, held } = sealed;
    let missing = |path: String| Staged {
        file: PublishedFile {
            path,
            size,
            blob: None,
        },
        preview: Preview::Missing,
    };
    let Some((preview, hash, place)) = held else {
        return Ok(missing(path));
    };
    // The sealed bytes are new, with a nonce of their own, so the server
    // can't hold them yet.
    let sent = server.client.put_blob(&server.token, &hash, &place).await;
    if let Err(error) = fs::remove_file(&place) {
        tracing::debug!(path = %place.display(), %error, "couldn't remove a sealed file of a Published copy");
    }
    match sent {
        Ok(()) => Ok(Staged {
            file: PublishedFile {
                path,
                size,
                blob: Some(hash),
            },
            preview,
        }),
        Err(error) if left(&error) => {
            tracing::warn!(%path, %error, "the Sync server didn't take a file of a Published copy, so the copy lists it without its bytes");
            Ok(missing(path))
        }
        Err(error) => Err(error),
    }
}

/// Whether a refused upload leaves only that file out, rather than meaning
/// the server can't be used at all.
fn left(error: &SyncError) -> bool {
    matches!(
        error.kind(),
        Some(ErrorKind::TooLarge | ErrorKind::AccountFull | ErrorKind::InvalidRequest)
    ) || matches!(error, SyncError::Local { .. })
}

fn local(error: impl std::fmt::Display) -> SyncError {
    SyncError::Local {
        reason: error.to_string(),
    }
}

/// The file `path` below `root`, or `None` when it is gone, a link, or no
/// file. Its bytes are read unless it holds more than `limit`.
fn read_one(root: &Path, path: String, limit: Option<u64>) -> Option<Read> {
    let file = left_out(&path, open_below(root, &path))?;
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
            bytes: None,
        });
    }
    // A file that grew since it was opened is cut where it was.
    let mut bytes = Vec::new();
    left_out(&path, file.take(size).read_to_end(&mut bytes))?;
    Some(Read {
        path,
        size: u64::try_from(bytes.len()).unwrap_or(size),
        bytes: Some(bytes),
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

    use concierge_crypto::PublishedKey;
    use concierge_event::BlobHash;
    use concierge_published::Preview;

    use super::{read_one, seal};

    fn read(root: &Path, path: &str, limit: Option<u64>) -> Option<super::Read> {
        read_one(root, path.to_owned(), limit)
    }

    #[test]
    fn a_plain_file_is_read_with_its_size() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("sub")).unwrap();
        std::fs::write(directory.path().join("sub/a.txt"), b"abc").unwrap();

        let read = read(directory.path(), "sub/a.txt", None).unwrap();

        assert_eq!(read.size, 3);
        assert_eq!(read.bytes.as_deref(), Some(&b"abc"[..]));
    }

    #[test]
    fn a_file_over_the_limit_is_listed_and_not_read() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("big.bin"), b"abcdef").unwrap();

        let read = read(directory.path(), "big.bin", Some(5)).unwrap();

        assert_eq!(read.size, 6);
        assert!(read.bytes.is_none());
    }

    #[test]
    fn a_link_a_directory_and_a_missing_file_are_not_read() {
        let directory = tempfile::tempdir().unwrap();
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
                read(directory.path(), path, None).is_none(),
                "{path} was read"
            );
        }
    }

    #[test]
    fn a_parent_directory_swapped_for_a_link_publishes_nothing_from_outside() {
        let directory = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("notes")).unwrap();
        std::fs::write(directory.path().join("notes/a.txt"), b"mine").unwrap();
        std::fs::write(outside.path().join("a.txt"), b"not mine").unwrap();
        // What the Harness does between a check and the open.
        std::fs::remove_dir_all(directory.path().join("notes")).unwrap();
        symlink(outside.path(), directory.path().join("notes")).unwrap();

        assert!(read(directory.path(), "notes/a.txt", None).is_none());
    }

    #[test]
    fn the_bytes_sealed_are_the_ones_read_even_if_the_file_is_replaced_after() {
        let directory = tempfile::tempdir().unwrap();
        let staging = tempfile::tempdir().unwrap();
        let key = PublishedKey::from_bytes([7; 32]);
        std::fs::write(directory.path().join("a.txt"), b"first").unwrap();

        let read = read(directory.path(), "a.txt", None).unwrap();
        std::fs::write(directory.path().join("a.txt"), b"second!").unwrap();
        let sealed = seal(read, ("copy", 0, &key), staging.path());

        let (preview, hash, place) = sealed.held.unwrap();
        let held = std::fs::read(place).unwrap();
        assert_eq!(preview, Preview::Text("first".to_owned()));
        assert_eq!(hash, BlobHash::of(&held));
        assert_eq!(key.open_file("copy", 0, &held).unwrap(), b"first");
        // Sealed for its place in its copy and no other.
        assert!(key.open_file("copy", 1, &held).is_err());
        assert!(key.open_file("another", 0, &held).is_err());
        assert!(!held.windows(5).any(|window| window == b"first"));
    }

    #[test]
    fn a_file_too_large_to_read_is_sealed_into_nothing() {
        let staging = tempfile::tempdir().unwrap();
        let read = super::Read {
            path: "big.bin".to_owned(),
            size: 9,
            bytes: None,
        };

        let sealed = seal(
            read,
            ("copy", 0, &PublishedKey::from_bytes([7; 32])),
            staging.path(),
        );

        assert!(sealed.held.is_none());
        assert_eq!(std::fs::read_dir(staging.path()).unwrap().count(), 0);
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
        let path = directory.path().join("private.txt");
        std::fs::write(&path, b"x").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();

        let read = read(directory.path(), "private.txt", None);

        // Root reads it anyway, which leaves nothing to test.
        if std::fs::read(&path).is_err() {
            assert!(read.is_none());
        }
    }
}
