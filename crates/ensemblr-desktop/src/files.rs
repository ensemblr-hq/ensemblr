//! Replacing a file so that a reader never sees it half written.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

/// Writes `bytes` to `path` whole, making its parent directories: to a file
/// of this write's own beside it, then renamed over it. That file never ends
/// as `path` does, so nothing reads it as one of its kind, and it goes when
/// writing it or the rename fails.
///
/// # Errors
///
/// When `path` names no file, or writing or renaming fails.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (Some(parent), Some(_)) = (path.parent(), path.file_name()) else {
        return Err(ErrorKind::InvalidInput.into());
    };
    fs::create_dir_all(parent)?;
    let partial = path.with_extension(format!("part{}", uuid::Uuid::now_v7().simple()));
    fs::write(&partial, bytes)
        .and_then(|()| fs::rename(&partial, path))
        .inspect_err(|_| {
            let _gone = fs::remove_file(&partial);
        })
}

#[cfg(test)]
mod tests {
    use super::write_atomically;

    #[test]
    fn a_write_lands_whole_and_leaves_nothing_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("blobs").join("h.png");
        write_atomically(&target, b"old").unwrap();
        write_atomically(&target, b"png").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"png");
        let beside = std::fs::read_dir(dir.path().join("blobs")).unwrap();
        assert_eq!(beside.count(), 1);
    }

    #[test]
    fn a_write_that_fails_leaves_nothing_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("layout.json");
        std::fs::create_dir_all(target.join("in the way")).unwrap();

        assert!(write_atomically(&target, b"{}").is_err());

        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
