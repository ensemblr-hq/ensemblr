//! How the unsandboxed daemon touches files under a worktree's `.context/`,
//! a folder the sandboxed agent can write: it can plant a link there that
//! points anywhere the daemon can reach. A directory here is made one
//! component at a time and never entered through a link, and a file is
//! opened without following a link (`O_NOFOLLOW`).

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _};
use std::path::{Component, Path, PathBuf};

use rustix::fs::OFlags;

/// `relative` under `worktree`, made when missing, every component a real
/// directory of the worktree: a link, even one to a directory, is refused
/// (`InvalidInput`), so the answer is inside the canonical worktree.
pub(crate) fn dir_inside(worktree: &Path, relative: &Path, mode: u32) -> io::Result<PathBuf> {
    let mut dir = fs::canonicalize(worktree)?;
    for part in relative.components() {
        let Component::Normal(name) = part else {
            return Err(refused(relative));
        };
        dir.push(name);
        match fs::symlink_metadata(&dir) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(refused(&dir)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                DirBuilder::new().mode(mode).create(&dir)?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(dir)
}

/// `path` for writing, created or emptied, never through a link; a pipe, a
/// device or a hard link planted there is refused (`InvalidInput`) rather
/// than written.
pub(crate) fn create_nofollow(path: &Path) -> io::Result<File> {
    // `O_NONBLOCK` keeps the open of a planted pipe from waiting for a
    // reader; a regular file ignores it. Emptied only once checked, so a
    // hard link to a file elsewhere keeps what that file holds.
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o666)
        .custom_flags(nofollow() | OFlags::NONBLOCK.bits().cast_signed())
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Err(refused(path));
    }
    file.set_len(0)?;
    Ok(file)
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

    use super::{create_nofollow, dir_inside, read_capped, read_tail};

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
    fn a_file_written_again_is_emptied_first() {
        let worktree = tempfile::tempdir().unwrap();
        let log = worktree.path().join("job.log");
        fs::write(&log, "old and long").unwrap();

        std::io::Write::write_all(&mut create_nofollow(&log).unwrap(), b"new").unwrap();

        assert_eq!(fs::read_to_string(&log).unwrap(), "new");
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
