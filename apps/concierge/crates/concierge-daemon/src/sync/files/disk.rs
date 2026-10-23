//! Reading and writing files on this computer for the sync passes: hashing
//! them, and putting a file the log names into a directory without ever
//! leaving it.
//!
//! The directories a pass works in are often ones a sandboxed `claude` can
//! write in, so a file it reads is opened without following a link, and a
//! file it makes is new, under a name with random digits, readable by the
//! user alone.

use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use concierge_event::{BlobHash, BlobHasher};
use rustix::fs::{Mode, OFlags};

use super::error::FilesError;

/// How many bytes one read takes.
const CHUNK: usize = 64 * 1024;

/// What the name of every temporary file a pass makes starts with.
pub(super) const TEMPORARY_PREFIX: &str = ".concierge-sync.";

/// The directory in the data directory where files wait that a pass fetches
/// or copies before it puts them where they go.
const STAGING: &str = "sync-tmp";

/// How old a leftover temporary file is before a sweep removes it: long
/// enough that no download of this daemon is still writing it.
const STALE: Duration = Duration::from_hours(1);

/// What the store's hash cache compares to tell a file it read before from
/// one that changed: its length and modification time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stamp {
    /// The file's length in bytes.
    pub(super) size: u64,
    /// When it was last modified, in nanoseconds since the Unix epoch.
    pub(super) mtime_nanos: i64,
}

impl Stamp {
    /// The stamp of a file with `metadata`.
    pub(super) fn of(metadata: &Metadata) -> Self {
        Self {
            size: metadata.len(),
            mtime_nanos: nanos(metadata.modified().ok()),
        }
    }

    /// When the file was last modified, in milliseconds since the Unix
    /// epoch: the clock the log's own times are on.
    pub(super) fn millis(self) -> u64 {
        u64::try_from(self.mtime_nanos / 1_000_000).unwrap_or(0)
    }
}

/// `time` in nanoseconds since the Unix epoch, 0 for a time that is
/// before it or unknown.
pub(super) fn nanos(time: Option<SystemTime>) -> i64 {
    time.and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|elapsed| i64::try_from(elapsed.as_nanos()).ok())
        .unwrap_or(0)
}

/// Reads up to `limit` bytes of `file`, from where it is, into `chunk`,
/// which is emptied first, and returns how many came. Fewer than `limit`
/// means the file ended.
pub(super) fn read_chunk(file: &mut File, limit: u64, chunk: &mut Vec<u8>) -> io::Result<usize> {
    chunk.clear();
    Read::by_ref(file).take(limit).read_to_end(chunk)
}

/// The hash of the file at `path`, read in pieces.
pub(super) fn hash_file(path: &Path) -> io::Result<BlobHash> {
    let mut file = open_nofollow(path)?;
    let mut hasher = BlobHasher::new();
    let mut chunk = Vec::with_capacity(CHUNK);
    while read_chunk(&mut file, CHUNK as u64, &mut chunk)? > 0 {
        hasher.update(&chunk);
    }
    Ok(hasher.finish())
}

/// Feeds `hasher` the next `length` bytes of `file` and returns how many
/// it read. Fewer than asked means the file ended first.
pub(super) fn feed(hasher: &mut BlobHasher, file: &mut File, length: u64) -> io::Result<u64> {
    let mut chunk = Vec::with_capacity(CHUNK);
    let mut remaining = length;
    while remaining > 0 {
        let read = read_chunk(file, remaining.min(CHUNK as u64), &mut chunk)?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk);
        remaining -= read as u64;
    }
    Ok(length - remaining)
}

/// A writer that hashes what goes through it.
#[derive(Debug)]
pub(super) struct Hashing<W> {
    inner: W,
    hasher: BlobHasher,
}

impl<W> Hashing<W> {
    /// A writer that passes everything on to `inner`.
    pub(super) fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: BlobHasher::new(),
        }
    }

    /// The hash of everything written.
    pub(super) fn finish(self) -> BlobHash {
        self.hasher.finish()
    }
}

impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(bytes)?;
        self.hasher.update(bytes.get(..written).unwrap_or(bytes));
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Copies the bytes of the file at `path` from `from` up to `to` into a new
/// file at `destination`, only the user may read, and returns their hash
/// and how many there are.
pub(super) fn copy_range(
    path: &Path,
    from: u64,
    to: u64,
    destination: &Path,
) -> io::Result<(BlobHash, u64)> {
    let mut source = open_nofollow(path)?;
    source.seek(SeekFrom::Start(from))?;
    let mut limited = source.take(to.saturating_sub(from));
    let mut sink = Hashing::new(create_private(destination)?);
    let copied = io::copy(&mut limited, &mut sink)?;
    sink.flush()?;
    Ok((sink.finish(), copied))
}

