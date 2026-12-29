//! Bytes in place of paths (ADR 0193): `Request::Blob` → `BlobStat` or
//! `BlobChunk`. Each `BlobPlace` is resolved to a file or to bytes by the
//! check the answer that handed out its path already made, called here and
//! not copied:
//!
//! - `Media`: a file inside the Session's cache of fetched pictures, else
//!   `media::file`, the worktree's rule (inside it, links resolved, a picture
//!   or a video by its name).
//! - `WorkspaceFile`: `ReadText`'s resolution (`review::changes::file_path`).
//! - `WorkspaceBlob`: an object of the Workspace's own repository.
//! - `Avatar`, `LinearAsset`: the answers that fetch and keep them.
//! - `OpenInIcon`: the icon the target was found with.
//!
//! A file's hash is kept in memory by its inode, size, modification and
//! change times, so the chunks of one read don't hash the file again.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use ensemblr_core::SessionId;
use ensemblr_core::attachment::STORE_MAX;
use ensemblr_protocol::settings::SettingsResponse;
use ensemblr_protocol::{
    BLOB_CHUNK_MAX, BlobChunk, BlobFailure, BlobHash, BlobPlace, BlobRequest, BlobStat,
    BlockReason, Failure, Media, MediaProblem, Response, ReviewFailure,
};
use sha2::{Digest as _, Sha256};

use crate::shared::Shared;
use crate::{avatars, media, open_in};

/// The most hashes remembered.
const HASHES_MAX: usize = 1_024;

/// What is measured about an open file: its device and inode, size,
/// modification time and change time. The change time moves on every
/// write, and also when a writer puts the modification time back.
type Key = (u64, u64, u64, SystemTime, i64, i64);

static HASHES: Mutex<Option<HashMap<Key, BlobHash>>> = Mutex::new(None);

/// What a `BlobPlace` resolved to.
enum Source {
    File(PathBuf),
    Bytes(Vec<u8>),
}

fn refuse(failure: BlobFailure) -> Failure {
    Failure::Blob(failure)
}

/// `Request::Blob`.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: BlobRequest,
) -> Result<Response, Failure> {
    match request {
        BlobRequest::Stat { place } => {
            let source = resolve(shared, place).await?;
            let (stat, _) = measure(source).await?;
            Ok(Response::BlobStat(stat))
        }
        BlobRequest::Read {
            place,
            hash,
            offset,
            len,
        } => {
            let source = resolve(shared, place).await?;
            let len = len.min(BLOB_CHUNK_MAX);
            let bytes = tokio::task::spawn_blocking(move || read(&source, &hash, offset, len))
                .await
                .map_err(|error| {
                    tracing::error!(%error, "reading a blob failed");
                    Failure::Internal
                })??;
            Ok(Response::BlobChunk(BlobChunk::new(offset, &bytes)))
        }
    }
}

/// A media file: one in the session's cache, or one inside its reach.
async fn resolve_media(
    shared: &Arc<Shared>,
    session: SessionId,
    path: PathBuf,
) -> Result<Source, Failure> {
    let reach = media::reach(shared, session)?;
    let cache = media::cache_of(shared, session);
    if let (Ok(real), Ok(cache)) = (
        tokio::fs::canonicalize(&path).await,
        tokio::fs::canonicalize(&cache).await,
    ) && real.starts_with(&cache)
    {
        return Ok(Source::File(real));
    }
    readable(media::file(&reach, &path).await).map(Source::File)
}

/// The file a client may read of what a local path shows as.
///
/// # Errors
///
/// [`BlobFailure::NotFound`] for a file that isn't there, and
/// [`BlobFailure::OutsideReach`] for anything else that doesn't show.
pub(crate) fn readable(media: Media) -> Result<PathBuf, Failure> {
    match media {
        Media::File { path } => Ok(path),
        Media::Blocked {
            reason: BlockReason::Failed(MediaProblem::Missing),
            ..
        } => Err(refuse(BlobFailure::NotFound)),
        _ => Err(refuse(BlobFailure::OutsideReach)),
    }
}

