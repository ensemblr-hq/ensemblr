//! The attachment store (phase 8, Builder C; `apps/ensemblr/GLOSSARY.md`
//! Attachment): what the composer attaches, stored by content in the
//! Workspace's worktree the moment it is attached, or referenced where it
//! is.
//!
//! - A file or folder of the Workspace is referenced: its path, checked to
//!   stay inside the worktree once resolved (a symbolic link out of it is
//!   outside), relative to it.
//! - A file from outside is copied up to
//!   [`ensemblr_core::attachment::COPY_MAX`] and referenced by its
//!   absolute path above that; one the app wrote for this
//!   (`remove_after`) is always copied, up to
//!   [`ensemblr_core::attachment::STORE_MAX`], then removed. Only a file
//!   under the system's temporary directory is ever removed, so a client's
//!   mistake can't delete the user's own. A folder from outside isn't
//!   attached: `folder_outside_workspace`, and the app offers to link it
//!   instead (phase 11).
//! - Text is stored, up to `STORE_MAX`, under the name it came with.
//!
//! A payload is named after its first bytes
//! ([`ensemblr_core::attachment::file_name`]) and stored at
//! `<worktree>/.context/attachments/<sha256>/<name>`
//! ([`ensemblr_core::attachment::stored_path`]): written to a temporary
//! file in that directory, then hard-linked into place, so no reader sees
//! half a file and two writers of the same payload converge. Equal bytes
//! under an equal name are stored once. `.context/` is git-ignored
//! (phase 4). Phases 9 and 10 store a terminal selection, a diff and
//! review threads through [`store`] too.

use std::fs::{self, File};
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::attachment::{
    self, Attachment, AttachmentKind, COPY_MAX, HEAD_BYTES, STORE_DIR, STORE_MAX,
};
use ensemblr_protocol::{AttachmentProblem, AttachmentSource, Failure};
use rustix::fs::{Mode, OFlags};
use sha2::{Digest as _, Sha256};

use crate::context_files;
use crate::shared::Shared;

/// Stores or references `source` for `workspace`'s composer, off the
/// async runtime's threads.
///
/// # Errors
///
/// `unknown_workspace`; `no_live_workspace` for an archived one;
/// `attachment` (`unreadable`, `too_large`, `folder_outside_workspace`);
/// `invalid_request` for a Workspace path that leaves the worktree or a
/// name that isn't one path component.
pub(crate) async fn store(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    source: AttachmentSource,
) -> Result<Attachment, Failure> {
    let worktree = crate::workspaces::live_worktree(shared, workspace)?;
    if let AttachmentSource::Uploaded { upload, .. } = &source {
        // The file keeps the name the upload was started with.
        let file = crate::uploads::take(*upload, workspace)?;
        return tokio::task::spawn_blocking(move || {
            let attached = external(&worktree, &file, true);
            crate::uploads::discard(&file);
            attached
        })
        .await
        .map_err(|error| {
            tracing::warn!(%error, "the attachment store's task failed");
            Failure::Internal
        })?;
    }
    tokio::task::spawn_blocking(move || resolve(&worktree, source))
        .await
        .map_err(|error| {
            tracing::warn!(%error, "the attachment store's task failed");
            Failure::Internal
        })?
}

fn resolve(worktree: &Path, source: AttachmentSource) -> Result<Attachment, Failure> {
    match source {
        AttachmentSource::Workspace { path } => in_worktree(worktree, &path),
        AttachmentSource::External { path, remove_after } => {
            let owned = remove_after && removable(&path);
            // A drop from inside the worktree is the Workspace's own file:
            // referenced where it is, never copied.
            if !owned
                && path.is_absolute()
                && let Ok(inside) = in_worktree(worktree, &path)
            {
                return Ok(inside);
            }
            let attached = external(worktree, &path, owned);
            if owned {
                remove(&path);
            }
            attached
        }
        // `store` took a finished upload before it got here.
        AttachmentSource::Uploaded { .. } => Err(invalid("upload")),
        AttachmentSource::Text { text, kind, name } => stored_text(worktree, &text, kind, &name),
    }
}