/// The file at `path`, opened for reading. A link in its place isn't
/// followed: opening it fails.
pub(super) fn open_nofollow(path: &Path) -> io::Result<File> {
    rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(io::Error::from)
}

/// The file at `path`, opened for appending. A link in its place isn't
/// followed: opening it fails.
pub(super) fn append_nofollow(path: &Path) -> io::Result<File> {
    rustix::fs::open(
        path,
        OFlags::WRONLY | OFlags::APPEND | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(io::Error::from)
}

/// Fails when `path` is a link, which a file that is put there or beside it
/// would follow out of the directory it is for. A `path` that isn't there
/// is fine.
pub(super) fn refuse_link(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is a link", path.display()),
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// A new file at `path` only the user may read. It must not exist, and
/// `O_EXCL` fails on a link there whatever it points at.
pub(super) fn create_private(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

/// Makes `directory` and any parent it lacks, readable by the user alone.
pub(super) fn private_directory(directory: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
}

/// A name in `directory` for a file that is written whole and then renamed
/// into place. Its digits are random, so nothing can be planted at it ahead
/// of time, and [`create_private`] refuses a file that is there anyway.
pub(super) fn temporary_in(directory: &Path) -> PathBuf {
    directory.join(format!("{TEMPORARY_PREFIX}{}.part", random_digits()))
}

/// Sixteen random hex digits. When the system has no randomness the name
/// comes from the process and a count instead: still never one that exists,
/// since a file is made only where there is none.
fn random_digits() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut bytes = [0_u8; 8];
    match getrandom::fill(&mut bytes) {
        Ok(()) => format!("{:016x}", u64::from_le_bytes(bytes)),
        Err(error) => {
            tracing::warn!(%error, "no randomness for a temporary file's name");
            format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            )
        }
    }
}

/// Runs `work`, which reads or writes files, off the async threads.
pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, FilesError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| FilesError::Stopped)
}

/// Whether `name` is one of the temporary files a pass makes, which a crash
/// can leave behind: its own, or a download's `.<hash>.<digits>.part`
/// beside the file it was for.
pub(crate) fn is_leftover(name: &str) -> bool {
    name.starts_with(TEMPORARY_PREFIX) || is_partial_download(name)
}

fn is_partial_download(name: &str) -> bool {
    name.strip_prefix('.')
        .and_then(|rest| rest.split_once('.'))
        .is_some_and(|(hash, rest)| {
            hash.len() == 64
                && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                && Path::new(rest)
                    .extension()
                    .is_some_and(|extension| extension == "part")
        })
}

/// Removes the leftovers among `paths` that are old enough that nothing is
/// still writing them.
pub(super) fn sweep(paths: &[PathBuf]) {
    for path in paths {
        let stale = fs::symlink_metadata(path).is_ok_and(|metadata| {
            metadata.is_file()
                && metadata
                    .modified()
                    .ok()
                    .and_then(|modified| modified.elapsed().ok())
                    .is_some_and(|age| age > STALE)
        });
        if stale && let Err(error) = fs::remove_file(path) {
            tracing::debug!(path = %path.display(), %error, "couldn't remove a stale temporary file");
        }
    }
}

/// The directory in `data` where files wait while a pass works on them,
/// made if it isn't there, with its stale leftovers removed.
pub(super) fn staging(data: &Path) -> Result<PathBuf, FilesError> {
    let directory = data.join(STAGING);
    private_directory(&directory).map_err(|error| FilesError::disk("make", &directory, error))?;
    let leftovers: Vec<PathBuf> = fs::read_dir(&directory)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    sweep(&leftovers);
    Ok(directory)
}

/// Writes `bytes` to `path` through a temporary file beside it that is
/// renamed into place, so a reader never sees half of them. The file is
/// readable by the user alone.
pub(super) fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let temporary = temporary_in(directory);
    let written = create_private(&temporary).and_then(|mut file| {
        file.write_all(bytes)?;
        file.flush()
    });
    match written.and_then(|()| fs::rename(&temporary, path)) {
        Ok(()) => Ok(()),
        Err(error) => {
            // Nothing to do if it isn't there.
            let _ = fs::remove_file(&temporary);
            Err(error)
        }
    }
}

