//! How the unsandboxed daemon touches files under a worktree's `.context/`,
//! a folder the sandboxed agent can write: it can plant a link there that
//! points anywhere the daemon can reach. A directory here is made one
//! component at a time and never entered through a link, and a file is
//! opened without following a link (`O_NOFOLLOW`).

use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use rustix::fs::OFlags;

/// The Child worktrees whose `.context` is the link the daemon made to the
/// root's (ADR 0249): the child's canonical folder, then the link's target.
static CONTEXT_LINKS: Mutex<BTreeMap<PathBuf, PathBuf>> = Mutex::new(BTreeMap::new());

/// Remembers that `child`'s `.context` is the daemon's own link to `root`'s,
/// so [`dir_inside`] follows that one link and no other. Nothing is
/// remembered unless the link there points exactly at the root's `.context`.
///
/// # Arguments
///
/// * `child` - The Child worktree's folder.
/// * `root` - The root worktree's folder.
///
/// # Errors
///
/// A folder can't be resolved, or `child/.context` isn't a link to
/// `root/.context`.
pub(crate) fn trust_context_link(child: &Path, root: &Path) -> io::Result<()> {
    let child = fs::canonicalize(child)?;
    let target = fs::canonicalize(root)?.join(".context");
    if fs::read_link(child.join(".context"))? != target {
        return Err(refused(&child.join(".context")));
    }
    CONTEXT_LINKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(child, target);
    Ok(())
}

/// Forgets `child`'s remembered `.context` link, as its folder is removed.
/// Nothing happens when the folder can't be resolved or none was remembered.
///
/// # Arguments
///
/// * `child` - The Child worktree's folder, still on disk.
pub(crate) fn forget_context_link(child: &Path) {
    if let Ok(child) = fs::canonicalize(child) {
        CONTEXT_LINKS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&child);
    }
}

/// The root's `.context/` that `link`, the `.context` of the canonical
/// folder `child`, leads to, when it is the link [`trust_context_link`]
/// remembered and the root's `.context/` is still a real directory of the
/// root: a link planted there since leads somewhere else, and answers `None`.
fn trusted_context(child: &Path, link: &Path) -> Option<PathBuf> {
    let target = CONTEXT_LINKS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(child)
        .cloned()?;
    (fs::read_link(link).ok()? == target && fs::canonicalize(&target).ok()? == target)
        .then_some(target)
}

/// The root's `.context/` that `worktree`'s own `.context` links to, when it
/// is the link the daemon made for a Child worktree: what is under it is the
/// child's own. `None` for a root worktree and for any other link.
pub(crate) fn shared_context(worktree: &Path) -> Option<PathBuf> {
    let base = fs::canonicalize(worktree).ok()?;
    trusted_context(&base, &base.join(".context"))
}

/// `relative` under `worktree`, made when missing, every component a real
/// directory of the worktree: a link, even one to a directory, is refused
/// (`InvalidInput`), so the answer is inside the canonical worktree. The one
/// exception is a Child worktree's own `.context`, the link the daemon made
/// to the root's (ADR 0249): the answer is then inside the root's `.context/`.
///
/// Each component is made first, then looked at: a directory another Session
/// made a moment ago is used, and a link is refused either way.
pub(crate) fn dir_inside(worktree: &Path, relative: &Path, mode: u32) -> io::Result<PathBuf> {
    let base = fs::canonicalize(worktree)?;
    let mut dir = base.clone();
    for part in relative.components() {
        let Component::Normal(name) = part else {
            return Err(refused(relative));
        };
        dir.push(name);
        match DirBuilder::new().mode(mode).create(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let metadata = fs::symlink_metadata(&dir)?;
                let trusted = (metadata.file_type().is_symlink() && dir == base.join(".context"))
                    .then(|| trusted_context(&base, &dir))
                    .flatten();
                if let Some(target) = trusted {
                    dir = target;
                    if !fs::symlink_metadata(&dir)?.is_dir() {
                        return Err(refused(&dir));
                    }
                } else if !metadata.is_dir() {
                    return Err(refused(&dir));
                }
            }
            Err(error) => return Err(error),
        }
    }
    Ok(dir)
}

