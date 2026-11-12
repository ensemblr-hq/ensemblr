//! The model's download: resumable, checked against its pinned SHA-256, and
//! atomic. Bytes go to `<model>.part`, locked while a download writes it;
//! only a file with the right size and checksum is renamed into the
//! model's place, so a model on disk is always whole.

use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::ControlFlow;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::DictationError;
use crate::model::partial_path;

/// How much is read and written at a time.
const CHUNK: usize = 64 * 1024;

/// Where the bytes come from: HTTP in the app, memory in tests.
pub(super) trait Source {
    /// The body from byte `offset` on. A source that can't resume answers
    /// from the start and says so with [`Body::resumed`] `false`.
    fn fetch(&self, offset: u64) -> Result<Body, DictationError>;
}

/// What a [`Source`] sends.
pub(super) struct Body {
    pub(super) reader: Box<dyn Read>,
    /// Whether the body starts at the offset asked for, not at byte 0.
    pub(super) resumed: bool,
}

/// What the download must end up as.
#[derive(Debug, Clone, Copy)]
pub(super) struct Expected<'a> {
    pub(super) size: u64,
    /// Lowercase hex.
    pub(super) sha256: &'a str,
}

/// Puts the file `expected` describes at `path`, from `source`.
pub(super) fn download(
    source: &dyn Source,
    expected: Expected<'_>,
    path: &Path,
    progress: &mut dyn FnMut(u64, u64) -> ControlFlow<()>,
) -> Result<(), DictationError> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory).map_err(DictationError::storage(directory))?;
    }
    if intact(path, expected)? {
        let _ = progress(expected.size, expected.size);
        return Ok(());
    }

    let partial = partial_path(path);
    let mut file = open_locked(&partial)?;
    let mut hasher = Sha256::new();
    fill(source, &mut file, &mut hasher, expected, progress, &partial)?;
    place(file, hasher, expected, &partial, path)
}

/// Opens `partial`, creating it, and takes its lock so no second download
/// writes it meanwhile.
fn open_locked(partial: &Path) -> Result<File, DictationError> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(partial)
        .map_err(DictationError::storage(partial))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(DictationError::AlreadyDownloading),
        Err(TryLockError::Error(error)) => Err(DictationError::storage(partial)(error)),
    }
}

/// Brings `file` up to `expected.size` bytes, hashing them in `hasher`: what
/// an earlier download left is kept, the rest comes from `source`.
fn fill(
    source: &dyn Source,
    file: &mut File,
    hasher: &mut Sha256,
    expected: Expected<'_>,
    progress: &mut dyn FnMut(u64, u64) -> ControlFlow<()>,
    partial: &Path,
) -> Result<(), DictationError> {
    let mut have =
        resume_point(file, hasher, expected.size).map_err(DictationError::storage(partial))?;
    if have >= expected.size {
        return Ok(());
    }
    // Shows where the download resumes, and lets a cancel stop it before the
    // request goes out. Once it has, the next chance is the body's first
    // chunk, which can be as far off as the connection's timeouts.
    if progress(have, expected.size).is_break() {
        return Err(DictationError::DownloadCancelled);
    }
    let body = source.fetch(have)?;
    if !body.resumed && have > 0 {
        restart(file, hasher).map_err(DictationError::storage(partial))?;
        have = 0;
    }
    receive(body.reader, file, hasher, have, expected, progress, partial)
}

/// Checks the whole `file` against `expected`, then renames it to `path`. A
/// file with the wrong checksum is deleted.
fn place(
    file: File,
    hasher: Sha256,
    expected: Expected<'_>,
    partial: &Path,
    path: &Path,
) -> Result<(), DictationError> {
    if hex(&hasher.finalize()) != expected.sha256 {
        // Deleted while `file` still holds the lock, so no second download
        // can take the bad part up between the unlock and the delete.
        fs::remove_file(partial).map_err(DictationError::storage(partial))?;
        drop(file);
        return Err(DictationError::ChecksumMismatch);
    }
    file.sync_all().map_err(DictationError::storage(partial))?;
    fs::rename(partial, path).map_err(DictationError::storage(path))?;
    if let Some(directory) = path.parent() {
        // Makes the rename itself durable; a failure here leaves the model
        // in place all the same.
        let _ = File::open(directory).and_then(|directory| directory.sync_all());
    }
    Ok(())
}