/// Copies the file at `source`, which isn't followed if it is a link, to
/// `destination` through a new temporary file beside `destination` that is
/// renamed into place.
pub(super) fn install_copy(source: &Path, destination: &Path) -> io::Result<()> {
    let directory = destination.parent().unwrap_or_else(|| Path::new("."));
    let temporary = temporary_in(directory);
    let installed = open_nofollow(source)
        .and_then(|mut from| {
            let mut to = create_private(&temporary)?;
            io::copy(&mut from, &mut to)?;
            to.flush()
        })
        .and_then(|()| fs::rename(&temporary, destination));
    if installed.is_err() {
        // Nothing to do if it isn't there.
        let _ = fs::remove_file(&temporary);
    }
    installed
}

/// Whether `path` is a path a log's file may have: relative, not empty, and
/// made only of names, so it can't climb out of the directory it is
/// relative to.
pub(super) fn is_relative_safe(path: &Path) -> bool {
    path.components().next().is_some()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

/// Where `relative` is under `root`, ready for a file to be put there:
/// every directory on the way exists, made private if it didn't. Nothing
/// on the way may be a link or a file, so a file never lands outside
/// `root`, whatever the Task put in it.
pub(super) fn place_inside(root: &Path, relative: &Path) -> Result<PathBuf, FilesError> {
    if !is_relative_safe(relative) {
        return Err(FilesError::Unsafe(format!(
            "The Sync server named a file at {}, which isn't inside the directory it is for.",
            relative.display()
        )));
    }
    private_directory(root).map_err(|error| FilesError::disk("make", root, error))?;
    let mut current = root.to_owned();
    let mut components = relative.components().peekable();
    while let Some(component) = components.next() {
        current.push(component);
        let last = components.peek().is_none();
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(FilesError::Unsafe(format!(
                    "{} is a link, so a file from the Sync server can't be put there.",
                    current.display()
                )));
            }
            Ok(metadata) if !last && !metadata.is_dir() => {
                return Err(FilesError::Unsafe(format!(
                    "{} is a file, so a file from the Sync server can't be put under it.",
                    current.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if !last {
                    DirBuilder::new()
                        .mode(0o700)
                        .create(&current)
                        .map_err(|error| FilesError::disk("make", &current, error))?;
                }
            }
            Err(error) => return Err(FilesError::disk("look at", &current, error)),
        }
    }
    Ok(current)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use concierge_event::BlobHash;

    use super::{
        FilesError, append_nofollow, copy_range, hash_file, install_copy, is_leftover,
        is_relative_safe, open_nofollow, place_inside, refuse_link, sweep, temporary_in,
        write_whole,
    };

    #[test]
    fn only_plain_relative_names_are_safe() {
        for safe in ["a", "a/b.md", "a b/c"] {
            assert!(is_relative_safe(Path::new(safe)), "{safe}");
        }
        for unsafe_path in ["", "/etc/passwd", "../x", "a/../../x", "./a"] {
            assert!(!is_relative_safe(Path::new(unsafe_path)), "{unsafe_path:?}");
        }
    }

    #[test]
    fn a_file_is_put_under_the_root_with_its_directories_made() {
        let root = tempfile::tempdir().unwrap();

        let placed = place_inside(root.path(), Path::new("notes/2026/a.md")).unwrap();

        assert_eq!(placed, root.path().join("notes/2026/a.md"));
        assert!(root.path().join("notes/2026").is_dir());
    }

    #[test]
    fn a_link_on_the_way_is_refused_so_nothing_lands_outside_the_root() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), root.path().join("out")).unwrap();

        let refused = place_inside(root.path(), Path::new("out/escape.md"));

        assert!(matches!(refused, Err(FilesError::Unsafe(_))), "{refused:?}");
        assert!(!outside.path().join("escape.md").exists());
    }

    #[test]
    fn a_link_in_the_place_of_the_file_is_refused_too() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("target"), "mine").unwrap();
        symlink(outside.path().join("target"), root.path().join("a.md")).unwrap();

        let refused = place_inside(root.path(), Path::new("a.md"));

        assert!(matches!(refused, Err(FilesError::Unsafe(_))), "{refused:?}");
    }

    #[test]
    fn a_file_in_the_way_of_a_directory_is_refused() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("a"), "x").unwrap();

        let refused = place_inside(root.path(), Path::new("a/b.md"));

        assert!(matches!(refused, Err(FilesError::Unsafe(_))), "{refused:?}");
    }

    #[test]
    fn a_path_that_climbs_out_is_refused_before_anything_is_made() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("scratch");

        let refused = place_inside(&root, Path::new("../x"));

        assert!(matches!(refused, Err(FilesError::Unsafe(_))));
        assert!(!root.exists());
    }

    #[test]
    fn a_range_copies_and_hashes_the_bytes_it_names() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("s.jsonl");
        fs::write(&source, "one\ntwo\nthree\n").unwrap();
        let copy = directory.path().join("copy");

        let (hash, size) = copy_range(&source, 4, 8, &copy).unwrap();

        assert_eq!(fs::read_to_string(&copy).unwrap(), "two\n");
        assert_eq!(size, 4);
        assert_eq!(hash, BlobHash::of(b"two\n"));
        assert_eq!(
            hash_file(&source).unwrap(),
            BlobHash::of(b"one\ntwo\nthree\n")
        );
    }

    #[test]
    fn a_whole_file_is_written_through_a_rename() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("CLAUDE.md");
        fs::write(&path, "old").unwrap();

        write_whole(&path, b"new").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        let leftovers = fs::read_dir(directory.path()).unwrap().count();
        assert_eq!(leftovers, 1);
    }

    #[test]
    fn a_file_is_never_read_through_a_link() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("target"), "secret").unwrap();
        symlink(
            directory.path().join("target"),
            directory.path().join("link"),
        )
        .unwrap();

        assert!(open_nofollow(&directory.path().join("link")).is_err());
        assert!(hash_file(&directory.path().join("link")).is_err());
        assert!(append_nofollow(&directory.path().join("link")).is_err());
        assert!(open_nofollow(&directory.path().join("target")).is_ok());
        assert_eq!(
            fs::read_to_string(directory.path().join("target")).unwrap(),
            "secret"
        );
    }

    #[test]
    fn a_link_is_refused_where_a_directory_is_wanted_and_a_missing_path_isnt() {
        let directory = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), directory.path().join("entry")).unwrap();

        assert!(refuse_link(&directory.path().join("entry")).is_err());
        assert!(refuse_link(&directory.path().join("missing")).is_ok());
        assert!(refuse_link(directory.path()).is_ok());
    }

    #[test]
    fn a_copy_replaces_a_link_at_its_destination_without_writing_through_it() {
        let directory = tempfile::tempdir().unwrap();
        let outside = directory.path().join("outside");
        fs::write(&outside, "precious").unwrap();
        let destination = directory.path().join("CLAUDE.md");
        symlink(&outside, &destination).unwrap();
        let source = directory.path().join("source");
        fs::write(&source, "new").unwrap();

        install_copy(&source, &destination).unwrap();

        assert_eq!(fs::read_to_string(&outside).unwrap(), "precious");
        assert_eq!(fs::read_to_string(&destination).unwrap(), "new");
        assert!(!fs::symlink_metadata(&destination).unwrap().is_symlink());
    }

    #[test]
    fn a_copy_of_a_link_is_refused_so_nothing_outside_is_copied_in() {
        let directory = tempfile::tempdir().unwrap();
        let outside = directory.path().join("outside");
        fs::write(&outside, "precious").unwrap();
        let source = directory.path().join("source");
        symlink(&outside, &source).unwrap();
        let destination = directory.path().join("copy.md");

        assert!(install_copy(&source, &destination).is_err());

        assert!(!destination.exists());
        // Only `outside` and the link: no temporary file stays.
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
    }

    #[test]
    fn temporary_names_are_random_and_a_temporary_file_is_for_the_user_alone() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();

        let (first, second) = (
            temporary_in(directory.path()),
            temporary_in(directory.path()),
        );

        assert_ne!(first, second);
        write_whole(&directory.path().join("a.md"), b"x").unwrap();
        let mode = fs::metadata(directory.path().join("a.md"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn the_temporary_files_of_a_pass_and_of_a_download_are_leftovers_and_nothing_else_is() {
        let hash = "a".repeat(64);
        assert!(is_leftover(".concierge-sync.0123456789abcdef.part"));
        assert!(is_leftover(&format!(".{hash}.0123456789abcdef.part")));
        for other in [
            "CLAUDE.md",
            ".gitignore",
            ".concierge",
            "notes.part",
            &format!(".{hash}.md"),
            &format!(".{}.x.part", "a".repeat(63)),
            &format!(".{}.x.part", "g".repeat(64)),
        ] {
            assert!(!is_leftover(other), "{other}");
        }
    }

    #[test]
    fn a_sweep_removes_old_leftovers_and_keeps_young_ones() {
        let directory = tempfile::tempdir().unwrap();
        let (old, young) = (
            directory.path().join(".concierge-sync.old.part"),
            directory.path().join(".concierge-sync.young.part"),
        );
        fs::write(&old, "x").unwrap();
        fs::write(&young, "x").unwrap();
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200))
            .unwrap();

        sweep(&[old.clone(), young.clone(), directory.path().join("missing")]);

        assert!(!old.exists());
        assert!(young.exists());
    }
}