/// `path` for writing, a new file each time, never through a link; a link,
/// a pipe, a device or a hard link planted there is refused
/// (`InvalidInput`) rather than written.
pub(crate) fn create_nofollow(path: &Path) -> io::Result<File> {
    // A file already there is unlinked and made again, never emptied: an
    // entry swapped for a hard link after the look loses only that entry,
    // and the file elsewhere keeps what it holds.
    match create_new(path) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let metadata = fs::symlink_metadata(path)?;
            if !metadata.is_file() || metadata.nlink() != 1 {
                return Err(refused(path));
            }
            fs::remove_file(path)?;
            create_new(path)
        }
        made => made,
    }
}

/// `path` made, `O_EXCL`: whatever is there already, a link included, is
/// `AlreadyExists`.
fn create_new(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o666)
        .open(path)
}

/// Up to `max` bytes of the regular file at `path`: a link, a pipe or a
/// device is refused (`InvalidInput`) rather than read.
pub(crate) fn read_capped(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    open_plain(path)?.take(max).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The last `window` bytes of the regular file at `path`, refused as
/// [`read_capped`] refuses, and how many bytes came before them.
pub(crate) fn read_tail(path: &Path, window: u64) -> io::Result<(Vec<u8>, u64)> {
    let mut file = open_plain(path)?;
    let skipped = file.metadata()?.len().saturating_sub(window);
    file.seek(SeekFrom::Start(skipped))?;
    let mut bytes = Vec::new();
    file.take(window).read_to_end(&mut bytes)?;
    Ok((bytes, skipped))
}

/// The regular file at `path`, opened to read without following a link.
pub(crate) fn open_plain(path: &Path) -> io::Result<File> {
    // `O_NONBLOCK` keeps the open of a planted pipe from waiting for a writer.
    let flags = nofollow() | OFlags::NONBLOCK.bits().cast_signed();
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(flags)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(refused(path));
    }
    Ok(file)
}

fn nofollow() -> i32 {
    OFlags::NOFOLLOW.bits().cast_signed()
}