/// The file or bytes `place` names, after the reach checks.
async fn resolve(shared: &Arc<Shared>, place: BlobPlace) -> Result<Source, Failure> {
    match place {
        BlobPlace::Media { session, path } => resolve_media(shared, session, path).await,
        BlobPlace::WorkspaceFile {
            workspace,
            worktree,
            file,
        } => crate::review::changes::file_path(shared, workspace, worktree, file)
            .await
            .map(Source::File)
            .map_err(|failure| match failure {
                Failure::Review(
                    ReviewFailure::NotAFile { .. } | ReviewFailure::FileUnreadable { .. },
                ) => refuse(BlobFailure::NotFound),
                other => other,
            }),
        BlobPlace::WorkspaceBlob { workspace, hash } => {
            crate::review::changes::git_blob(shared, workspace, hash)
                .await?
                .map(Source::Bytes)
                .ok_or_else(|| refuse(BlobFailure::NotFound))
        }
        BlobPlace::Avatar { owner } => match avatars::avatar(shared, owner).await? {
            Response::Settings(SettingsResponse::GhAvatar { path: Some(path) }) => {
                Ok(Source::File(path))
            }
            _ => Err(refuse(BlobFailure::NotFound)),
        },
        BlobPlace::LinearAsset { account, url } => {
            let account = ensemblr_core::integrations::TrackerAccountRef::Linear(account);
            crate::integrations::tracker::TrackerRegistry::account(account)
                .asset(shared, account, &url)
                .await
                .map(Source::File)
        }
        BlobPlace::ForgeAsset { url, address } => {
            crate::integrations::forge_issues::pictures::fetch(shared, &url, &address)
                .await
                .map(Source::File)
        }
        BlobPlace::OpenInIcon { target } => open_in::icon_of(shared, &target)
            .await
            .map(Source::File)
            .ok_or_else(|| refuse(BlobFailure::NotFound)),
    }
}

/// What `source` is: its hash, size and media type; the bytes too for a
/// source that is bytes already.
async fn measure(source: Source) -> Result<(BlobStat, Source), Failure> {
    tokio::task::spawn_blocking(move || match &source {
        Source::File(path) => {
            let (hash, size) = hash_file(path)?;
            let stat = BlobStat {
                hash,
                size,
                media_type: media_type(path).map(str::to_owned),
            };
            Ok((stat, source))
        }
        Source::Bytes(bytes) => {
            let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            let stat = BlobStat {
                hash: BlobHash::of(bytes),
                size,
                media_type: sniff(bytes).map(str::to_owned),
            };
            Ok((stat, source))
        }
    })
    .await
    .map_err(|error| {
        tracing::error!(%error, "measuring a blob failed");
        Failure::Internal
    })?
}

/// `path`'s hash and size, from the memory when nothing changed.
fn hash_file(path: &Path) -> Result<(BlobHash, u64), Failure> {
    hash_open(&open(path)?)
}

/// `path` opened to read. `O_NONBLOCK`: a FIFO, even one swapped in for
/// the file, never holds the open waiting for a writer; [`hash_open`],
/// which every opened file goes through, refuses what isn't regular.
fn open(path: &Path) -> Result<File, Failure> {
    File::options()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits().cast_signed())
        .open(path)
        .map_err(|_| refuse(BlobFailure::NotFound))
}

/// The hash and size of what `file` holds, measured on the descriptor
/// itself, so the key and the bytes hashed are of one file.
fn hash_open(file: &File) -> Result<(BlobHash, u64), Failure> {
    let metadata = file.metadata().map_err(|_| refuse(BlobFailure::NotFound))?;
    if !metadata.is_file() {
        return Err(refuse(BlobFailure::NotFound));
    }
    let size = metadata.len();
    if size > STORE_MAX {
        return Err(refuse(BlobFailure::TooLarge));
    }
    let key: Key = (
        metadata.dev(),
        metadata.ino(),
        size,
        metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
        metadata.ctime(),
        metadata.ctime_nsec(),
    );
    if let Some(hash) = HASHES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .and_then(|known| known.get(&key))
    {
        return Ok((hash.clone(), size));
    }
    let mut reader = file;
    reader
        .seek(SeekFrom::Start(0))
        .map_err(|_| refuse(BlobFailure::NotFound))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|_| refuse(BlobFailure::NotFound))?;
        if read == 0 {
            break;
        }
        hasher.update(buffer.get(..read).unwrap_or_default());
    }
    let hash = BlobHash(format!("{:x}", hasher.finalize()));
    let mut guard = HASHES.lock().unwrap_or_else(PoisonError::into_inner);
    let known = guard.get_or_insert_with(HashMap::new);
    if known.len() >= HASHES_MAX {
        known.clear();
    }
    known.insert(key, hash.clone());
    Ok((hash, size))
}

