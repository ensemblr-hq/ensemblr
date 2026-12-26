//! The staging folder, and downloading an artifact into it.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::ops::ControlFlow;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::fetch::{Client, FetchError};
use crate::layout::{Layout, PrivateDir};

/// The most an artifact may be: a zipped app or an AppImage is a few hundred
/// megabytes.
pub const MAX_ARTIFACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// The size of each read.
const CHUNK: usize = 64 * 1024;

/// What a download, or the folder it goes to, fails with.
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    /// The staging folder is on another volume than the app, so the swap
    /// would be a copy and not a rename.
    #[error("{staging} is on another volume than {target}")]
    OtherVolume {
        /// The staging folder.
        staging: PathBuf,
        /// The app's bundle or AppImage.
        target: PathBuf,
    },
    /// The request failed.
    #[error(transparent)]
    Fetch(#[from] FetchError),
    /// The body is longer than the limit, or longer than it said.
    #[error("the download is larger than {limit} bytes")]
    TooLarge {
        /// The limit that was passed.
        limit: u64,
    },
    /// The body ended before the length the server announced.
    #[error("the download ended after {received} of {expected} bytes")]
    Truncated {
        /// The bytes that arrived.
        received: u64,
        /// The bytes the server announced.
        expected: u64,
    },
    /// The caller's progress callback asked to stop. The partial file is
    /// deleted.
    #[error("the download was cancelled")]
    Cancelled,
    /// The connection idled longer than the per-read limit.
    #[error("the download stalled while waiting for bytes")]
    Stalled,
    /// Writing to the staging folder failed.
    #[error("couldn't write to the staging folder: {0}")]
    Io(#[from] std::io::Error),
}

/// How far a download has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The bytes received so far.
    pub received: u64,
    /// The bytes in all, when the server said.
    pub total: Option<u64>,
}

/// Creates `staging` if it doesn't exist, private to the user, and checks it
/// is on the same volume as `target` (the app's bundle or AppImage), so
/// moving between them is a rename.
///
/// # Errors
///
/// [`DownloadError::OtherVolume`] when the volumes differ, and
/// [`DownloadError::Io`] when the folder can't be made or `target` can't be
/// read.
pub fn prepare_staging(staging: &Path, target: &Path) -> Result<(), DownloadError> {
    let directory = Layout::new(staging, target)
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?
        .private(true)?;
    if directory.device()? != fs::metadata(target)?.dev() {
        return Err(DownloadError::OtherVolume {
            staging: staging.to_owned(),
            target: target.to_owned(),
        });
    }
    Ok(())
}

/// Downloads `url` to `destination`, through a `.part` file beside it that
/// is renamed into place only once the whole body has arrived, so a file at
/// `destination` is always complete. `progress` hears about every
/// chunk and the end, and can stop the download by returning
/// [`ControlFlow::Break`].
///
/// # Errors
///
/// A [`DownloadError`], [`DownloadError::Cancelled`] included; no file is
/// left at `destination` when it fails.
pub fn download(
    client: &Client,
    url: &str,
    destination: &Path,
    max_bytes: u64,
    progress: &mut dyn FnMut(Progress) -> ControlFlow<()>,
) -> Result<u64, DownloadError> {
    let parent = destination
        .parent()
        .ok_or(std::io::ErrorKind::InvalidInput)
        .map_err(std::io::Error::from)?;
    let directory = PrivateDir::open(parent, false)?;
    let name = destination
        .file_name()
        .ok_or(std::io::ErrorKind::InvalidInput)
        .map_err(std::io::Error::from)?;
    download_in(client, url, &directory, name, max_bytes, progress)
}

/// Downloads `url` into the already verified `directory`, publishing `name`
/// only after the transfer completes within `max_bytes`. Reports progress
/// and returns the number of bytes written.
pub(crate) fn download_in(
    client: &Client,
    url: &str,
    directory: &PrivateDir,
    name: &OsStr,
    max_bytes: u64,
    progress: &mut dyn FnMut(Progress) -> ControlFlow<()>,
) -> Result<u64, DownloadError> {
    report(progress, 0, None)?;
    let mut stream = client.stream(url)?;
    if stream.length.is_some_and(|length| length > max_bytes) {
        return Err(DownloadError::TooLarge { limit: max_bytes });
    }
    let partial = partial_path(Path::new(name));
    let partial = partial.as_os_str();
    directory.check_optional(name, max_bytes)?;
    let file = directory.file(
        partial,
        rustix::fs::OFlags::CREATE | rustix::fs::OFlags::EXCL | rustix::fs::OFlags::WRONLY,
        max_bytes,
    )?;
    let result = write_body(&mut stream.reader, stream.length, file, max_bytes, progress);
    match result {
        Ok(received) => {
            directory.rename_file(partial, name, max_bytes)?;
            Ok(received)
        }
        Err(error) => {
            let _ = directory.remove(partial, max_bytes);
            Err(error)
        }
    }
}

/// The `.part` file `destination` is written through.
fn partial_path(destination: &Path) -> PathBuf {
    destination.with_added_extension("part")
}

/// Copies `reader` to a new file at `partial`, checking the length against
/// `max_bytes` and what the server announced.
fn write_body(
    reader: &mut dyn Read,
    expected: Option<u64>,
    mut file: File,
    max_bytes: u64,
    progress: &mut dyn FnMut(Progress) -> ControlFlow<()>,
) -> Result<u64, DownloadError> {
    let mut buffer = vec![0; CHUNK];
    let mut received: u64 = 0;
    loop {
        let read = reader.read(&mut buffer).map_err(read_error)?;
        if read == 0 {
            break;
        }
        received += read as u64;
        if received > max_bytes {
            return Err(DownloadError::TooLarge { limit: max_bytes });
        }
        file.write_all(buffer.get(..read).unwrap_or_default())?;
        report(progress, received, expected)?;
    }
    if let Some(expected) = expected
        && received != expected
    {
        return Err(DownloadError::Truncated { received, expected });
    }
    file.sync_all()?;
    report(progress, received, expected)?;
    Ok(received)
}