fn refused(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("{} isn't a plain path of the worktree", path.display()),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::{
        create_nofollow, dir_inside, forget_context_link, read_capped, read_tail,
        trust_context_link,
    };

    #[test]
    fn a_dot_context_that_links_outside_is_refused_and_nothing_is_made_there() {
        let worktree = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), worktree.path().join(".context")).unwrap();

        let made = dir_inside(worktree.path(), ".context/attachments".as_ref(), 0o755);

        assert!(made.is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_forgotten_context_link_is_no_longer_followed() {
        let (root, child) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let context = fs::canonicalize(root.path()).unwrap().join(".context");
        fs::create_dir(&context).unwrap();
        symlink(&context, child.path().join(".context")).unwrap();
        trust_context_link(child.path(), root.path()).unwrap();

        forget_context_link(child.path());

        assert!(dir_inside(child.path(), ".context/summaries".as_ref(), 0o755).is_err());
    }

    #[test]
    fn a_childs_trusted_context_link_is_followed_to_the_roots() {
        let (root, child) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let context = fs::canonicalize(root.path()).unwrap().join(".context");
        fs::create_dir(&context).unwrap();
        symlink(&context, child.path().join(".context")).unwrap();
        trust_context_link(child.path(), root.path()).unwrap();

        let made = dir_inside(child.path(), ".context/summaries".as_ref(), 0o755).unwrap();

        assert_eq!(made, context.join("summaries"));
    }

    #[test]
    fn a_context_link_nobody_trusted_or_that_moved_is_refused() {
        let (root, child) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let outside = tempfile::tempdir().unwrap();
        let context = fs::canonicalize(root.path()).unwrap().join(".context");
        fs::create_dir(&context).unwrap();
        symlink(&context, child.path().join(".context")).unwrap();
        assert!(dir_inside(child.path(), ".context/x".as_ref(), 0o755).is_err());

        trust_context_link(child.path(), root.path()).unwrap();
        fs::remove_file(child.path().join(".context")).unwrap();
        symlink(outside.path(), child.path().join(".context")).unwrap();
        assert!(dir_inside(child.path(), ".context/x".as_ref(), 0o755).is_err());

        fs::remove_file(child.path().join(".context")).unwrap();
        symlink(&context, child.path().join(".context")).unwrap();
        fs::remove_dir(&context).unwrap();
        symlink(outside.path(), &context).unwrap();
        assert!(dir_inside(child.path(), ".context/x".as_ref(), 0o755).is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_missing_directory_is_made_inside_the_worktree() {
        let worktree = tempfile::tempdir().unwrap();

        let made = dir_inside(worktree.path(), ".context/a/b".as_ref(), 0o755).unwrap();

        assert!(made.starts_with(fs::canonicalize(worktree.path()).unwrap()));
        assert!(made.is_dir());
    }

    #[test]
    fn a_file_that_is_a_link_is_neither_read_nor_written_through() {
        let worktree = tempfile::tempdir().unwrap();
        let secret = tempfile::NamedTempFile::new().unwrap();
        fs::write(secret.path(), "secret").unwrap();
        let link = worktree.path().join("log");
        symlink(secret.path(), &link).unwrap();

        assert!(read_capped(&link, 100).is_err());
        assert!(create_nofollow(&link).is_err());
        assert_eq!(fs::read_to_string(secret.path()).unwrap(), "secret");
    }

    #[test]
    fn a_hard_link_to_a_file_elsewhere_is_not_emptied() {
        let worktree = tempfile::tempdir().unwrap();
        let elsewhere = worktree.path().join("elsewhere");
        fs::write(&elsewhere, "kept").unwrap();
        let log = worktree.path().join("job.log");
        fs::hard_link(&elsewhere, &log).unwrap();

        assert!(create_nofollow(&log).is_err());
        assert_eq!(fs::read_to_string(&elsewhere).unwrap(), "kept");
    }

    #[test]
    fn a_file_written_again_is_replaced_not_emptied() {
        let worktree = tempfile::tempdir().unwrap();
        let log = worktree.path().join("job.log");
        fs::write(&log, "old and long").unwrap();
        let mut before = fs::File::open(&log).unwrap();

        std::io::Write::write_all(&mut create_nofollow(&log).unwrap(), b"new").unwrap();

        assert_eq!(fs::read_to_string(&log).unwrap(), "new");
        // The old inode was never truncated: what a link to it held stays.
        let mut kept = String::new();
        std::io::Read::read_to_string(&mut before, &mut kept).unwrap();
        assert_eq!(kept, "old and long");
    }

    #[test]
    fn a_directory_already_there_is_used_as_it_is() {
        let worktree = tempfile::tempdir().unwrap();
        let first = dir_inside(worktree.path(), ".context/summaries".as_ref(), 0o755).unwrap();

        let again = dir_inside(worktree.path(), ".context/summaries".as_ref(), 0o755).unwrap();

        assert_eq!(first, again);
    }

    #[test]
    fn a_planted_pipe_is_refused_for_writing_without_waiting_for_a_reader() {
        let worktree = tempfile::tempdir().unwrap();
        let pipe = worktree.path().join("job.log");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap();
        assert!(made.success());

        assert!(create_nofollow(&pipe).is_err());
    }

    #[test]
    fn an_oversized_file_is_cut_not_loaded_whole() {
        let worktree = tempfile::tempdir().unwrap();
        let path = worktree.path().join("log");
        fs::write(&path, vec![b'x'; 1000]).unwrap();

        assert_eq!(read_capped(&path, 100).unwrap().len(), 100);
    }

    #[test]
    fn a_tail_is_the_files_end_and_a_link_or_a_directory_is_refused() {
        let worktree = tempfile::tempdir().unwrap();
        let log = worktree.path().join("job.log");
        fs::write(&log, "0123456789").unwrap();
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("secret");
        fs::write(&secret, "secret").unwrap();
        let linked = worktree.path().join("linked.log");
        symlink(&secret, &linked).unwrap();

        assert_eq!(read_tail(&log, 4).unwrap(), (b"6789".to_vec(), 6));
        assert_eq!(read_tail(&log, 64).unwrap(), (b"0123456789".to_vec(), 0));
        assert!(read_tail(&linked, 64).is_err());
        assert!(read_tail(outside.path(), 64).is_err());
    }
}
