//! Reading the Scratch files a Published copy shows, and putting their
//! bytes on the Sync server as blobs (ADR 0074, 0095).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use concierge_event::{BlobHash, BlobHasher};
use concierge_sync::client::SyncError;
use concierge_sync::wire::PublishedFile;

use super::blobs::{self, Outgoing, Sent};
use super::disk;
use crate::registry::Shared;
use crate::sync::ServerSession;

/// What reading one Scratch file found.
struct Read {
    /// Its path in the Scratch, parts joined by `/`.
    path: String,
    size: u64,
    hash: BlobHash,
    /// Where it is on this computer.
    place: PathBuf,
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
    let root = scratch.to_owned();
    let read = tokio::task::spawn_blocking(move || {
        wanted
            .into_iter()
            .map(|path| read_one(&root, path))
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|error| SyncError::Local {
        reason: error.to_string(),
    })?;
    let limit = shared.files.file_limit(server).await;
    let present: Vec<&Read> = read.iter().flatten().collect();
    let outgoing: Vec<Outgoing> = present
        .iter()
        .map(|file| Outgoing {
            hash: file.hash,
            size: file.size,
            path: file.place.clone(),
        })
        .collect();
    let sent = blobs::send(server, limit, &outgoing).await?;
    let mut sent = sent.into_iter();
    Ok(read
        .into_iter()
        .map(|file| {
            let file = file?;
            let blob = match sent.next() {
                Some(Sent::Stored) => Some(file.hash),
                Some(Sent::TooLarge) | None => None,
                Some(Sent::Left) => {
                    tracing::warn!(path = %file.path, "the Sync server didn't take a file of a Published copy, so the copy lists it without its bytes");
                    None
                }
            };
            Some(PublishedFile {
                path: file.path,
                size: file.size,
                blob,
            })
        })
        .collect())
}

/// The file `path` below `root`, hashed, or `None` when it is gone, a link,
/// or no file. A link anywhere on the way counts: the Scratch is Claude's,
/// and a link in it could point at a file nobody meant to publish.
fn read_one(root: &Path, path: String) -> Option<Read> {
    let place = linkless(root, &path).ok()?;
    let mut file = disk::open_nofollow(&place).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() {
        return None;
    }
    let mut hasher = BlobHasher::new();
    let size = disk::feed(&mut hasher, &mut file, metadata.len()).ok()?;
    Some(Read {
        path,
        size,
        hash: hasher.finish(),
        place,
    })
}

/// `root` and `path` together, if no part of `path` is a link.
fn linkless(root: &Path, path: &str) -> io::Result<PathBuf> {
    let mut place = root.to_owned();
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a plain path",
            ));
        }
        place.push(part);
        if fs::symlink_metadata(&place)?.file_type().is_symlink() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "a link"));
        }
    }
    Ok(place)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::read_one;

    #[test]
    fn a_plain_file_is_read_with_its_hash_and_size() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join("sub")).unwrap();
        std::fs::write(directory.path().join("sub/a.txt"), b"abc").unwrap();

        let read = read_one(directory.path(), "sub/a.txt".to_owned()).unwrap();

        assert_eq!(read.size, 3);
        assert_eq!(read.hash, concierge_event::BlobHash::of(b"abc"));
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
                read_one(directory.path(), path.to_owned()).is_none(),
                "{path} was read"
            );
        }
    }
}
