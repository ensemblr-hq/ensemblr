//! Uploads (ADR 0193): `Request::Upload` → `UploadStarted` or `Done`. The app
//! on another Machine gives the daemon a file in chunks; each upload lives in
//! its own folder under `<data>/uploads/` (mode 0700, the file 0600), named
//! by its id, never by what the app called the file. A finished upload waits
//! for `AttachmentSource::Uploaded`, which copies it into the store
//! ([`take`]) and removes it. An upload nobody finishes or attaches is swept
//! after an hour; the sweep runs at each request, and takes folders a
//! previous run left too.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::os::unix::fs::{DirBuilderExt as _, FileExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use ensemblr_core::attachment::STORE_MAX;
use ensemblr_core::{UploadId, WorkspaceId};
use ensemblr_protocol::{
    BLOB_CHUNK_MAX, BlobChunk, BlobHash, Failure, Response, UploadFailure, UploadRequest,
    UploadStarted,
};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use crate::shared::Shared;
use crate::workspaces;

/// How long an upload may sit untouched.
const SWEEP_AFTER: Duration = Duration::from_hours(1);

/// The most one `Chunk` carries: the half of a blob read, so base64 and the
/// frame around it stay far under the frame limit.
const CHUNK: u32 = BLOB_CHUNK_MAX / 2;

/// The most every upload not yet attached may reserve together: twenty
/// attachments at the store's limit. Abandoned ones count until swept.
const RESERVED_MAX: u64 = 20 * STORE_MAX;

/// The most uploads not yet attached at once, whatever their size: an
/// empty one still holds a folder, a file and a place in the registry.
const WAITING_MAX: usize = 256;

/// The longest file name kept, in bytes.
const NAME_MAX: usize = 200;

/// One upload in progress or finished.
struct Upload {
    workspace: WorkspaceId,
    /// Its folder, `<data>/uploads/<id>`.
    folder: PathBuf,
    /// The file in it.
    file: PathBuf,
    size: u64,
    received: u64,
    hasher: Sha256,
    finished: bool,
    touched: Instant,
}

/// The uploads of every daemon in this process, by id: an id is a v7 UUID,
/// so two daemons never share one. Each daemon's limits and sweep count
/// only its own, those under its uploads folder.
static UPLOADS: LazyLock<Mutex<HashMap<UploadId, Upload>>> = LazyLock::new(Mutex::default);

/// The folders of taken uploads until [`discard`] removes them: no sweep
/// takes one meanwhile, however long its copy runs. Locked after the
/// registry when both are.
static TAKEN: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);

/// The folders of taken uploads, locked.
fn taken() -> MutexGuard<'static, HashSet<PathBuf>> {
    TAKEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The registry of uploads, locked.
fn registry() -> MutexGuard<'static, HashMap<UploadId, Upload>> {
    UPLOADS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn refuse(failure: UploadFailure) -> Failure {
    Failure::Upload(failure)
}

fn root(shared: &Shared) -> PathBuf {
    shared.config.places.data_dir.join("uploads")
}

/// `Request::Upload`: answers `request` for the daemon in `shared`.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: UploadRequest,
) -> Result<Response, Failure> {
    let uploads = root(shared);
    if let UploadRequest::Start { workspace, .. } = &request {
        workspaces::live_worktree(shared, *workspace)?;
    }
    tokio::task::spawn_blocking(move || {
        sweep(&uploads, SWEEP_AFTER);
        run(&uploads, request)
    })
    .await
    .map_err(|error| {
        tracing::error!(%error, "an upload's task failed");
        Failure::Internal
    })?
}

/// Carries out `request` on the uploads under `uploads`, its Workspace
/// already checked, and returns the answer.
fn run(uploads: &Path, request: UploadRequest) -> Result<Response, Failure> {
    match request {
        UploadRequest::Start {
            workspace,
            name,
            size,
        } => start(uploads, workspace, &name, size),
        UploadRequest::Chunk {
            upload,
            offset,
            bytes,
        } => {
            chunk(upload, offset, bytes)?;
            Ok(Response::Done)
        }
        UploadRequest::Finish { upload, hash } => {
            finish(upload, &hash)?;
            Ok(Response::Done)
        }
        UploadRequest::Abort { upload } => {
            abort(upload);
            Ok(Response::Done)
        }
    }
}

/// The file name kept for `name`: its last component, and only if it is a
/// plain one.
fn clean(name: &str) -> Option<String> {
    let last = Path::new(name).file_name()?.to_str()?;
    (!last.is_empty() && last.len() <= NAME_MAX && !last.contains('\0') && last != "..")
        .then(|| last.to_owned())
}

