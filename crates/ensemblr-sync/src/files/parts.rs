//! A Harness's transcript as the Sync server holds it (Concierge ADR 0074):
//! append-only parts. When a turn ends, what was appended to the file goes
//! up as the next part; when a turn starts on another Machine, the parts
//! since the last part 0 are put together where that Machine's Harness
//! looks. The bytes are never rewritten.
//!
//! [`Held`] is what a Machine remembers of its own file: how many of its
//! bytes are on the server, their hash, and the parts they make up. The
//! file is in a directory an agent can write in, so it is opened without
//! following a link, and a link anywhere from the Harness's root down to
//! the file's directory is refused ([`refuse_links`]). Everything here
//! blocks; callers run it off the async threads.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use ensemblr_event::{BlobHash, BlobHasher};
use serde::{Deserialize, Serialize};

pub use ensemblr_host::files::Staged;

use super::{below, disk};

/// What this Machine's transcript file is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// The Harness session it belongs to.
    pub session: String,
    /// How many bytes from its start are the parts.
    pub bytes: u64,
    /// The hash of those bytes.
    pub hash: String,
    /// The parts they are made of, by hash, in order.
    pub parts: Vec<String>,
}

/// What a read of the transcript file found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inspected {
    /// How long the file is.
    pub length: u64,
    /// How many of its bytes end at the last line break: only whole lines
    /// go up.
    pub complete: u64,
    /// Whether the bytes this Machine says are on the server are still the
    /// start of the file.
    pub prefix_matches: bool,
    /// The hash of the whole lines.
    pub whole: BlobHash,
}

/// Fails when `root`, or a directory between it and `entry`, is a link.
///
/// # Errors
///
/// As [`disk::refuse_link`].
pub fn refuse_links(root: &Path, entry: &Path) -> io::Result<()> {
    disk::refuse_link(root)?;
    let mut at = root.to_owned();
    for part in entry
        .strip_prefix(root)
        .unwrap_or(Path::new(""))
        .components()
    {
        at.push(part);
        disk::refuse_link(&at)?;
    }
    Ok(())
}

/// Reads the transcript at `path`: `None` when it isn't there. `held` is
/// how many bytes of its start this Machine says are on the server, and
/// their hash.
///
/// # Errors
///
/// What opening or reading it failed with; a link isn't followed.
pub fn inspect(path: &Path, held: Option<(u64, &str)>) -> io::Result<Option<Inspected>> {
    let mut file = match disk::open_nofollow(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let length = file.metadata()?.len();
    let complete = last_line_break(&mut file, length)?;
    file.seek(SeekFrom::Start(0))?;
    let mut hasher = BlobHasher::new();
    let mut prefix_matches = false;
    let mut read = 0;
    if let Some((bytes, hash)) = held
        && bytes > 0
        && bytes <= complete
    {
        read = disk::feed(&mut hasher, &mut file, bytes)?;
        prefix_matches = read == bytes && hasher.clone().finish().to_string() == hash;
    }
    read += disk::feed(&mut hasher, &mut file, complete - read)?;
    debug_assert!(read <= complete);
    Ok(Some(Inspected {
        length,
        complete,
        prefix_matches,
        whole: hasher.finish(),
    }))
}

/// How many of the `length` bytes of `file` end at the last line break, 0
/// when there is none.
///
/// # Errors
///
/// What reading the file failed with.
pub fn last_line_break(file: &mut File, length: u64) -> io::Result<u64> {
    Ok(line_break_in(file, 0, length)?.unwrap_or(0))
}

/// Where the last line break in the bytes of `file` from `start` up to
/// `end` ends, as an offset from the start of the file, or `None` when
/// there is no line break in them.
fn line_break_in(file: &mut File, start: u64, end: u64) -> io::Result<Option<u64>> {
    let mut chunk = Vec::with_capacity(disk::CHUNK);
    let mut stop = end;
    while stop > start {
        let from = stop.saturating_sub(disk::CHUNK as u64).max(start);
        file.seek(SeekFrom::Start(from))?;
        disk::read_chunk(file, stop - from, &mut chunk)?;
        if let Some(position) = chunk.iter().rposition(|byte| *byte == b'\n') {
            return Ok(Some(from + position as u64 + 1));
        }
        stop = from;
    }
    Ok(None)
}

/// Where the parts that make up the bytes of the file at `path` from
/// `from` up to `complete` begin and end, in order. One piece, unless the
/// server takes no more than `limit` bytes in a file: then each ends at a
/// line break so that it fits. `None` when a line is longer than the limit,
/// which no part can hold.
///
/// # Errors
///
/// What reading the file failed with.
pub fn pieces(
    path: &Path,
    from: u64,
    complete: u64,
    limit: Option<u64>,
) -> io::Result<Option<Vec<(u64, u64)>>> {
    let Some(limit) = limit.filter(|limit| *limit > 0) else {
        return Ok(Some(vec![(from, complete)]));
    };
    if complete.saturating_sub(from) <= limit {
        return Ok(Some(vec![(from, complete)]));
    }
    let mut file = disk::open_nofollow(path)?;
    let mut ranges = Vec::new();
    let mut start = from;
    while start < complete {
        let reach = start.saturating_add(limit).min(complete);
        let end = if reach == complete {
            complete
        } else {
            match line_break_in(&mut file, start, reach)? {
                Some(end) => end,
                None => return Ok(None),
            }
        };
        ranges.push((start, end));
        start = end;
    }
    Ok(Some(ranges))
}

/// What a turn's end sends of the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToSend {
    /// Nothing is new.
    Nothing,
    /// What follows the first `from` bytes, as part number `part`.
    Append {
        /// Where the new bytes start.
        from: u64,
        /// The part's number.
        part: u32,
    },
    /// The whole file, as part 0.
    Whole,
}