/// A file or folder of the Workspace, referenced relative to its worktree.
fn in_worktree(worktree: &Path, path: &Path) -> Result<Attachment, Failure> {
    let root = fs::canonicalize(worktree).map_err(|error| internal(&error, worktree))?;
    let resolved = fs::canonicalize(root.join(path)).map_err(|_| unreadable(path))?;
    let relative = match resolved.strip_prefix(&root) {
        Ok(relative) if !relative.as_os_str().is_empty() => relative.to_owned(),
        _ => return Err(invalid("path")),
    };
    let metadata = fs::metadata(&resolved).map_err(|_| unreadable(path))?;
    Ok(reference(relative, &metadata))
}

/// A file from outside the Workspace: copied into the store when `owned`
/// (the app wrote it) or small enough, else referenced. A folder is
/// refused: a chat reads one through a linked directory (phase 11).
fn external(worktree: &Path, path: &Path, owned: bool) -> Result<Attachment, Failure> {
    if !path.is_absolute() {
        return Err(invalid("path"));
    }
    // Non-blocking, so a FIFO with no writer doesn't hang the open; what it
    // opened is judged by the descriptor, which can't be swapped.
    let mut file = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|_| unreadable(path))?;
    let metadata = file.metadata().map_err(|_| unreadable(path))?;
    if metadata.is_dir() {
        return Err(Failure::Attachment {
            problem: AttachmentProblem::FolderOutsideWorkspace {
                path: path.to_owned(),
            },
        });
    }
    if !metadata.is_file() {
        return Err(unreadable(path));
    }
    let bytes = metadata.len();
    if !owned && bytes > COPY_MAX {
        return Ok(reference(path.to_owned(), &metadata));
    }
    if bytes > STORE_MAX {
        return Err(too_large(bytes));
    }
    let head = head(&mut file).map_err(|_| unreadable(path))?;
    let declared = path.file_name().map(|name| name.to_string_lossy());
    let name = attachment::file_name(declared.as_deref(), &head);
    let (stored, bytes) = put(worktree, &name, &mut head.as_slice().chain(file))?;
    Ok(Attachment {
        kind: attachment::kind_of(&name),
        name,
        path: stored,
        bytes,
        preview: None,
    })
}

/// Text to store: a long paste, a terminal selection, a diff written out.
fn stored_text(
    worktree: &Path,
    text: &str,
    kind: AttachmentKind,
    name: &str,
) -> Result<Attachment, Failure> {
    // A link's page or a Session's id the app attaches itself, never stored
    // text.
    if kind.is_reference()
        || matches!(
            kind,
            AttachmentKind::File | AttachmentKind::Folder | AttachmentKind::Image
        )
    {
        return Err(invalid("kind"));
    }
    let declared = attachment::safe_name(name).ok_or_else(|| invalid("name"))?;
    let bytes = u64::try_from(text.len()).unwrap_or(u64::MAX);
    if bytes > STORE_MAX {
        return Err(too_large(bytes));
    }
    let head = text.as_bytes().get(..HEAD_BYTES).unwrap_or(text.as_bytes());
    let name = attachment::file_name(Some(&declared), head);
    let (stored, bytes) = put(worktree, &name, &mut text.as_bytes())?;
    Ok(Attachment {
        kind,
        name,
        path: stored,
        bytes,
        preview: kind.in_tray().then(|| attachment::preview(text)),
    })
}

/// Something referenced where it is, at `path`.
fn reference(path: PathBuf, metadata: &fs::Metadata) -> Attachment {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let (kind, bytes) = if metadata.is_dir() {
        (AttachmentKind::Folder, 0)
    } else {
        (attachment::kind_of(&name), metadata.len())
    };
    Attachment {
        kind,
        name,
        path,
        bytes,
        preview: None,
    }
}

/// The first [`HEAD_BYTES`] of `file`.
fn head(file: &mut File) -> io::Result<Vec<u8>> {
    let mut head = Vec::with_capacity(HEAD_BYTES);
    let limit = u64::try_from(HEAD_BYTES).unwrap_or(u64::MAX);
    Read::take(&mut *file, limit).read_to_end(&mut head)?;
    Ok(head)
}