/// Sends the received and total byte counts and honors a request to cancel.
fn report(
    progress: &mut dyn FnMut(Progress) -> ControlFlow<()>,
    received: u64,
    total: Option<u64>,
) -> Result<(), DownloadError> {
    if progress(Progress { received, total }).is_break() {
        return Err(DownloadError::Cancelled);
    }
    Ok(())
}

/// Distinguishes a socket that ran out of idle time from another read error.
fn read_error(error: std::io::Error) -> DownloadError {
    match ureq::Error::from(error) {
        ureq::Error::Timeout(ureq::Timeout::PerRead) => DownloadError::Stalled,
        other => DownloadError::Io(other.into_io()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    #[test]
    fn staging_on_the_apps_volume_is_made_private() {
        let folder = crate::test_support::private_tempdir();
        let app = folder.path().join("App");
        fs::write(&app, b"x").expect("app");
        let staging = folder.path().join("staging");
        prepare_staging(&staging, &app).expect("same volume");
        let mode = fs::metadata(&staging).expect("exists").permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn a_body_is_written_whole_and_reported() {
        let folder = crate::test_support::private_tempdir();
        let partial = folder.path().join("a.part");
        let body = vec![7u8; 600 * 1024];
        let mut reports = Vec::new();
        let received = write_body(
            &mut body.as_slice(),
            Some(body.len() as u64),
            File::create(&partial).unwrap(),
            MAX_ARTIFACT_BYTES,
            &mut |p| {
                reports.push(p);
                ControlFlow::Continue(())
            },
        )
        .expect("written");
        assert_eq!(received, body.len() as u64);
        assert_eq!(fs::read(&partial).expect("file"), body);
        assert_eq!(reports.last().map(|p| p.received), Some(received));
        assert!(reports.len() >= 2);
    }

    #[test]
    fn a_body_over_the_limit_or_short_of_its_length_is_refused() {
        let folder = crate::test_support::private_tempdir();
        let partial = folder.path().join("a.part");
        let body = [1u8; 1000];
        let too_big = write_body(
            &mut body.as_slice(),
            None,
            File::create(&partial).unwrap(),
            999,
            &mut |_| ControlFlow::Continue(()),
        );
        assert!(matches!(
            too_big,
            Err(DownloadError::TooLarge { limit: 999 })
        ));
        let short = write_body(
            &mut body.as_slice(),
            Some(2000),
            File::create(&partial).unwrap(),
            5000,
            &mut |_| ControlFlow::Continue(()),
        );
        assert!(matches!(
            short,
            Err(DownloadError::Truncated {
                received: 1000,
                expected: 2000
            })
        ));
    }

    #[test]
    fn a_callback_that_breaks_cancels_the_write() {
        let folder = crate::test_support::private_tempdir();
        let partial = folder.path().join("a.part");
        let body = vec![7u8; 600 * 1024];
        let result = write_body(
            &mut body.as_slice(),
            None,
            File::create(&partial).unwrap(),
            MAX_ARTIFACT_BYTES,
            &mut |_| ControlFlow::Break(()),
        );
        assert!(matches!(result, Err(DownloadError::Cancelled)));
    }

    #[test]
    fn a_cancelled_download_leaves_neither_the_file_nor_its_partial() {
        let stub = crate::test_support::Stub::start();
        stub.route(
            "/big",
            crate::test_support::Reply::ok(vec![1u8; 600 * 1024]),
        );
        let client = Client::new(&crate::source::Source::custom(
            &stub.base, &stub.base, "o/r",
        ));
        let folder = crate::test_support::private_tempdir();
        let destination = folder.path().join("artifact");
        let result = download(
            &client,
            &format!("{}/big", stub.base),
            &destination,
            MAX_ARTIFACT_BYTES,
            &mut |_| ControlFlow::Break(()),
        );
        assert!(
            matches!(result, Err(DownloadError::Cancelled)),
            "{result:?}"
        );
        assert!(!destination.exists());
        assert!(!partial_path(&destination).exists());
        assert_eq!(stub.seen(), []);
    }

    #[test]
    fn an_idle_body_times_out_and_discards_the_partial_file() {
        use std::io::BufRead as _;
        use std::net::TcpListener;
        use std::time::Duration;

        let listener = TcpListener::bind("127.0.0.1:0").expect("port");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let (done, wait) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connection");
            let mut request = std::io::BufReader::new(&stream);
            let mut line = String::new();
            while request.read_line(&mut line).expect("request") > 0 && line != "\r\n" {
                line.clear();
            }
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nx")
                .expect("headers and one byte");
            let _ = wait.recv_timeout(crate::test_support::PATIENCE);
        });

        let source = crate::Source::custom(&base, &base, "o/r");
        let client = Client::with_read_idle(&source, Duration::from_millis(100));
        let folder = crate::test_support::private_tempdir();
        let destination = folder.path().join("artifact");
        let result = download(
            &client,
            &base,
            &destination,
            MAX_ARTIFACT_BYTES,
            &mut |_| ControlFlow::Continue(()),
        );
        done.send(()).expect("server is still stalled");
        server.join().expect("server done");
        assert!(matches!(result, Err(DownloadError::Stalled)), "{result:?}");
        assert!(!destination.exists());
        assert!(!partial_path(&destination).exists());
    }
}