/// Whether `path` already holds the expected file. One that doesn't is
/// deleted, so the download replaces it.
fn intact(path: &Path, expected: Expected<'_>) -> Result<bool, DictationError> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(DictationError::storage(path)(error)),
    };
    let size = file
        .metadata()
        .map_err(DictationError::storage(path))?
        .len();
    if size == expected.size
        && hashes_to(&mut file, expected.sha256).map_err(DictationError::storage(path))?
    {
        return Ok(true);
    }
    drop(file);
    fs::remove_file(path).map_err(DictationError::storage(path))?;
    Ok(false)
}

/// Whether everything `reader` holds has the SHA-256 `sha256`, in lowercase
/// hex.
pub(super) fn hashes_to(reader: &mut impl Read, sha256: &str) -> io::Result<bool> {
    let mut hasher = Sha256::new();
    io::copy(reader, &mut hasher)?;
    Ok(hex(&hasher.finalize()) == sha256)
}

/// Hashes what an earlier download left in `file` and leaves the cursor at
/// its end. A part longer than the whole file can't be right and is
/// dropped.
fn resume_point(file: &mut File, hasher: &mut Sha256, size: u64) -> io::Result<u64> {
    if file.metadata()?.len() > size {
        restart(file, hasher)?;
        return Ok(0);
    }
    file.seek(SeekFrom::Start(0))?;
    io::copy(file, hasher)
}

/// Empties `file` and `hasher` for a download from the start.
fn restart(file: &mut File, hasher: &mut Sha256) -> io::Result<()> {
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))?;
    *hasher = Sha256::new();
    Ok(())
}

/// Copies `reader` to the end of `file`, `have` bytes in, until it ends.
fn receive(
    mut reader: Box<dyn Read>,
    file: &mut File,
    hasher: &mut Sha256,
    mut have: u64,
    expected: Expected<'_>,
    progress: &mut dyn FnMut(u64, u64) -> ControlFlow<()>,
    partial: &Path,
) -> Result<(), DictationError> {
    let mut buffer = vec![0; CHUNK];
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(DictationError::Download(error.to_string())),
        };
        let Some(chunk) = buffer.get(..read) else {
            return Err(DictationError::Download(
                "the connection reported more bytes than it was given room for".to_owned(),
            ));
        };
        have += u64::try_from(read).unwrap_or(u64::MAX);
        if have > expected.size {
            return Err(DictationError::Download(
                "the server sent more than the model's size".to_owned(),
            ));
        }
        file.write_all(chunk)
            .map_err(DictationError::storage(partial))?;
        hasher.update(chunk);
        if progress(have, expected.size).is_break() {
            file.flush().map_err(DictationError::storage(partial))?;
            return Err(DictationError::DownloadCancelled);
        }
    }
    if have < expected.size {
        return Err(DictationError::Download(format!(
            "the connection ended after {have} of {} bytes",
            expected.size
        )));
    }
    Ok(())
}