/// Up to `len` bytes of `source` from `offset`, refused with `Changed` when
/// the whole's hash isn't `hash`.
fn read(source: &Source, hash: &BlobHash, offset: u64, len: u32) -> Result<Vec<u8>, Failure> {
    match source {
        Source::Bytes(bytes) => {
            if BlobHash::of(bytes) != *hash {
                return Err(refuse(BlobFailure::Changed));
            }
            let from = usize::try_from(offset)
                .unwrap_or(usize::MAX)
                .min(bytes.len());
            let to = from.saturating_add(len as usize).min(bytes.len());
            Ok(bytes.get(from..to).unwrap_or_default().to_vec())
        }
        Source::File(path) => {
            let mut file = open(path)?;
            let (now, _) = hash_open(&file)?;
            if now != *hash {
                return Err(refuse(BlobFailure::Changed));
            }
            file.seek(SeekFrom::Start(offset))
                .map_err(|_| refuse(BlobFailure::NotFound))?;
            let mut bytes = Vec::new();
            file.take(u64::from(len))
                .read_to_end(&mut bytes)
                .map_err(|_| refuse(BlobFailure::NotFound))?;
            Ok(bytes)
        }
    }
}

/// A picture's or video's type by its extension.
fn media_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        _ => return None,
    })
}

/// A picture's type by its first bytes.
pub(crate) fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        Some("image/webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_protocol::{BlobFailure, BlobHash, Failure};

    use super::{Source, hash_file, hash_open, media_type, read, sniff};

    #[test]
    fn a_file_is_read_in_pieces_that_join_to_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.png");
        std::fs::write(&path, b"0123456789").unwrap();
        let (hash, size) = hash_file(&path).unwrap();
        let source = Source::File(path);

        let first = read(&source, &hash, 0, 4).unwrap();
        let rest = read(&source, &hash, 4, 100).unwrap();

        assert_eq!(size, 10);
        assert_eq!([first, rest].concat(), b"0123456789");
    }

    #[test]
    fn a_file_that_changed_since_its_stat_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.png");
        std::fs::write(&path, b"one").unwrap();
        let (hash, _) = hash_file(&path).unwrap();
        std::fs::write(&path, b"three").unwrap();

        let refused = read(&Source::File(path), &hash, 0, 10);

        assert!(matches!(refused, Err(Failure::Blob(BlobFailure::Changed))));
    }

    /// The sleep passes a coarse clock's tick, so the rewrite's change time
    /// differs.
    #[test]
    fn a_file_rewritten_at_its_size_and_time_is_hashed_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p.png");
        std::fs::write(&path, b"one").unwrap();
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        let (before, _) = hash_file(&path).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, b"two").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();

        let (after, _) = hash_file(&path).unwrap();

        assert_ne!(before, after);
        assert_eq!(after, BlobHash::of(b"two"));
    }

    #[test]
    fn bytes_are_checked_against_their_hash_too() {
        let bytes = b"abc".to_vec();
        let hash = BlobHash::of(&bytes);

        assert_eq!(
            read(&Source::Bytes(bytes.clone()), &hash, 1, 5).unwrap(),
            b"bc"
        );
        assert!(matches!(
            read(&Source::Bytes(bytes), &BlobHash("x".into()), 0, 5),
            Err(Failure::Blob(BlobFailure::Changed))
        ));
    }

    #[test]
    fn a_missing_file_and_a_folder_are_not_found() {
        let dir = tempfile::tempdir().unwrap();

        assert!(matches!(
            hash_file(&dir.path().join("none")),
            Err(Failure::Blob(BlobFailure::NotFound))
        ));
        assert!(matches!(
            hash_file(dir.path()),
            Err(Failure::Blob(BlobFailure::NotFound))
        ));
    }

    #[test]
    fn a_pipe_is_opened_without_waiting_for_a_writer_and_refused() {
        let dir = tempfile::tempdir().unwrap();
        let pipe = dir.path().join("p.png");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap();
        assert!(made.success());

        // A blocking open would wait here for a writer that never comes.
        let opened = super::open(&pipe).unwrap();

        assert!(matches!(
            hash_open(&opened),
            Err(Failure::Blob(BlobFailure::NotFound))
        ));
    }

    #[test]
    fn types_come_from_the_name_or_the_first_bytes() {
        assert_eq!(media_type(std::path::Path::new("a.PNG")), Some("image/png"));
        assert_eq!(media_type(std::path::Path::new("a.rs")), None);
        assert_eq!(sniff(b"\xff\xd8\xff\xe0"), Some("image/jpeg"));
        assert_eq!(sniff(b"plain"), None);
    }
}
