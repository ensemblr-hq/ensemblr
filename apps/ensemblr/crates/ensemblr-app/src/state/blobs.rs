//! Pictures, video, avatars and icons from any Environment as files on this
//! Machine, which GPUI's `img(path)` and the system's opener can use
//! (ADR 0193, phase 19 §3.6).
//!
//! The own Environment's daemon shares the disk, so the path it answered
//! with is used as it is. Another Environment's bytes are read through
//! [`BlobPlace`] into `<app cache>/blobs/<hash>[.ext]` once; two asks for
//! one place while the read runs share it.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_client::{BlobPlace, BlobStat, Client, ClientError};
use ensemblr_desktop::files::write_atomically;
use gpui::{App, Global};
use tokio::sync::OnceCell;

/// Cached files unused for this long are swept at start.
const KEEP_DAYS: u64 = 7;

/// Why a blob couldn't be made local.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BlobError {
    /// The Environment refused or couldn't be asked.
    Daemon(String),
    /// The ask was lost in a way waiting can fix: the connection or route
    /// dropped.
    Dropped(String),
    /// The bytes couldn't be kept on this Machine.
    Cache(String),
}

impl fmt::Display for BlobError {
    /// Writes this failure to `out`, returning the formatter's result.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Daemon(why) | Self::Dropped(why) => {
                write!(out, "the Environment couldn't give the file: {why}")
            }
            Self::Cache(why) => write!(out, "the file couldn't be kept on this Machine: {why}"),
        }
    }
}

impl std::error::Error for BlobError {}

impl From<ClientError> for BlobError {
    /// Returns `error` as a blob's, a transient one kept apart.
    fn from(error: ClientError) -> Self {
        if error.is_transient() {
            Self::Dropped(error.to_string())
        } else {
            Self::Daemon(error.to_string())
        }
    }
}

type Key = (String, BlobPlace);
type Slot = Arc<OnceCell<Result<PathBuf, BlobError>>>;

/// The app's blob cache. Cheap to clone; clones share the reads in flight.
#[derive(Clone)]
pub(crate) struct Blobs {
    dir: PathBuf,
    inflight: Arc<Mutex<HashMap<Key, Slot>>>,
}

impl Global for Blobs {}