/// Starts an upload of `size` bytes named `name` for `workspace`, in a folder
/// of its own under `uploads`; returns its id and chunk size.
fn start(
    uploads: &Path,
    workspace: WorkspaceId,
    name: &str,
    size: u64,
) -> Result<Response, Failure> {
    if size > STORE_MAX {
        return Err(refuse(UploadFailure::TooLarge { max: STORE_MAX }));
    }
    let name = clean(name).ok_or_else(|| Failure::InvalidRequest {
        field: "name".to_owned(),
    })?;
    let id = UploadId::from_uuid(Uuid::now_v7());
    let folder = uploads.join(id.to_string());
    let file = folder.join(&name);
    let created = (|| {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(uploads)?;
        fs::DirBuilder::new().mode(0o700).create(&folder)?;
        File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)
            .map(drop)
    })();
    if let Err(error) = created {
        tracing::warn!(%error, "couldn't start an upload");
        let _gone = fs::remove_dir_all(&folder);
        return Err(refuse(UploadFailure::Disk));
    }
    let mut known = registry();
    let (waiting, reserved) = known
        .values()
        .filter(|upload| upload.folder.starts_with(uploads))
        .fold((0_usize, 0_u64), |(count, bytes), upload| {
            (count + 1, bytes.saturating_add(upload.size))
        });
    if waiting >= WAITING_MAX || reserved.saturating_add(size) > RESERVED_MAX {
        drop(known);
        tracing::warn!(
            waiting,
            reserved,
            size,
            "refused an upload: too much is waiting already"
        );
        let _gone = fs::remove_dir_all(&folder);
        return Err(refuse(UploadFailure::Disk));
    }
    known.insert(
        id,
        Upload {
            workspace,
            folder,
            file,
            size,
            received: 0,
            hasher: Sha256::new(),
            finished: false,
            touched: Instant::now(),
        },
    );
    Ok(Response::UploadStarted(UploadStarted {
        upload: id,
        chunk: CHUNK,
    }))
}

/// Writes `bytes`, base64 at `offset`, into upload `id`. It writes at the
/// offset, never appends: a write that failed partway left a fragment past
/// what was received, and the retry must overwrite it.
fn chunk(id: UploadId, offset: u64, bytes: String) -> Result<(), Failure> {
    let data = BlobChunk { offset, bytes }
        .decode()
        .ok_or(Failure::InvalidRequest {
            field: "bytes".to_owned(),
        })?;
    let mut uploads = registry();
    let upload = uploads
        .get_mut(&id)
        .filter(|upload| !upload.finished)
        .ok_or_else(|| refuse(UploadFailure::Unknown))?;
    if offset != upload.received {
        return Err(refuse(UploadFailure::OutOfOrder {
            expected: upload.received,
        }));
    }
    let length = u64::try_from(data.len()).unwrap_or(u64::MAX);
    if data.len() > CHUNK as usize || upload.received.saturating_add(length) > upload.size {
        return Err(Failure::InvalidRequest {
            field: "bytes".to_owned(),
        });
    }
    let written = File::options()
        .write(true)
        .open(&upload.file)
        .and_then(|file| {
            file.set_len(upload.received)?;
            file.write_all_at(&data, upload.received)
        });
    if let Err(error) = written {
        tracing::warn!(%error, "couldn't write an upload's chunk");
        return Err(refuse(UploadFailure::Disk));
    }
    upload.hasher.update(&data);
    upload.received += length;
    upload.touched = Instant::now();
    Ok(())
}

/// Marks upload `id` finished if it holds all its bytes and they hash to
/// `hash`; forgets it otherwise.
fn finish(id: UploadId, hash: &BlobHash) -> Result<(), Failure> {
    let mut uploads = registry();
    let upload = uploads
        .get_mut(&id)
        .filter(|upload| !upload.finished)
        .ok_or_else(|| refuse(UploadFailure::Unknown))?;
    let digest = format!("{:x}", upload.hasher.clone().finalize());
    if upload.received != upload.size || digest != hash.0 {
        let folder = upload.folder.clone();
        uploads.remove(&id);
        let _gone = fs::remove_dir_all(folder);
        return Err(refuse(UploadFailure::HashMismatch));
    }
    upload.finished = true;
    upload.touched = Instant::now();
    Ok(())
}

/// Forgets upload `id` and removes its folder.
fn abort(id: UploadId) {
    let gone = registry().remove(&id);
    if let Some(upload) = gone {
        let _gone = fs::remove_dir_all(upload.folder);
    }
}