/// Writes `payload` into the store under `name`: its path relative to the
/// worktree, and its size.
fn put(worktree: &Path, name: &str, payload: &mut impl Read) -> Result<(PathBuf, u64), Failure> {
    let store = worktree.join(STORE_DIR);
    // A link an agent planted at `.context/` or below refuses the store.
    let made = context_files::dir_inside(worktree, Path::new(STORE_DIR), 0o777);
    let incoming = store.join(format!(".incoming-{}", uuid::Uuid::now_v7()));
    let stored = made
        .and_then(|_| write_hashed(&incoming, payload))
        .and_then(|(sha256, bytes)| Ok((link(worktree, &incoming, &sha256, name)?, bytes)));
    remove(&incoming);
    stored.map_err(|error| match error.kind() {
        io::ErrorKind::FileTooLarge => too_large(STORE_MAX.saturating_add(1)),
        _ => internal(&error, &store),
    })
}

/// Copies `payload` into a new file at `path`: its hex SHA-256 and size.
fn write_hashed(path: &Path, payload: &mut impl Read) -> io::Result<(String, u64)> {
    let mut file = File::create_new(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut bytes = 0;
    loop {
        let read = payload.read(&mut buffer)?;
        let Some(chunk) = buffer.get(..read).filter(|chunk| !chunk.is_empty()) else {
            break;
        };
        hasher.update(chunk);
        file.write_all(chunk)?;
        bytes += u64::try_from(read).unwrap_or(u64::MAX);
        // A source that grew past its stat, or never ends, stops here.
        if bytes > STORE_MAX {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
    }
    Ok((format!("{:x}", hasher.finalize()), bytes))
}

/// Links `incoming` in at `<sha256>/<name>`, or keeps the copy already
/// there: equal bytes under an equal name are stored once.
fn link(worktree: &Path, incoming: &Path, sha256: &str, name: &str) -> io::Result<PathBuf> {
    let relative = attachment::stored_path(sha256, name);
    let target = worktree.join(&relative);
    if let Some(dir) = relative.parent() {
        context_files::dir_inside(worktree, dir, 0o777)?;
    }
    match fs::hard_link(incoming, &target) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
        _ => Ok(relative),
    }
}

/// Whether `path` is under the system's temporary directory, the only
/// place a file the store removes may be.
fn removable(path: &Path) -> bool {
    match (
        fs::canonicalize(std::env::temp_dir()),
        fs::canonicalize(path),
    ) {
        (Ok(temp), Ok(file)) => file.starts_with(temp),
        _ => false,
    }
}

/// Removes `path`, which the store or the app wrote, if it is still there.
fn remove(path: &Path) {
    if let Err(error) = fs::remove_file(path)
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%error, path = %path.display(), "couldn't remove a temporary attachment");
    }
}

fn unreadable(path: &Path) -> Failure {
    Failure::Attachment {
        problem: AttachmentProblem::Unreadable {
            path: path.to_owned(),
        },
    }
}

const fn too_large(bytes: u64) -> Failure {
    Failure::Attachment {
        problem: AttachmentProblem::TooLarge {
            bytes,
            cap: STORE_MAX,
        },
    }
}

fn invalid(field: &str) -> Failure {
    Failure::InvalidRequest {
        field: field.to_owned(),
    }
}

fn internal(error: &io::Error, path: &Path) -> Failure {
    tracing::warn!(%error, path = %path.display(), "the attachment store failed");
    Failure::Internal
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use ensemblr_core::attachment::AttachmentKind;

    use super::{external, put, stored_text};

    #[test]
    fn a_dot_context_that_links_outside_refuses_the_store() {
        let worktree = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), worktree.path().join(".context")).unwrap();

        let stored = stored_text(worktree.path(), "hello", AttachmentKind::Text, "note.txt");

        assert!(stored.is_err());
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_source_longer_than_the_cap_is_refused_and_leaves_nothing_behind() {
        let worktree = tempfile::tempdir().unwrap();

        let stored = put(worktree.path(), "zero.bin", &mut std::io::repeat(0));

        assert!(stored.is_err());
        let store = worktree.path().join(ensemblr_core::attachment::STORE_DIR);
        assert_eq!(std::fs::read_dir(store).unwrap().count(), 0);
    }

    #[test]
    fn an_external_fifo_is_refused_without_waiting_for_a_writer() {
        let worktree = tempfile::tempdir().unwrap();
        let fifo = worktree.path().join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());

        let attached = external(worktree.path(), &fifo, false);

        assert!(attached.is_err());
    }
}