impl Blobs {
    /// A cache keeping its files in `dir`, which is made when first written.
    pub(crate) fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            inflight: Arc::default(),
        }
    }

    /// The app's cache, made on first use under the own daemon's
    /// `app_cache_dir` (the temporary folder before it has answered) and
    /// swept of old files then.
    pub(crate) fn get(cx: &mut App) -> Self {
        if let Some(blobs) = cx.try_global::<Self>() {
            return blobs.clone();
        }
        let dir = std::env::temp_dir().join("ensemblr-app-cache");
        let blobs = Self::new(dir.join("blobs"));
        cx.set_global(blobs.clone());
        blobs
    }

    /// Keeps the cache where `places` says, once the own daemon has said it.
    pub(crate) fn place(cx: &mut App, places: &ensemblr_core::paths::Places) {
        let dir = places.app_cache_dir().join("blobs");
        if cx
            .try_global::<Self>()
            .is_some_and(|blobs| blobs.dir == dir)
        {
            return;
        }
        let blobs = Self::new(dir);
        blobs.sweep();
        cx.set_global(blobs);
    }

    /// The local file for `place` on the Environment `client` reaches: the
    /// path `own` when it is on this Machine (the daemon's disk is ours),
    /// else the cached bytes read through the client. Run it on the app's
    /// I/O runtime.
    ///
    /// # Errors
    ///
    /// [`BlobError`] when the Environment can't give the bytes or they
    /// can't be kept.
    pub(crate) async fn local(
        &self,
        client: &Client,
        own: PathBuf,
        place: BlobPlace,
    ) -> Result<PathBuf, BlobError> {
        if client.socket().is_some() {
            return Ok(own);
        }
        self.read(client, place).await
    }

    /// The cached bytes of `place` read through `client`, whatever Machine it
    /// reaches: for a place no daemon path names. Run it on the app's I/O
    /// runtime.
    ///
    /// # Errors
    ///
    /// As [`Self::local`].
    pub(crate) async fn read(
        &self,
        client: &Client,
        place: BlobPlace,
    ) -> Result<PathBuf, BlobError> {
        let key = (client.route(), place.clone());
        let slot = self.slot(key.clone());
        let dir = self.dir.clone();
        let reading = client.clone();
        let made = slot
            .get_or_init(|| async move { fetch(&reading, &dir, place).await })
            .await
            .clone();
        let mut inflight = self.inflight.lock().unwrap_or_else(PoisonError::into_inner);
        if inflight
            .get(&key)
            .is_some_and(|held| Arc::ptr_eq(held, &slot))
        {
            inflight.remove(&key);
        }
        made
    }

    fn slot(&self, key: Key) -> Slot {
        let mut inflight = self.inflight.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(inflight.entry(key).or_default())
    }

    /// Where the files of one Workspace on another Machine are laid out as
    /// they are there, by link to their cached bytes, so a Markdown preview
    /// can draw an image by its place in the worktree.
    pub(crate) fn tree_root(&self, workspace: &str) -> PathBuf {
        let safe: String = workspace
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        self.dir.join("trees").join(safe)
    }

    /// Links `repo`, a path inside the worktree, under `root` to `target`.
    ///
    /// # Errors
    ///
    /// When the link can't be made.
    pub(crate) fn link_in_tree(root: &Path, repo: &str, target: &Path) -> std::io::Result<()> {
        let at = root.join(repo);
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let _old = std::fs::remove_file(&at);
        std::os::unix::fs::symlink(target, at)
    }

    /// Removes cached files not touched for [`KEEP_DAYS`] days.
    pub(crate) fn sweep(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let limit = std::time::Duration::from_secs(KEEP_DAYS * 24 * 3600);
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.elapsed().ok())
                .is_some_and(|age| age > limit);
            if old {
                let _gone = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Reads `place` through `client` into `dir` unless its hash is there already,
/// and answers the file's path.
///
/// # Errors
///
/// A [`BlobError`] when the read or the write fails.
async fn fetch(client: &Client, dir: &Path, place: BlobPlace) -> Result<PathBuf, BlobError> {
    let stat = client.stat_blob(place.clone()).await?;
    let target = dir.join(file_name(&stat));
    if target.is_file() {
        touch(&target);
        return Ok(target);
    }
    let (read, bytes) = client.read_blob_all(place).await?;
    let target = dir.join(file_name(&read));
    write_atomically(&target, &bytes).map_err(|error| BlobError::Cache(error.to_string()))?;
    Ok(target)
}

/// `<hash>.<ext>`: the extension lets the system's opener and GPUI know the
/// kind.
fn file_name(stat: &BlobStat) -> String {
    let hash: String = stat
        .hash
        .0
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    match stat.media_type.as_deref().and_then(extension_of) {
        Some(ext) => format!("{hash}.{ext}"),
        None => hash,
    }
}

fn extension_of(media_type: &str) -> Option<&'static str> {
    Some(match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "image/avif" => "avif",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        _ => return None,
    })
}