/// What to send of a file read as `inspected` when this Machine says it
/// holds `held` and the log's parts are `log`.
///
/// What was appended goes as the part after the ones this Machine's file
/// holds. When the log has more parts than that, because another Machine
/// sent one while this Machine's turn ran, this part takes a number the log
/// has: the part that was first stays, this one is dropped, and the next
/// turn here writes the log's transcript back (Concierge ADR 0074). The
/// whole file as part 0 would start the transcript over and erase the
/// other turn.
#[must_use]
pub fn what_to_send(
    held: Option<&Held>,
    session: &str,
    log: &[String],
    inspected: &Inspected,
) -> ToSend {
    if inspected.complete == 0 {
        return ToSend::Nothing;
    }
    match held {
        Some(held)
            if held.session == session
                && !held.parts.is_empty()
                && log.starts_with(&held.parts)
                && inspected.prefix_matches =>
        {
            if inspected.complete > held.bytes {
                ToSend::Append {
                    from: held.bytes,
                    part: u32::try_from(held.parts.len()).unwrap_or(u32::MAX),
                }
            } else {
                ToSend::Nothing
            }
        }
        _ => ToSend::Whole,
    }
}

/// What a turn's start does to the transcript file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToFill {
    /// It holds what the log has.
    Nothing,
    /// It holds the log's first `from` parts and nothing else: append the
    /// rest.
    Append {
        /// How many of the log's parts it holds.
        from: usize,
    },
    /// Write the log's transcript, replacing the file.
    Rewrite,
}

/// What this Machine's file, which is `length` bytes long and starts with
/// the bytes it says are on the server when `prefix_matches`, needs to be
/// the log's transcript.
#[must_use]
pub fn what_to_fill(
    held: Option<&Held>,
    session: &str,
    log: &[String],
    exists: bool,
    prefix_matches: bool,
    length: u64,
) -> ToFill {
    let Some(held) = held else {
        return ToFill::Rewrite;
    };
    if !exists || held.session != session || !prefix_matches {
        return ToFill::Rewrite;
    }
    if held.parts == log {
        return ToFill::Nothing;
    }
    if log.starts_with(&held.parts) && length == held.bytes {
        ToFill::Append {
            from: held.parts.len(),
        }
    } else {
        ToFill::Rewrite
    }
}

/// What a transcript file is after it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    /// Its length.
    pub bytes: u64,
    /// Its hash.
    pub hash: BlobHash,
}

