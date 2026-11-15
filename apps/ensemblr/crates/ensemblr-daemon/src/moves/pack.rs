//! The package a Move sends (ADR 0194): one file that holds the Workspace
//! bundle, `.context/`, the transcripts and the Workspace's events and rows,
//! so the transfer is one offset and one hash and resumes by offset. The
//! daemon's own format, about the size of the code that reads it, instead of
//! a `tar` dependency.
//!
//! ```text
//! "ENSEMBLR-MOVE\0"  u16 version (1)
//! record*:  u8 kind, u16 name_len, name (UTF-8), u32 mode, u64 len, bytes
//! u8 0      (the end)
//! ```
//!
//! All numbers are big-endian. A name is relative and `/`-separated; the
//! reader refuses one that is empty, absolute, holds `.`, `..`, an empty
//! component or a NUL, or is over [`NAME_MAX`] bytes, and a name that came
//! twice under one kind. It never allocates for a length it hasn't seen
//! bytes for. The reader only names and streams a record: where it goes
//! (and that nothing on the way there is a link) is the caller's, through
//! `workspace_bundle`'s placing.

use std::collections::HashSet;
use std::io::{self, Read, Write};

use ensemblr_protocol::BlobHash;
use sha2::{Digest as _, Sha256};

/// What a package begins with.
const MAGIC: &[u8] = b"ENSEMBLR-MOVE\0";

/// The format's version.
const VERSION: u16 = 1;

/// The longest name, in bytes.
pub(crate) const NAME_MAX: usize = 4096;

/// What a record holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// The Workspace bundle: a git bundle file, named `bundle`.
    Bundle = 1,
    /// A file of `.context/`, named relative to it.
    Context = 2,
    /// A transcript file, named `<session>/<relative under the Harness's
    /// place>`.
    Transcript = 3,
    /// `state.json`: the Workspace's events and local rows.
    State = 4,
}

impl Kind {
    fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Bundle),
            2 => Some(Self::Context),
            3 => Some(Self::Transcript),
            4 => Some(Self::State),
            _ => None,
        }
    }
}

/// Why a package couldn't be written or read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum PackError {
    /// It doesn't begin with the package's magic.
    #[error("not a Move package")]
    NotAPackage,
    /// It is a version this daemon doesn't read.
    #[error("a Move package of version {0}, which this daemon doesn't read")]
    Version(u16),
    /// It ends before its end marker, or inside a record.
    #[error("the package ends early")]
    Truncated,
    /// A record's kind isn't one of the four.
    #[error("the package holds a record of kind {0}")]
    Kind(u8),
    /// A name isn't a plain relative path.
    #[error("the package names {0:?}, which isn't a plain relative path")]
    Name(String),
    /// A name came twice under one kind.
    #[error("the package holds {0:?} twice")]
    Duplicate(String),
    /// Bytes follow the end marker.
    #[error("bytes follow the end of the package")]
    Trailing,
    /// The writer's source held fewer bytes than it said.
    #[error("{name:?} held {got} bytes, not the {expected} it said")]
    Short {
        /// The record.
        name: String,
        /// What was said.
        expected: u64,
        /// What there was.
        got: u64,
    },
    /// The disk or the stream failed.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Whether `name` is one a record may have.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_MAX
        && !name.contains('\0')
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// A package's size and hash, as the manifest carries them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Digest {
    /// Its size in bytes.
    pub(crate) size: u64,
    /// Its SHA-256.
    pub(crate) hash: BlobHash,
}

/// `out`, counting and hashing what passes through it.
struct Hashed<'a, W: Write> {
    out: &'a mut W,
    hasher: &'a mut Sha256,
    size: &'a mut u64,
}

impl<W: Write> Write for Hashed<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.out.write_all(bytes)?;
        self.hasher.update(bytes);
        *self.size += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Writes a package, hashing what it writes.
pub(crate) struct Writer<W: Write> {
    out: W,
    hasher: Sha256,
    size: u64,
    seen: HashSet<(u8, String)>,
}