/// `bytes` as lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;
    use std::io::{self, Cursor, Read};
    use std::ops::ControlFlow;

    use sha2::{Digest, Sha256};

    use super::{Body, Expected, Source, download, hex};
    use crate::DictationError;
    use crate::model::partial_path;

    /// A source serving `bytes` from memory. It can refuse to resume, stop
    /// after `cut` bytes as a dropped connection does, and records every
    /// offset it was asked for.
    struct Fake {
        bytes: Vec<u8>,
        resumes: bool,
        cut: Option<usize>,
        asked: RefCell<Vec<u64>>,
    }

    impl Fake {
        fn new(bytes: &[u8]) -> Self {
            Self {
                bytes: bytes.to_vec(),
                resumes: true,
                cut: None,
                asked: RefCell::new(Vec::new()),
            }
        }
    }

    impl Source for Fake {
        fn fetch(&self, offset: u64) -> Result<Body, DictationError> {
            self.asked.borrow_mut().push(offset);
            let start = if self.resumes {
                usize::try_from(offset).unwrap()
            } else {
                0
            };
            let end = self
                .cut
                .map_or(self.bytes.len(), |cut| cut.min(self.bytes.len()));
            Ok(Body {
                reader: Box::new(Cursor::new(self.bytes[start.min(end)..end].to_vec())),
                resumed: self.resumes,
            })
        }
    }

    /// A source whose connection fails.
    struct Broken;

    impl Source for Broken {
        fn fetch(&self, _offset: u64) -> Result<Body, DictationError> {
            struct Failing;
            impl Read for Failing {
                fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
                    Err(io::Error::new(io::ErrorKind::ConnectionReset, "reset"))
                }
            }
            Ok(Body {
                reader: Box::new(Failing),
                resumed: true,
            })
        }
    }

    const MODEL: &[u8] = b"a whisper model, or near enough for a test";

    fn sha256(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    fn expected(sha: &str) -> Expected<'_> {
        Expected {
            size: MODEL.len() as u64,
            sha256: sha,
        }
    }

    fn keep_going(_: u64, _: u64) -> ControlFlow<()> {
        ControlFlow::Continue(())
    }

    #[test]
    fn hex_is_lowercase_and_two_digits_a_byte() {
        assert_eq!(hex(&[0x00, 0x0f, 0xab, 0xff]), "000fabff");
        assert_eq!(
            sha256(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn a_download_lands_whole_with_its_progress_reported() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("models/model.bin");
        let sha = sha256(MODEL);
        let mut seen = Vec::new();

        download(
            &Fake::new(MODEL),
            expected(&sha),
            &path,
            &mut |have, total| {
                seen.push((have, total));
                ControlFlow::Continue(())
            },
        )
        .unwrap();

        assert_eq!(fs::read(&path).unwrap(), MODEL);
        assert!(!partial_path(&path).exists());
        assert_eq!(seen.last(), Some(&(MODEL.len() as u64, MODEL.len() as u64)));
    }

    #[test]
    fn a_checksum_mismatch_deletes_what_arrived_and_leaves_no_model() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        let wrong = sha256(b"something else");

        let error =
            download(&Fake::new(MODEL), expected(&wrong), &path, &mut keep_going).unwrap_err();

        assert!(matches!(error, DictationError::ChecksumMismatch), "{error}");
        assert!(!path.exists());
        assert!(!partial_path(&path).exists());
    }

    #[test]
    fn a_dropped_connection_keeps_the_part_and_the_next_download_resumes_it() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        let sha = sha256(MODEL);
        let mut cut = Fake::new(MODEL);
        cut.cut = Some(10);

        let error = download(&cut, expected(&sha), &path, &mut keep_going).unwrap_err();
        assert!(matches!(error, DictationError::Download(_)), "{error}");
        assert!(!path.exists(), "a part never takes the model's place");
        assert_eq!(fs::read(partial_path(&path)).unwrap(), &MODEL[..10]);

        let whole = Fake::new(MODEL);
        download(&whole, expected(&sha), &path, &mut keep_going).unwrap();
        assert_eq!(*whole.asked.borrow(), [10]);
        assert_eq!(fs::read(&path).unwrap(), MODEL);
    }

    #[test]
    fn a_server_that_cannot_resume_starts_the_file_over() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        fs::write(partial_path(&path), b"stale bytes").unwrap();
        let sha = sha256(MODEL);
        let mut source = Fake::new(MODEL);
        source.resumes = false;

        download(&source, expected(&sha), &path, &mut keep_going).unwrap();

        assert_eq!(fs::read(&path).unwrap(), MODEL);
    }

    #[test]
    fn a_part_longer_than_the_model_is_thrown_away() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        fs::write(partial_path(&path), vec![b'x'; MODEL.len() + 5]).unwrap();
        let sha = sha256(MODEL);
        let source = Fake::new(MODEL);

        download(&source, expected(&sha), &path, &mut keep_going).unwrap();

        assert_eq!(*source.asked.borrow(), [0]);
        assert_eq!(fs::read(&path).unwrap(), MODEL);
    }

    #[test]
    fn a_complete_but_corrupt_part_is_caught_by_the_checksum() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        fs::write(partial_path(&path), vec![b'x'; MODEL.len()]).unwrap();
        let sha = sha256(MODEL);
        let source = Fake::new(MODEL);

        let error = download(&source, expected(&sha), &path, &mut keep_going).unwrap_err();

        assert!(matches!(error, DictationError::ChecksumMismatch));
        assert!(source.asked.borrow().is_empty(), "nothing left to fetch");
        assert!(!partial_path(&path).exists());
    }

    #[test]
    fn stopping_from_the_progress_callback_keeps_what_arrived() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        let sha = sha256(MODEL);

        let error = download(&Fake::new(MODEL), expected(&sha), &path, &mut |have, _| {
            if have > 0 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .unwrap_err();

        assert!(matches!(error, DictationError::DownloadCancelled));
        assert!(!path.exists());
        assert_eq!(fs::read(partial_path(&path)).unwrap(), MODEL);
    }

    #[test]
    fn a_cancel_before_the_request_sends_none() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        fs::write(partial_path(&path), &MODEL[..10]).unwrap();
        let sha = sha256(MODEL);
        let source = Fake::new(MODEL);
        let mut seen = Vec::new();

        let error = download(&source, expected(&sha), &path, &mut |have, total| {
            seen.push((have, total));
            ControlFlow::Break(())
        })
        .unwrap_err();

        assert!(
            matches!(error, DictationError::DownloadCancelled),
            "{error}"
        );
        assert!(source.asked.borrow().is_empty(), "no request went out");
        assert_eq!(seen, [(10, MODEL.len() as u64)], "the resume point shows");
        assert_eq!(fs::read(partial_path(&path)).unwrap(), &MODEL[..10]);
    }

    #[test]
    fn an_intact_model_is_not_downloaded_again() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        fs::write(&path, MODEL).unwrap();
        let sha = sha256(MODEL);
        let source = Fake::new(MODEL);

        download(&source, expected(&sha), &path, &mut keep_going).unwrap();

        assert!(source.asked.borrow().is_empty());
    }

    #[test]
    fn a_corrupt_model_of_the_right_size_is_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        fs::write(&path, vec![b'x'; MODEL.len()]).unwrap();
        let sha = sha256(MODEL);

        download(&Fake::new(MODEL), expected(&sha), &path, &mut keep_going).unwrap();

        assert_eq!(fs::read(&path).unwrap(), MODEL);
    }

    #[test]
    fn a_server_sending_too_much_is_refused() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        let sha = sha256(MODEL);
        let mut longer = MODEL.to_vec();
        longer.extend_from_slice(b"and then some");

        let error =
            download(&Fake::new(&longer), expected(&sha), &path, &mut keep_going).unwrap_err();

        assert!(matches!(error, DictationError::Download(_)), "{error}");
        assert!(!path.exists());
    }

    #[test]
    fn a_failing_connection_is_a_download_error() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        let sha = sha256(MODEL);

        let error = download(&Broken, expected(&sha), &path, &mut keep_going).unwrap_err();

        assert!(matches!(error, DictationError::Download(_)), "{error}");
    }

    #[test]
    fn a_second_download_of_the_same_model_waits_its_turn() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        let sha = sha256(MODEL);
        let held = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(partial_path(&path))
            .unwrap();
        held.lock().unwrap();

        let error =
            download(&Fake::new(MODEL), expected(&sha), &path, &mut keep_going).unwrap_err();

        assert!(
            matches!(error, DictationError::AlreadyDownloading),
            "{error}"
        );
    }
}
