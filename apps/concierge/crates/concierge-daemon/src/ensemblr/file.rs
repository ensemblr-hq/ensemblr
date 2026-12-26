//! Reading Ensemblr's control file, a trust boundary (ADR 0124): it names
//! the server a Task's Harness gets and the token that mints Task tokens,
//! so it counts only when Ensemblr, running as this user, wrote it where
//! nobody else could. The checks come before the parse, and no reason
//! quotes what the file holds.

use std::fs::File;
use std::io::{self, Read as _};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::Path;

use ensemblr_bridge::ControlFile;
use ensemblr_bridge::file::FILE_MAX_BYTES;
use rustix::fs::{Mode, OFlags};

use ensemblr_socket::local::own_uid;

/// What the control file says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Read {
    /// There is none: Ensemblr isn't running.
    Missing,
    /// It failed a check, for this reason.
    Untrusted(String),
    /// It passed every check.
    Trusted(ControlFile),
}

/// Reads the control file at `path`. Blocking: run it off the runtime.
pub(super) fn read(path: &Path) -> Read {
    match checked(path) {
        Ok(Some(file)) => Read::Trusted(file),
        Ok(None) => Read::Missing,
        Err(reason) => Read::Untrusted(reason),
    }
}

/// The file, `None` when it isn't there, or why it isn't trusted.
fn checked(path: &Path) -> Result<Option<ControlFile>, String> {
    let Some(directory) = path.parent() else {
        return Ok(None);
    };
    match std::fs::symlink_metadata(directory) {
        Ok(metadata) => {
            let private = metadata.is_dir()
                && metadata.uid() == own_uid()
                && metadata.permissions().mode() & 0o022 == 0;
            if !private {
                return Err(
                    "Other users on this computer can reach the folder Concierge uses to reach \
                     Ensemblr. Restart Ensemblr, then check again."
                        .to_owned(),
                );
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unreadable(&error)),
    }
    let file = match open(path) {
        Ok(file) => file,
        Err(Opened::Missing) => return Ok(None),
        Err(Opened::Link) => {
            return Err(
                "The file Concierge uses to reach Ensemblr is a link, which Concierge \
                        doesn't follow. Restart Ensemblr, then check again."
                    .into(),
            );
        }
        Err(Opened::Failed(error)) => return Err(unreadable(&error)),
    };
    let metadata = file.metadata().map_err(|error| unreadable(&error))?;
    if !metadata.is_file() {
        return Err(
            "The file Concierge uses to reach Ensemblr isn't a regular file. Restart \
                    Ensemblr, then check again."
                .to_owned(),
        );
    }
    if metadata.uid() != own_uid() {
        return Err(
            "The file Concierge uses to reach Ensemblr belongs to another user. Restart \
                    Ensemblr, then check again."
                .to_owned(),
        );
    }
    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(
            "Other users on this computer can read the file Concierge uses to reach \
                    Ensemblr. Restart Ensemblr, then check again."
                .to_owned(),
        );
    }
    if metadata.len() > FILE_MAX_BYTES {
        return Err(ensemblr_bridge::FileProblem::TooLarge.to_string());
    }
    let mut bytes = Vec::new();
    file.take(FILE_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| unreadable(&error))?;
    ControlFile::parse(&bytes)
        .map(Some)
        .map_err(|problem| problem.to_string())
}

/// Why a file wasn't opened.
enum Opened {
    Missing,
    /// It is a link: `O_NOFOLLOW` refused it.
    Link,
    Failed(io::Error),
}

/// Opens `path` for reading without following a link at its end, and
/// without waiting for a writer if it is a pipe.
fn open(path: &Path) -> Result<File, Opened> {
    rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|error| match error {
        rustix::io::Errno::NOENT => Opened::Missing,
        rustix::io::Errno::LOOP => Opened::Link,
        other => Opened::Failed(io::Error::from(other)),
    })
}

/// Why the file couldn't be read, in words that name no content of it.
fn unreadable(error: &io::Error) -> String {
    format!("Couldn't reach Ensemblr. Make sure it's running, then check again. ({error})")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    use ensemblr_bridge::ControlFile;

    use super::{Read, read};

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn private_directory() -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).unwrap();
        directory
    }

    fn write(path: &std::path::Path, text: &str, mode: u32) {
        fs::write(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn a_private_file_ensemblr_wrote_is_trusted() {
        let directory = private_directory();
        let path = directory.path().join("control.json");
        write(
            &path,
            &ControlFile::new(43_127, TOKEN, "0.3.0", "/home/ada/Ensemblr").to_json(),
            0o600,
        );

        assert_eq!(
            read(&path),
            Read::Trusted(ControlFile::new(
                43_127,
                TOKEN,
                "0.3.0",
                "/home/ada/Ensemblr"
            ))
        );
    }

    #[test]
    fn no_file_or_no_directory_is_missing() {
        let directory = private_directory();
        assert_eq!(read(&directory.path().join("control.json")), Read::Missing);
        assert_eq!(
            read(&directory.path().join("gone").join("control.json")),
            Read::Missing
        );
    }

    #[test]
    fn each_bad_file_is_untrusted_with_a_reason_that_quotes_nothing() {
        let directory = private_directory();
        let path = directory.path().join("control.json");
        let secret = ControlFile::new(43_127, TOKEN, "0.3.0", "/home/ada/Ensemblr").to_json();
        let unknown_key = format!(
            "{{\"version\":1,\"url\":\"http://127.0.0.1:1\",\"token\":\"{TOKEN}\",\"x\":1}}"
        );
        let elsewhere =
            format!("{{\"version\":1,\"url\":\"http://10.0.0.1:1\",\"token\":\"{TOKEN}\"}}");
        let short = "{\"version\":1,\"url\":\"http://127.0.0.1:1\",\"token\":\"abc\"}";
        for (text, mode) in [
            (secret.as_str(), 0o644),
            (secret.as_str(), 0o640),
            (unknown_key.as_str(), 0o600),
            (elsewhere.as_str(), 0o600),
            (short, 0o600),
        ] {
            write(&path, text, mode);
            let Read::Untrusted(reason) = read(&path) else {
                panic!("{text} at {mode:o} was trusted");
            };
            assert!(
                !reason.contains(TOKEN) && !reason.contains("10.0.0.1"),
                "{reason}"
            );
        }
        fs::remove_file(&path).unwrap();
        let target = directory.path().join("real.json");
        write(&target, &secret, 0o600);
        symlink(&target, &path).unwrap();
        assert!(matches!(read(&path), Read::Untrusted(reason) if reason.contains("link")));
    }

    #[test]
    fn a_directory_others_can_write_makes_the_file_untrusted() {
        let directory = private_directory();
        let path = directory.path().join("control.json");
        write(
            &path,
            &ControlFile::new(1, TOKEN, "0.3.0", "/home/ada/Ensemblr").to_json(),
            0o600,
        );
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o777)).unwrap();

        assert!(matches!(read(&path), Read::Untrusted(_)));
    }
}