impl<W: Write> Writer<W> {
    /// Begins a package on `out`.
    ///
    /// # Errors
    ///
    /// [`PackError::Io`] when `out` fails.
    pub(crate) fn new(out: W) -> Result<Self, PackError> {
        let mut writer = Self {
            out,
            hasher: Sha256::new(),
            size: 0,
            seen: HashSet::new(),
        };
        writer.put(MAGIC)?;
        writer.put(&VERSION.to_be_bytes())?;
        Ok(writer)
    }

    fn put(&mut self, bytes: &[u8]) -> Result<(), PackError> {
        self.out.write_all(bytes)?;
        self.hasher.update(bytes);
        self.size += bytes.len() as u64;
        Ok(())
    }

    /// Adds a record of `len` bytes, read from `body`.
    ///
    /// # Errors
    ///
    /// [`PackError::Name`] or [`PackError::Duplicate`] for a name a reader
    /// would refuse, [`PackError::Short`] when `body` ends before `len`,
    /// [`PackError::Io`] when a stream fails.
    pub(crate) fn add(
        &mut self,
        kind: Kind,
        name: &str,
        mode: u32,
        len: u64,
        body: &mut impl Read,
    ) -> Result<(), PackError> {
        if !plain(name) {
            return Err(PackError::Name(name.to_owned()));
        }
        if !self.seen.insert((kind as u8, name.to_owned())) {
            return Err(PackError::Duplicate(name.to_owned()));
        }
        let name_len = u16::try_from(name.len()).map_err(|_| PackError::Name(name.to_owned()))?;
        self.put(&[kind as u8])?;
        self.put(&name_len.to_be_bytes())?;
        self.put(name.as_bytes())?;
        self.put(&mode.to_be_bytes())?;
        self.put(&len.to_be_bytes())?;
        let copied = {
            let mut hashed = Hashed {
                out: &mut self.out,
                hasher: &mut self.hasher,
                size: &mut self.size,
            };
            io::copy(&mut body.take(len), &mut hashed)?
        };
        if copied < len {
            return Err(PackError::Short {
                name: name.to_owned(),
                expected: len,
                got: copied,
            });
        }
        Ok(())
    }

    /// Adds a record whose body is `bytes`.
    ///
    /// # Errors
    ///
    /// As [`Writer::add`].
    pub(crate) fn add_bytes(
        &mut self,
        kind: Kind,
        name: &str,
        mode: u32,
        bytes: &[u8],
    ) -> Result<(), PackError> {
        self.add(kind, name, mode, bytes.len() as u64, &mut &*bytes)
    }

    /// Ends the package: gives `out` back, flushed, with the package's size
    /// and hash.
    ///
    /// # Errors
    ///
    /// [`PackError::Io`] when `out` fails.
    pub(crate) fn finish(mut self) -> Result<(W, Digest), PackError> {
        self.put(&[0])?;
        self.out.flush()?;
        let digest = Digest {
            size: self.size,
            hash: BlobHash(format!("{:x}", self.hasher.finalize())),
        };
        Ok((self.out, digest))
    }
}

/// One record's head: what [`Reader::next_record`] found before its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    /// What it holds.
    pub(crate) kind: Kind,
    /// Its name, relative and `/`-separated.
    pub(crate) name: String,
    /// Its Unix mode.
    pub(crate) mode: u32,
    /// Its body's length.
    pub(crate) len: u64,
}

/// Reads a package record by record, holding no more than one buffer of it.
pub(crate) struct Reader<R: Read> {
    input: R,
    seen: HashSet<(u8, String)>,
    body_left: u64,
    ended: bool,
}