/// The file of the finished upload `id` for `workspace`, to be copied into
/// the attachment store, and removed afterwards with [`discard`]. The upload
/// is no longer known to the registry once this returns; its folder is kept
/// from the sweep until then.
///
/// # Errors
///
/// `upload` `unknown` when there is no such finished upload, or it is for
/// another Workspace.
pub(crate) fn take(id: UploadId, workspace: WorkspaceId) -> Result<PathBuf, Failure> {
    let mut uploads = registry();
    if !uploads
        .get(&id)
        .is_some_and(|upload| upload.finished && upload.workspace == workspace)
    {
        return Err(refuse(UploadFailure::Unknown));
    }
    let upload = uploads
        .remove(&id)
        .ok_or_else(|| refuse(UploadFailure::Unknown))?;
    taken().insert(upload.folder);
    Ok(upload.file)
}

/// Removes the folder of a taken upload whose file was `file`.
pub(crate) fn discard(file: &Path) {
    let Some(folder) = file.parent() else {
        return;
    };
    if let Err(error) = fs::remove_dir_all(folder)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "couldn't remove an upload's folder");
    }
    taken().remove(folder);
}

/// Removes every upload untouched for `after`, and every folder under
/// `uploads` that is older than `after`, that no upload owns and that isn't
/// taken.
fn sweep(uploads: &Path, after: Duration) {
    let stale: Vec<PathBuf> = {
        let mut map = registry();
        let ids: Vec<UploadId> = map
            .iter()
            .filter(|(_, upload)| {
                upload.folder.starts_with(uploads) && upload.touched.elapsed() > after
            })
            .map(|(id, _)| *id)
            .collect();
        ids.iter()
            .filter_map(|id| map.remove(id))
            .map(|upload| upload.folder)
            .collect()
    };
    for folder in stale {
        let _gone = fs::remove_dir_all(folder);
    }
    let Ok(entries) = fs::read_dir(uploads) else {
        return;
    };
    let known: Vec<PathBuf> = {
        let map = registry();
        let kept = taken();
        map.values()
            .map(|upload| upload.folder.clone())
            .chain(kept.iter().cloned())
            .collect()
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|at| SystemTime::now().duration_since(at).ok())
            .is_some_and(|age| age > after);
        if old && !known.contains(&path) {
            let _gone = fs::remove_dir_all(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::{Duration, SystemTime};

    use ensemblr_core::WorkspaceId;
    use ensemblr_protocol::{BlobChunk, BlobHash, Failure, Response, UploadFailure};
    use sha2::{Digest as _, Sha256};
    use uuid::Uuid;

    use super::{SWEEP_AFTER, chunk, clean, discard, finish, start, sweep, take};

    fn workspace() -> WorkspaceId {
        WorkspaceId::from_uuid(Uuid::now_v7())
    }

    fn started(uploads: &std::path::Path, ws: WorkspaceId, size: u64) -> ensemblr_core::UploadId {
        match start(uploads, ws, "note.txt", size).unwrap() {
            Response::UploadStarted(started) => started.upload,
            other => panic!("{other:?}"),
        }
    }

    fn base64(bytes: &[u8]) -> String {
        BlobChunk::new(0, bytes).bytes
    }

    fn hash(bytes: &[u8]) -> BlobHash {
        BlobHash(format!("{:x}", Sha256::digest(bytes)))
    }

    #[test]
    fn a_taken_upload_in_an_old_folder_outlasts_a_sweep_until_it_is_discarded() {
        let dir = tempfile::tempdir().unwrap();
        let ws = workspace();
        let id = started(dir.path(), ws, 3);
        chunk(id, 0, base64(b"hey")).unwrap();
        finish(id, &hash(b"hey")).unwrap();
        let file = take(id, ws).unwrap();
        let old = SystemTime::now() - SWEEP_AFTER * 2;
        File::open(dir.path().join(id.to_string()))
            .unwrap()
            .set_modified(old)
            .unwrap();

        sweep(dir.path(), SWEEP_AFTER);

        assert_eq!(std::fs::read(&file).unwrap(), b"hey");
        discard(&file);
        assert!(!file.parent().unwrap().exists());
    }

    #[test]
    fn an_upload_in_order_with_its_hash_is_taken_once() {
        let dir = tempfile::tempdir().unwrap();
        let ws = workspace();
        let id = started(dir.path(), ws, 5);

        chunk(id, 0, base64(b"hel")).unwrap();
        chunk(id, 3, base64(b"lo")).unwrap();
        finish(id, &hash(b"hello")).unwrap();
        let file = take(id, ws).unwrap();

        assert_eq!(std::fs::read(&file).unwrap(), b"hello");
        assert_eq!(file.file_name().unwrap(), "note.txt");
        assert!(matches!(
            take(id, ws),
            Err(Failure::Upload(UploadFailure::Unknown))
        ));
        discard(&file);
        assert!(!file.exists());
    }

    #[test]
    fn a_retry_overwrites_a_fragment_a_failed_write_left() {
        use std::io::Write as _;

        let dir = tempfile::tempdir().unwrap();
        let ws = workspace();
        let id = started(dir.path(), ws, 5);
        chunk(id, 0, base64(b"hel")).unwrap();
        let file = super::registry()[&id].file.clone();
        std::fs::OpenOptions::new()
            .append(true)
            .open(&file)
            .unwrap()
            .write_all(b"junk")
            .unwrap();

        chunk(id, 3, base64(b"lo")).unwrap();
        finish(id, &hash(b"hello")).unwrap();

        assert_eq!(std::fs::read(take(id, ws).unwrap()).unwrap(), b"hello");
    }

    #[test]
    fn a_chunk_out_of_order_is_refused_with_where_it_should_start() {
        let dir = tempfile::tempdir().unwrap();
        let id = started(dir.path(), workspace(), 5);

        let refused = chunk(id, 2, base64(b"lo"));

        assert!(matches!(
            refused,
            Err(Failure::Upload(UploadFailure::OutOfOrder { expected: 0 }))
        ));
    }

    #[test]
    fn a_wrong_hash_removes_the_upload() {
        let dir = tempfile::tempdir().unwrap();
        let ws = workspace();
        let id = started(dir.path(), ws, 2);
        chunk(id, 0, base64(b"hi")).unwrap();

        let refused = finish(id, &hash(b"ho"));

        assert!(matches!(
            refused,
            Err(Failure::Upload(UploadFailure::HashMismatch))
        ));
        assert!(matches!(
            take(id, ws),
            Err(Failure::Upload(UploadFailure::Unknown))
        ));
    }

    #[test]
    fn another_workspace_cannot_take_a_finished_upload() {
        let dir = tempfile::tempdir().unwrap();
        let id = started(dir.path(), workspace(), 0);
        finish(id, &hash(b"")).unwrap();

        assert!(take(id, workspace()).is_err());
    }

    #[test]
    fn a_file_over_the_store_is_refused_up_front() {
        let dir = tempfile::tempdir().unwrap();

        let refused = start(
            dir.path(),
            workspace(),
            "big",
            ensemblr_core::attachment::STORE_MAX + 1,
        );

        assert!(matches!(
            refused,
            Err(Failure::Upload(UploadFailure::TooLarge { .. }))
        ));
    }

    #[test]
    fn uploads_waiting_past_the_reserve_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let ws = workspace();
        let full = super::RESERVED_MAX / super::STORE_MAX;
        let ids: Vec<_> = (0..full)
            .map(|_| started(dir.path(), ws, super::STORE_MAX))
            .collect();

        let refused = start(dir.path(), ws, "one.png", 1);
        for id in ids {
            super::abort(id);
        }
        let after = start(dir.path(), ws, "one.png", 1);

        assert!(matches!(refused, Err(Failure::Upload(UploadFailure::Disk))));
        assert!(after.is_ok());
    }

    #[test]
    fn many_empty_uploads_waiting_are_refused_too() {
        let dir = tempfile::tempdir().unwrap();
        let ws = workspace();
        let ids: Vec<_> = (0..super::WAITING_MAX)
            .map(|_| started(dir.path(), ws, 0))
            .collect();

        let refused = start(dir.path(), ws, "one.png", 0);
        let elsewhere = tempfile::tempdir().unwrap();
        let other_daemon = start(elsewhere.path(), ws, "one.png", 0);
        for id in ids {
            super::abort(id);
        }

        assert!(matches!(refused, Err(Failure::Upload(UploadFailure::Disk))));
        let Ok(Response::UploadStarted(other)) = other_daemon else {
            panic!("another uploads folder has its own limit: {other_daemon:?}");
        };
        super::abort(other.upload);
    }

    #[test]
    fn a_name_keeps_its_last_plain_component() {
        assert_eq!(clean("../../etc/passwd").as_deref(), Some("passwd"));
        assert_eq!(clean("a/b.txt").as_deref(), Some("b.txt"));
        assert_eq!(clean(".."), None);
        assert_eq!(clean(""), None);
    }

    #[test]
    fn an_idle_upload_is_swept_and_its_folder_goes() {
        let dir = tempfile::tempdir().unwrap();
        let ws = workspace();
        let id = started(dir.path(), ws, 1);
        let folder = dir.path().join(id.to_string());
        assert!(folder.is_dir());

        sweep(dir.path(), Duration::ZERO);

        assert!(!folder.exists());
        assert!(chunk(id, 0, base64(b"x")).is_err());
    }

    #[test]
    fn upload_folders_are_private() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let id = started(dir.path(), workspace(), 1);

        let folder = dir.path().join(id.to_string());
        let mode =
            |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&folder), 0o700);
        assert_eq!(mode(&folder.join("note.txt")), 0o600);
    }
}