/// Writes `parts`, in order, into the transcript at `path`: after what is
/// there when `append`, and as the whole of it, through a temporary file
/// beside it named with `prefix` that is renamed into place, when not.
/// `places` are `root`, where a link is refused from, and `entry`, the
/// directory of the file. `path` is below `root`, and is reached from it
/// without following a link, so a directory swapped for one after the check
/// takes nothing.
///
/// # Errors
///
/// What refusing a link, reading a part or writing the file failed with.
pub fn write(
    path: &Path,
    places: (&Path, &Path),
    parts: &[PathBuf],
    append: bool,
    prefix: &str,
) -> io::Result<Written> {
    let (root, entry) = places;
    refuse_links(root, entry)?;
    let relative = path
        .strip_prefix(root)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "not below its root"))?;
    disk::private_directory(root)?;
    if append {
        append_parts(root, relative, parts)
    } else {
        rewrite_parts(root, relative, parts, prefix)
    }
}

/// Appends `parts` to the transcript at `relative` below `root`, as it is.
fn append_parts(root: &Path, relative: &Path, parts: &[PathBuf]) -> io::Result<Written> {
    let mut file = below::append_below(root, relative)?;
    for part in parts {
        io::copy(&mut File::open(part)?, &mut file)?;
    }
    file.flush()?;
    file.seek(SeekFrom::Start(0))?;
    Ok(Written {
        hash: disk::hash_open(&mut file)?,
        bytes: file.metadata()?.len(),
    })
}

/// Writes `parts` as the whole transcript at `relative` below `root`,
/// through a temporary file beside it that is renamed into place.
fn rewrite_parts(
    root: &Path,
    relative: &Path,
    parts: &[PathBuf],
    prefix: &str,
) -> io::Result<Written> {
    let mut joined = Joined {
        left: parts.iter(),
        open: None,
        hashed: disk::Hashing::new(io::sink()),
        bytes: 0,
    };
    below::install_below(&mut joined, root, relative, prefix)?;
    Ok(Written {
        bytes: joined.bytes,
        hash: joined.hashed.finish(),
    })
}

/// Files read one after the other as one, hashed and counted as they are
/// read. Only the one being read is open: a long transcript has more parts
/// than a process may hold files open.
struct Joined<'a> {
    /// The files not opened yet.
    left: std::slice::Iter<'a, PathBuf>,
    /// The file being read.
    open: Option<File>,
    /// The hash of what was read.
    hashed: disk::Hashing<io::Sink>,
    /// How many bytes were read.
    bytes: u64,
}