impl<R: Read> Reader<R> {
    /// Opens a package on `input`.
    ///
    /// # Errors
    ///
    /// [`PackError::NotAPackage`], [`PackError::Version`] or
    /// [`PackError::Truncated`] for a head that isn't a package's.
    pub(crate) fn new(mut input: R) -> Result<Self, PackError> {
        let mut magic = vec![0_u8; MAGIC.len()];
        read_exact(&mut input, &mut magic)?;
        if magic != MAGIC {
            return Err(PackError::NotAPackage);
        }
        let mut version = [0_u8; 2];
        read_exact(&mut input, &mut version)?;
        let version = u16::from_be_bytes(version);
        if version != VERSION {
            return Err(PackError::Version(version));
        }
        Ok(Self {
            input,
            seen: HashSet::new(),
            body_left: 0,
            ended: false,
        })
    }

    /// The next record's head, after skipping what is left of the last
    /// one's body; `None` at the end marker, once nothing follows it.
    ///
    /// # Errors
    ///
    /// Any [`PackError`] but `Short`: a package that doesn't read cleanly
    /// to its end is refused, not partly taken.
    pub(crate) fn next_record(&mut self) -> Result<Option<Record>, PackError> {
        if self.ended {
            return Ok(None);
        }
        self.skip_body()?;
        let mut kind = [0_u8; 1];
        read_exact(&mut self.input, &mut kind)?;
        if kind[0] == 0 {
            self.ended = true;
            let mut more = [0_u8; 1];
            return match self.input.read(&mut more) {
                Ok(0) => Ok(None),
                Ok(_) => Err(PackError::Trailing),
                Err(error) => Err(error.into()),
            };
        }
        let kind = Kind::from_byte(kind[0]).ok_or(PackError::Kind(kind[0]))?;
        let mut length = [0_u8; 2];
        read_exact(&mut self.input, &mut length)?;
        let name_len = usize::from(u16::from_be_bytes(length));
        if name_len > NAME_MAX {
            return Err(PackError::Name(format!("a name of {name_len} bytes")));
        }
        let mut name = vec![0_u8; name_len];
        read_exact(&mut self.input, &mut name)?;
        let name = String::from_utf8(name).map_err(|error| {
            PackError::Name(String::from_utf8_lossy(error.as_bytes()).into_owned())
        })?;
        if !plain(&name) {
            return Err(PackError::Name(name));
        }
        if !self.seen.insert((kind as u8, name.clone())) {
            return Err(PackError::Duplicate(name));
        }
        let mut mode = [0_u8; 4];
        read_exact(&mut self.input, &mut mode)?;
        let mut len = [0_u8; 8];
        read_exact(&mut self.input, &mut len)?;
        let len = u64::from_be_bytes(len);
        self.body_left = len;
        Ok(Some(Record {
            kind,
            name,
            mode: u32::from_be_bytes(mode),
            len,
        }))
    }

    /// Copies the current record's body to `out`.
    ///
    /// # Errors
    ///
    /// [`PackError::Truncated`] when the package ends inside it,
    /// [`PackError::Io`] when `out` fails.
    pub(crate) fn copy_body(&mut self, out: &mut impl Write) -> Result<u64, PackError> {
        let total = std::mem::take(&mut self.body_left);
        let copied = io::copy(&mut self.input.by_ref().take(total), out)?;
        if copied < total {
            return Err(PackError::Truncated);
        }
        Ok(total)
    }

    fn skip_body(&mut self) -> Result<(), PackError> {
        if self.body_left > 0 {
            self.copy_body(&mut io::sink())?;
        }
        Ok(())
    }
}

