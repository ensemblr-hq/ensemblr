//! `control.json` on disk (ADR 0124): written through a temporary file in
//! the socket's 0700 directory, opened with `O_CREAT|O_EXCL|O_NOFOLLOW`
//! and mode 0600, synced, then renamed over the last one, so a reader sees
//! a whole file or none. Its content is never logged.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write as _};
use std::path::Path;

use ensemblr_bridge::ControlFile;
use rustix::fs::{Mode, OFlags};

/// Writes `control` as the control file at `path`.
///
/// # Errors
///
/// The directory is missing, or the temporary file couldn't be created,
/// written, synced or renamed; the temporary file is removed then.
pub(super) fn write(path: &Path, control: &ControlFile) -> io::Result<()> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "the control file has no name"))?;
    let temporary = path.with_file_name(format!("{name}.{}.tmp", uuid::Uuid::now_v7().simple()));
    let written =
        fill(&temporary, control.to_json().as_bytes()).and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        // Nothing half-written is left behind.
        let _gone = fs::remove_file(&temporary);
    }
    written
}

/// Creates `path` afresh, never through a link, writes `bytes` and syncs.
fn fill(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    // 0600: the user's alone.
    let fd = rustix::fs::open(path, flags, Mode::RUSR | Mode::WUSR)?;
    let mut file = File::from(fd);
    file.write_all(bytes)?;
    file.sync_all()
}

/// Removes the control file at `path`; one already gone is fine.
pub(super) fn remove(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't remove the Concierge Bridge's control file");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use ensemblr_bridge::ControlFile;

    use super::{remove, write};

    fn control(port: u16, token: &str) -> ControlFile {
        ControlFile::new(port, token, "0.3.0", "/home/ada/Ensemblr")
    }

    #[test]
    fn the_file_is_written_whole_and_private_and_replaced_by_the_next() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("control.json");
        write(&path, &control(4321, &"a".repeat(32))).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let read = ControlFile::parse(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(read.port(), Some(4321));

        write(&path, &control(4322, &"b".repeat(32))).unwrap();
        let read = ControlFile::parse(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(read.token, "b".repeat(32));
        let left: Vec<_> = fs::read_dir(temp.path()).unwrap().collect();
        assert_eq!(left.len(), 1, "no temporary file is left");

        remove(&path);
        assert!(!path.exists());
        remove(&path);
    }

    #[test]
    fn a_link_in_the_files_place_is_replaced_not_followed() {
        let temp = tempfile::tempdir().unwrap();
        let elsewhere = temp.path().join("elsewhere");
        fs::write(&elsewhere, "keep").unwrap();
        let path = temp.path().join("control.json");
        symlink(&elsewhere, &path).unwrap();
        write(&path, &control(4321, &"c".repeat(32))).unwrap();
        assert_eq!(fs::read_to_string(&elsewhere).unwrap(), "keep");
        assert!(!fs::symlink_metadata(&path).unwrap().is_symlink());
    }
}