impl Read for Joined<'_> {
    /// Reads the next bytes of the files into `buffer`, opening the next one
    /// at the end of each. Returns how many it read, `0` after the last.
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        loop {
            if let Some(file) = &mut self.open {
                let read = file.read(buffer)?;
                if read > 0 {
                    self.hashed
                        .write_all(buffer.get(..read).unwrap_or_default())?;
                    self.bytes += read as u64;
                    return Ok(read);
                }
                self.open = None;
            }
            let Some(next) = self.left.next() else {
                return Ok(0);
            };
            self.open = Some(File::open(next)?);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use ensemblr_event::BlobHash;
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

    use super::{
        Held, ToFill, ToSend, append_parts, inspect, pieces, rewrite_parts, what_to_fill,
        what_to_send, write,
    };

    const PREFIX: &str = ".app-sync.";

    fn hash(text: &str) -> String {
        BlobHash::of(text.as_bytes()).to_string()
    }

    #[test]
    fn a_transcript_of_more_parts_than_may_be_open_at_once_is_put_back() {
        const MAY_BE_OPEN: u64 = 64;
        let directory = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(directory.path()).unwrap();
        let parts: Vec<_> = (0..MAY_BE_OPEN * 4)
            .map(|index| {
                let part = root.join(format!("part-{index}"));
                fs::write(&part, "line\n").unwrap();
                part
            })
            .collect();
        let before = getrlimit(Resource::Nofile);
        let limit = Rlimit {
            current: Some(MAY_BE_OPEN),
            ..before
        };
        setrlimit(Resource::Nofile, limit).unwrap();

        let written = rewrite_parts(&root, Path::new("s.jsonl"), &parts, PREFIX);
        setrlimit(Resource::Nofile, before).unwrap();

        let whole = "line\n".repeat(parts.len());
        let written = written.unwrap();
        assert_eq!(fs::read_to_string(root.join("s.jsonl")).unwrap(), whole);
        assert_eq!(written.bytes, whole.len() as u64);
        assert_eq!(written.hash.to_string(), hash(&whole));
    }

    fn held(parts: &[&str], text: &str) -> Held {
        Held {
            session: "s".to_owned(),
            bytes: text.len() as u64,
            hash: hash(text),
            parts: parts.iter().map(|part| hash(part)).collect(),
        }
    }

    #[test]
    fn a_grown_file_sends_what_was_appended_and_a_different_one_goes_whole() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("s.jsonl");
        fs::write(&path, "one\ntwo\nthree\npartial").unwrap();
        let mine = held(&["one\ntwo\n"], "one\ntwo\n");
        let inspected = inspect(&path, Some((mine.bytes, &mine.hash)))
            .unwrap()
            .unwrap();

        assert_eq!(inspected.complete, 14);
        assert!(inspected.prefix_matches);
        assert_eq!(
            what_to_send(Some(&mine), "s", &mine.parts, &inspected),
            ToSend::Append { from: 8, part: 1 }
        );
        assert_eq!(
            what_to_send(Some(&mine), "other", &mine.parts, &inspected),
            ToSend::Whole
        );
        assert_eq!(what_to_send(None, "s", &[], &inspected), ToSend::Whole);
        assert!(
            inspect(&directory.path().join("none"), None)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_file_with_a_prefix_of_the_logs_parts_gets_the_rest_and_another_is_rewritten() {
        let mine = held(&["one\n"], "one\n");
        let log = vec![hash("one\n"), hash("two\n")];

        assert_eq!(
            what_to_fill(Some(&mine), "s", &log, true, true, 4),
            ToFill::Append { from: 1 }
        );
        assert_eq!(
            what_to_fill(Some(&mine), "s", &mine.parts, true, true, 4),
            ToFill::Nothing
        );
        assert_eq!(
            what_to_fill(Some(&mine), "s", &log, true, true, 9),
            ToFill::Rewrite
        );
        assert_eq!(
            what_to_fill(None, "s", &log, false, false, 0),
            ToFill::Rewrite
        );
    }

    #[test]
    fn a_range_that_fits_is_one_piece_and_a_larger_one_is_cut_at_line_breaks() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("s.jsonl");
        fs::write(&path, "aaaa\nbb\ncccccc\n").unwrap();

        assert_eq!(pieces(&path, 0, 15, None).unwrap(), Some(vec![(0, 15)]));
        assert_eq!(
            pieces(&path, 0, 15, Some(8)).unwrap(),
            Some(vec![(0, 8), (8, 15)])
        );
        assert_eq!(pieces(&path, 0, 15, Some(3)).unwrap(), None);
    }

    #[test]
    fn parts_are_appended_in_place_or_written_whole_and_never_through_a_link() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("root");
        let entry = root.join("entry");
        let path = entry.join("s.jsonl");
        let (one, two) = (directory.path().join("1"), directory.path().join("2"));
        fs::write(&one, "one\n").unwrap();
        fs::write(&two, "two\n").unwrap();

        write(
            &path,
            (&root, &entry),
            std::slice::from_ref(&one),
            false,
            PREFIX,
        )
        .unwrap();
        let written = write(&path, (&root, &entry), &[two], true, PREFIX).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
        assert_eq!(written.hash, BlobHash::of(b"one\ntwo\n"));
        let elsewhere = directory.path().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        let linked = root.join("linked");
        symlink(&elsewhere, &linked).unwrap();
        assert!(
            write(
                &linked.join("s.jsonl"),
                (&root, &linked),
                &[one],
                false,
                PREFIX
            )
            .is_err()
        );
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
    }

    /// The directory of the file is checked before it is written to, and an
    /// agent can swap it for a link in between.
    #[test]
    fn a_directory_swapped_after_the_check_takes_neither_an_append_nor_a_rewrite() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("a.jsonl"), "mine\n").unwrap();
        symlink(outside.path(), root.path().join("entry")).unwrap();
        let part = root.path().join("part");
        fs::write(&part, "theirs\n").unwrap();
        let relative = Path::new("entry/a.jsonl");

        assert!(append_parts(root.path(), relative, std::slice::from_ref(&part)).is_err());
        assert!(rewrite_parts(root.path(), relative, &[part], PREFIX).is_err());

        assert_eq!(
            fs::read_to_string(outside.path().join("a.jsonl")).unwrap(),
            "mine\n"
        );
    }
}