/// `read_exact`, with an end of stream as [`PackError::Truncated`].
fn read_exact(input: &mut impl Read, buffer: &mut [u8]) -> Result<(), PackError> {
    input.read_exact(buffer).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            PackError::Truncated
        } else {
            PackError::Io(error)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{Digest, Kind, NAME_MAX, PackError, Reader, Record, Writer};
    use sha2::{Digest as _, Sha256};

    fn sample() -> (Vec<u8>, Digest) {
        let mut writer = Writer::new(Vec::new()).unwrap();
        writer
            .add_bytes(Kind::Bundle, "bundle", 0o600, b"BUNDLE")
            .unwrap();
        writer
            .add_bytes(Kind::Context, "notes/plan.md", 0o644, b"# plan")
            .unwrap();
        writer
            .add_bytes(Kind::Context, "empty", 0o644, b"")
            .unwrap();
        writer
            .add_bytes(Kind::Transcript, "s1/a.jsonl", 0o600, b"{}\n")
            .unwrap();
        writer
            .add_bytes(Kind::State, "state.json", 0o600, b"{}")
            .unwrap();
        writer.finish().unwrap()
    }

    fn read_all(bytes: &[u8]) -> Result<Vec<(Record, Vec<u8>)>, PackError> {
        let mut reader = Reader::new(bytes)?;
        let mut found = Vec::new();
        while let Some(record) = reader.next_record()? {
            let mut body = Vec::new();
            reader.copy_body(&mut body)?;
            found.push((record, body));
        }
        Ok(found)
    }

    /// A package as a hand wrote it, with `record` instead of the writer's.
    fn with_record(kind: u8, name: &[u8], len: u64, body: &[u8]) -> Vec<u8> {
        let mut bytes = b"ENSEMBLR-MOVE\0".to_vec();
        bytes.extend_from_slice(&1_u16.to_be_bytes());
        bytes.push(kind);
        bytes.extend_from_slice(&u16::try_from(name.len()).unwrap().to_be_bytes());
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(&0o644_u32.to_be_bytes());
        bytes.extend_from_slice(&len.to_be_bytes());
        bytes.extend_from_slice(body);
        bytes.push(0);
        bytes
    }

    #[test]
    fn a_package_reads_back_record_for_record() {
        let (bytes, _) = sample();

        let found = read_all(&bytes).unwrap();

        let names: Vec<_> = found
            .iter()
            .map(|(record, body)| {
                (
                    record.kind,
                    record.name.as_str(),
                    record.mode,
                    body.as_slice(),
                )
            })
            .collect();
        assert_eq!(
            names,
            [
                (Kind::Bundle, "bundle", 0o600, &b"BUNDLE"[..]),
                (Kind::Context, "notes/plan.md", 0o644, &b"# plan"[..]),
                (Kind::Context, "empty", 0o644, &b""[..]),
                (Kind::Transcript, "s1/a.jsonl", 0o600, &b"{}\n"[..]),
                (Kind::State, "state.json", 0o600, &b"{}"[..]),
            ]
        );
        assert_eq!(found[0].0.len, 6);
    }

    #[test]
    fn the_digest_is_the_size_and_sha256_of_the_whole_file() {
        let (bytes, digest) = sample();

        assert_eq!(digest.size, bytes.len() as u64);
        assert_eq!(digest.hash.0, format!("{:x}", Sha256::digest(&bytes)));
    }

    #[test]
    fn a_body_left_unread_is_skipped() {
        let (bytes, _) = sample();
        let mut reader = Reader::new(bytes.as_slice()).unwrap();

        let first = reader.next_record().unwrap().unwrap();
        let second = reader.next_record().unwrap().unwrap();

        assert_eq!(
            (first.name.as_str(), second.name.as_str()),
            ("bundle", "notes/plan.md")
        );
    }

    #[test]
    fn a_body_longer_than_one_buffer_crosses_intact() {
        let big: Vec<u8> = (0..300_000_u32).map(|n| n.to_le_bytes()[0]).collect();
        let mut writer = Writer::new(Vec::new()).unwrap();
        writer
            .add_bytes(Kind::Context, "big.bin", 0o644, &big)
            .unwrap();
        let (bytes, _) = writer.finish().unwrap();

        let found = read_all(&bytes).unwrap();

        assert_eq!(found[0].1, big);
    }

    #[test]
    fn a_package_cut_anywhere_is_truncated() {
        let (bytes, _) = sample();

        for cut in 0..bytes.len() {
            let error = read_all(&bytes[..cut]).unwrap_err();
            assert!(
                matches!(error, PackError::Truncated | PackError::NotAPackage),
                "cut at {cut} gave {error:?}"
            );
        }
    }

    #[test]
    fn a_package_without_the_magic_is_not_one() {
        let mut bytes = sample().0;
        bytes[0] = b'X';

        assert!(matches!(read_all(&bytes), Err(PackError::NotAPackage)));
        assert!(matches!(
            read_all(b"hello, world, this is text"),
            Err(PackError::NotAPackage)
        ));
    }

    #[test]
    fn a_later_version_is_refused_by_name() {
        let mut bytes = sample().0;
        bytes[14..16].copy_from_slice(&2_u16.to_be_bytes());

        assert!(matches!(read_all(&bytes), Err(PackError::Version(2))));
    }

    #[test]
    fn a_record_of_an_unknown_kind_is_refused() {
        let bytes = with_record(9, b"x", 0, b"");

        assert!(matches!(read_all(&bytes), Err(PackError::Kind(9))));
    }

    #[test]
    fn a_name_that_could_leave_its_root_is_refused() {
        for name in [
            &b"../escape"[..],
            b"a/../b",
            b"/etc/passwd",
            b"a//b",
            b"a/",
            b"./a",
            b"",
            b"a\0b",
            b"..",
        ] {
            let bytes = with_record(2, name, 0, b"");

            assert!(
                matches!(read_all(&bytes), Err(PackError::Name(_))),
                "{name:?} was taken"
            );
        }
    }

    #[test]
    fn a_name_that_is_not_utf8_is_refused() {
        let bytes = with_record(2, &[0xff, 0xfe], 0, b"");

        assert!(matches!(read_all(&bytes), Err(PackError::Name(_))));
    }

    #[test]
    fn a_name_over_the_limit_is_refused_by_both_sides() {
        let name = "a".repeat(NAME_MAX + 1);

        let mut writer = Writer::new(Vec::new()).unwrap();
        assert!(matches!(
            writer.add_bytes(Kind::Context, &name, 0o644, b""),
            Err(PackError::Name(_))
        ));
        assert!(matches!(
            read_all(&with_record(2, name.as_bytes(), 0, b"")),
            Err(PackError::Name(_))
        ));
        let longest = "a".repeat(NAME_MAX);
        assert!(read_all(&with_record(2, longest.as_bytes(), 0, b"")).is_ok());
    }

    #[test]
    fn a_name_twice_under_one_kind_is_refused_and_under_two_is_not() {
        let mut writer = Writer::new(Vec::new()).unwrap();
        writer.add_bytes(Kind::Context, "a", 0o644, b"1").unwrap();
        assert!(matches!(
            writer.add_bytes(Kind::Context, "a", 0o644, b"2"),
            Err(PackError::Duplicate(_))
        ));
        writer
            .add_bytes(Kind::Transcript, "a", 0o644, b"3")
            .unwrap();

        let mut hand = with_record(2, b"a", 0, b"");
        hand.pop();
        let again = with_record(2, b"a", 0, b"");
        hand.extend_from_slice(&again[16..]);
        assert!(matches!(read_all(&hand), Err(PackError::Duplicate(_))));
    }

    #[test]
    fn a_record_longer_than_what_follows_is_truncated() {
        let bytes = with_record(2, b"a", 1_000, b"short");

        assert!(matches!(read_all(&bytes), Err(PackError::Truncated)));
    }

    #[test]
    fn a_huge_declared_length_is_not_allocated() {
        let bytes = with_record(2, b"a", u64::MAX, b"short");

        assert!(matches!(read_all(&bytes), Err(PackError::Truncated)));
    }

    #[test]
    fn bytes_after_the_end_are_refused() {
        let mut bytes = sample().0;
        bytes.push(7);

        assert!(matches!(read_all(&bytes), Err(PackError::Trailing)));
    }

    #[test]
    fn a_body_that_ends_early_fails_the_writer() {
        let mut writer = Writer::new(Vec::new()).unwrap();

        let error = writer
            .add(Kind::Context, "a", 0o644, 10, &mut &b"abc"[..])
            .unwrap_err();

        assert!(matches!(
            error,
            PackError::Short {
                expected: 10,
                got: 3,
                ..
            }
        ));
    }
}