fn touch(path: &Path) {
    if let Ok(file) = std::fs::File::options().write(true).open(path) {
        let _set = file.set_modified(std::time::SystemTime::now());
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::BlobHash;

    use super::*;

    fn stat(hash: &str, media_type: Option<&str>) -> BlobStat {
        BlobStat {
            hash: BlobHash(hash.to_owned()),
            size: 1,
            media_type: media_type.map(str::to_owned),
        }
    }

    #[test]
    fn a_cached_file_is_named_by_its_hash_and_kind() {
        assert_eq!(file_name(&stat("ab12", Some("image/png"))), "ab12.png");
        assert_eq!(file_name(&stat("ab12", None)), "ab12");
        // A hash that isn't plain hex can't climb out of the folder.
        assert_eq!(file_name(&stat("../x", None)), "x");
    }

    #[test]
    fn a_tree_links_a_repo_path_to_its_cached_bytes_and_stays_inside_its_root() {
        let dir = tempfile::tempdir().unwrap();
        let blobs = Blobs::new(dir.path().to_path_buf());
        let root = blobs.tree_root("../a-1/..");
        assert_eq!(root, dir.path().join("trees").join("a-1"));
        let cached = dir.path().join("h.png");
        std::fs::write(&cached, b"png").unwrap();
        Blobs::link_in_tree(&root, "docs/img/a.png", &cached).unwrap();
        assert_eq!(std::fs::read(root.join("docs/img/a.png")).unwrap(), b"png");
        // A newer file replaces the link.
        let newer = dir.path().join("h2.png");
        std::fs::write(&newer, b"new").unwrap();
        Blobs::link_in_tree(&root, "docs/img/a.png", &newer).unwrap();
        assert_eq!(std::fs::read(root.join("docs/img/a.png")).unwrap(), b"new");
    }

    #[test]
    fn the_sweep_keeps_fresh_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("fresh"), b"x").unwrap();
        Blobs::new(dir.path().to_path_buf()).sweep();
        assert!(dir.path().join("fresh").exists());
    }
    async fn read_json(stream: &mut tokio::net::UnixStream) -> Option<serde_json::Value> {
        use tokio::io::AsyncReadExt as _;
        let size = stream.read_u32().await.ok()?;
        let mut bytes = vec![0; size as usize];
        stream.read_exact(&mut bytes).await.unwrap();
        Some(serde_json::from_slice(&bytes).unwrap())
    }

    async fn write_json(stream: &mut tokio::net::UnixStream, value: serde_json::Value) {
        use tokio::io::AsyncWriteExt as _;
        let bytes = serde_json::to_vec(&value).unwrap();
        stream
            .write_u32(u32::try_from(bytes.len()).unwrap())
            .await
            .unwrap();
        stream.write_all(&bytes).await.unwrap();
    }

    #[tokio::test]
    async fn reopening_a_remote_image_reads_its_changed_bytes() {
        use serde_json::json;
        use sha2::{Digest as _, Sha256};
        use std::sync::atomic::{AtomicBool, Ordering};
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("daemon.sock");
        let listener = tokio::net::UnixListener::bind(&socket).unwrap();
        let changed = Arc::new(AtomicBool::new(false));
        let remote = Arc::clone(&changed);
        let serving = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_json(&mut stream).await.unwrap();
            write_json(&mut stream, json!({"outcome":"welcome", "protocol":ensemblr_client::PROTOCOL_VERSION,"daemon":"test"})).await;
            while let Some(frame) = read_json(&mut stream).await {
                let bytes = if remote.load(Ordering::SeqCst) {
                    b"new"
                } else {
                    b"old"
                };
                let response = if frame["request"]["blob"] == "stat" {
                    json!({"type":"blob_stat", "hash":format!("{:x}", Sha256::digest(bytes)),"size":3,"media_type":"image/png"})
                } else {
                    let chunk = ensemblr_client::BlobChunk::new(0, bytes);
                    json!({"type":"blob_chunk", "offset":0,"bytes":chunk.bytes})
                };
                write_json(
                    &mut stream,
                    json!({"frame":"response","id":frame["id"],"outcome":{"ok":response}}),
                )
                .await;
            }
        });
        let client = Client::dial(
            Arc::new(ensemblr_client::SocketDial { socket }),
            "blob-test",
        )
        .await
        .unwrap();
        let blobs = Blobs::new(dir.path().join("cache"));
        let place = BlobPlace::WorkspaceFile {
            workspace: ensemblr_core::WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
            worktree: None,
            file: ensemblr_client::FileRef::Workspace {
                path: ensemblr_core::RepoPath::parse("image.png").unwrap(),
            },
        };
        let first = blobs
            .local(&client, PathBuf::new(), place.clone())
            .await
            .unwrap();
        assert_eq!(std::fs::read(first).unwrap(), b"old");
        changed.store(true, Ordering::SeqCst);
        let second = blobs.local(&client, PathBuf::new(), place).await.unwrap();
        assert_eq!(std::fs::read(second).unwrap(), b"new");
        serving.abort();
    }
}
