//! The one diff path (phase 10 plan §0.1): one side of a diff read as git
//! compares it, and two sides' hunks. The change stats, the Changes
//! lists, the diff view and the agents' patch text all go through here.
//!
//! A side is read through gix's resource cache, so `.gitattributes` and
//! the worktree-to-git conversion (`eol`, `text`, `binary`, `-diff`) apply
//! as in `git diff`; textconv drivers don't run. A side's hash is its git
//! blob id after that conversion, so "unchanged" and a Viewed mark compare
//! as git does. The diff is gitoxide's `gix-imara-diff`, Histogram, with
//! git's slider heuristics.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::review::hunks::HunkSpan;
use ensemblr_core::review::{ContentHash, Lines};
use ensemblr_protocol::TextMeta;
use gix::bstr::ByteSlice;
use gix::diff::blob::pipeline::{Mode, WorktreeRoots};
use gix::diff::blob::platform::resource::Data;
use gix::diff::blob::{Algorithm, InternedInput, Platform, ResourceKind};
use gix::objs::tree::EntryKind;
use gix::{ObjectId, Repository};

use crate::git::read;

/// Sides larger than this are neither diffed nor counted (phase 4).
pub(crate) const LARGEST: u64 = 8 * 1024 * 1024;

/// A side shows at most this many lines, and isn't highlighted past it.
pub(crate) const DISPLAY_LINES: usize = 20_000;

/// A side shows at most this many bytes.
pub(crate) const DISPLAY_BYTES: usize = 1024 * 1024;

/// How far into a file git looks for a NUL byte to call it binary.
const BINARY_PROBE: usize = 8000;

/// What a side holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Body {
    /// Text, all of it, in git's form.
    Text(Vec<u8>),
    /// Binary: no text.
    Binary,
    /// Over [`LARGEST`]: its first [`DISPLAY_BYTES`] only.
    Large(Vec<u8>),
}

/// One side of a diff, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Side {
    /// Its git blob id.
    pub(crate) hash: ContentHash,
    /// Its bytes, all of them.
    pub(crate) bytes: u64,
    /// Its lines, all of them; 0 for a binary side.
    pub(crate) lines: u32,
    /// What it holds.
    pub(crate) body: Body,
}

impl Side {
    fn new(hash: ContentHash, bytes: Vec<u8>) -> Self {
        let len = bytes.len() as u64;
        Self {
            hash,
            bytes: len,
            lines: count_lines(&bytes),
            body: Body::Text(bytes),
        }
    }

    fn binary(hash: ContentHash, bytes: u64) -> Self {
        Self {
            hash,
            bytes,
            lines: 0,
            body: Body::Binary,
        }
    }

    fn large(hash: ContentHash, bytes: u64, lines: u32, head: Vec<u8>) -> Self {
        if is_binary(&head) {
            return Self::binary(hash, bytes);
        }
        Self {
            hash,
            bytes,
            lines,
            body: Body::Large(head),
        }
    }

    /// What a diff says of it.
    pub(crate) fn meta(&self) -> TextMeta {
        TextMeta {
            hash: Some(self.hash),
            lines: self.lines,
            bytes: self.bytes,
            binary: self.body == Body::Binary,
            truncated: matches!(self.body, Body::Large(_))
                || self.bytes > DISPLAY_BYTES as u64
                || self.lines as usize > DISPLAY_LINES,
        }
    }

    /// Its text as shown, cut at the display limit: lossy UTF-8. `None` for
    /// a binary side.
    pub(crate) fn display(&self) -> Option<Arc<str>> {
        let bytes = match &self.body {
            Body::Text(bytes) | Body::Large(bytes) => bytes,
            Body::Binary => return None,
        };
        let mut end = bytes
            .iter()
            .enumerate()
            .filter(|(_, byte)| **byte == b'\n')
            .nth(DISPLAY_LINES - 1)
            .map_or(bytes.len(), |(newline, _)| newline + 1);
        end = end.min(DISPLAY_BYTES);
        Some(String::from_utf8_lossy(bytes.get(..end).unwrap_or(bytes)).into())
    }

    /// All of its text, for a diff; `None` for a binary or large side.
    pub(crate) fn text(&self) -> Option<&[u8]> {
        match &self.body {
            Body::Text(bytes) => Some(bytes),
            Body::Binary | Body::Large(_) => None,
        }
    }
}

/// Reads sides of one repository; each read goes through gix's resource
/// cache and is let go of after it, so a batch of reads holds one at a
/// time.
pub(crate) struct Reader<'repo> {
    repo: &'repo Repository,
    platform: Platform,
    root: Option<PathBuf>,
}

impl std::fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl<'repo> Reader<'repo> {
    /// A reader of `repo`'s objects and its worktree's files.
    pub(crate) fn new(repo: &'repo Repository) -> gix::Result<Self> {
        let root = repo.workdir().map(Path::to_path_buf);
        let platform = repo.diff_resource_cache(
            Mode::ToGit,
            WorktreeRoots {
                old_root: None,
                new_root: root.clone(),
            },
        )?;
        Ok(Self {
            repo,
            platform,
            root,
        })
    }

    /// Blob `id`, whose attributes are those of `path`.
    pub(crate) fn blob(&mut self, id: ObjectId, path: &str) -> gix::Result<Side> {
        let hash = content_hash(id)?;
        let stored = self.repo.find_header(id)?.size();
        if stored > LARGEST {
            let data = read::blob(self.repo, id)?;
            let head = data.get(..DISPLAY_BYTES).unwrap_or(&data).to_vec();
            return Ok(Side::large(hash, stored, count_lines(&data), head));
        }
        self.platform.set_resource(
            id,
            EntryKind::Blob,
            path.as_bytes().as_bstr(),
            ResourceKind::OldOrSource,
            &self.repo.objects,
        )?;
        let side = match self.data(ResourceKind::OldOrSource) {
            Some(Data::Buffer { buf, .. }) => Side::new(hash, buf.to_vec()),
            Some(Data::Binary { size }) => Side::binary(hash, size),
            Some(Data::Missing) | None => Side::binary(hash, stored),
        };
        self.platform.clear_resource_cache_keep_allocation();
        Ok(side)
    }

    /// The worktree's file at `path` as it is now, in git's form; `None`
    /// when nothing, or a directory, is there.
    pub(crate) fn worktree(&mut self, path: &str) -> gix::Result<Option<Side>> {
        let Some(full) = self.root.as_ref().map(|root| root.join(path)) else {
            return Ok(None);
        };
        let meta = match fs::symlink_metadata(&full) {
            Ok(meta) => meta,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(gix::Error::from_error(error)),
        };
        let mode = if meta.is_symlink() {
            EntryKind::Link
        } else if meta.is_file() {
            EntryKind::Blob
        } else {
            return Ok(None);
        };
        if mode == EntryKind::Blob && meta.len() > LARGEST {
            return stream(&full, meta.len()).map(Some);
        }
        self.platform.set_resource(
            ObjectId::null(self.repo.object_hash()),
            mode,
            path.as_bytes().as_bstr(),
            ResourceKind::NewOrDestination,
            &self.repo.objects,
        )?;
        let side = match self.data(ResourceKind::NewOrDestination) {
            Some(Data::Buffer { buf, .. }) => Some(Side::new(blob_hash(buf)?, buf.to_vec())),
            Some(Data::Binary { size }) => {
                // The cache keeps no bytes of a binary file: hash them as
                // they are.
                let raw = fs::read(&full).map_err(gix::Error::from_error)?;
                Some(Side::binary(blob_hash(&raw)?, size))
            }
            Some(Data::Missing) | None => None,
        };
        self.platform.clear_resource_cache_keep_allocation();
        Ok(side)
    }

    fn data(&self, kind: ResourceKind) -> Option<Data<'_>> {
        self.platform.resource(kind).map(|resource| resource.data)
    }
}

/// A file as it is on disk, with no conversion: one outside the worktree.
pub(crate) fn raw_file(path: &Path) -> gix::Result<Side> {
    let size = fs::metadata(path).map_err(gix::Error::from_error)?.len();
    if size > LARGEST {
        return stream(path, size);
    }
    let bytes = fs::read(path).map_err(gix::Error::from_error)?;
    let hash = blob_hash(&bytes)?;
    Ok(if is_binary(&bytes) {
        Side::binary(hash, size)
    } else {
        Side::new(hash, bytes)
    })
}

/// A large worktree file, hashed and counted as it streams by, its head
/// kept. shortcut: git's conversion isn't applied past [`LARGEST`]; apply
/// it if a large text file with `eol` rules shows changed when it isn't.
fn stream(path: &Path, size: u64) -> gix::Result<Side> {
    let file = File::open(path).map_err(gix::Error::from_error)?;
    let mut hasher = gix::hash::hasher(gix::hash::Kind::Sha1);
    hasher.update(format!("blob {size}\0").as_bytes());
    let (mut head, mut newlines, mut last) = (Vec::new(), 0_u32, None);
    let mut chunk = vec![0; 64 * 1024];
    let mut file = file.take(size);
    loop {
        let read = file.read(&mut chunk).map_err(gix::Error::from_error)?;
        let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
            break;
        };
        hasher.update(bytes);
        let lines = bytes.find_iter("\n").count();
        newlines = newlines.saturating_add(u32::try_from(lines).unwrap_or(u32::MAX));
        last = bytes.last().copied();
        let room = DISPLAY_BYTES.saturating_sub(head.len());
        head.extend_from_slice(bytes.get(..room).unwrap_or(bytes));
    }
    let lines = newlines.saturating_add(u32::from(last.is_some_and(|byte| byte != b'\n')));
    Ok(Side::large(
        content_hash(hasher.try_finalize()?)?,
        size,
        lines,
        head,
    ))
}

/// What a diff of two sides works out, which the diff cache keeps by
/// their hashes: both sides' facts, the hunks and their line counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Computed {
    /// The old side; all default when there is none.
    pub(crate) old: TextMeta,
    /// The new side.
    pub(crate) new: TextMeta,
    /// The hunks; none when a side is binary or large.
    pub(crate) hunks: Vec<HunkSpan>,
    /// Lines added and removed; `None` when a side is binary or large.
    pub(crate) lines: Option<Lines>,
}

impl Computed {
    /// Whether either side is binary.
    pub(crate) const fn binary(&self) -> bool {
        self.old.binary || self.new.binary
    }

    /// About what the cache spends on it.
    pub(crate) const fn weight(&self) -> usize {
        128 + self.hunks.len() * size_of::<HunkSpan>()
    }
}

/// The diff from `old` to `new`; a side that isn't there is empty.
pub(crate) fn compute(old: Option<&Side>, new: Option<&Side>) -> Computed {
    let (hunks, lines) = match (whole(old), whole(new)) {
        (Some(before), Some(after)) => {
            let hunks = hunks(before, after);
            let lines = hunks.iter().fold(Lines::default(), |lines, hunk| Lines {
                added: lines.added + (hunk.new.end - hunk.new.start),
                removed: lines.removed + (hunk.old.end - hunk.old.start),
            });
            (hunks, Some(lines))
        }
        _ => (Vec::new(), None),
    };
    let meta = |side: Option<&Side>| side.map_or_else(TextMeta::default, Side::meta);
    Computed {
        old: meta(old),
        new: meta(new),
        hunks,
        lines,
    }
}

/// All of a side's text; empty for a side that isn't there.
fn whole(side: Option<&Side>) -> Option<&[u8]> {
    side.map_or(Some(&[]), Side::text)
}

/// The hunks from `old` to `new`, by line.
pub(crate) fn hunks(old: &[u8], new: &[u8]) -> Vec<HunkSpan> {
    let input = InternedInput::new(old, new);
    gix::diff::blob::diff_with_slider_heuristics(Algorithm::Histogram, &input)
        .hunks()
        .map(|hunk| HunkSpan {
            old: hunk.before,
            new: hunk.after,
        })
        .collect()
}

/// The git blob id of `bytes`.
pub(crate) fn blob_hash(bytes: &[u8]) -> gix::Result<ContentHash> {
    content_hash(gix::objs::compute_hash(
        gix::hash::Kind::Sha1,
        gix::objs::Kind::Blob,
        bytes,
    )?)
}

/// `id` as review keys it.
pub(crate) fn content_hash(id: ObjectId) -> gix::Result<ContentHash> {
    <[u8; 20]>::try_from(id.as_slice())
        .map(ContentHash::from_bytes)
        .map_err(|_| gix::Error::from_error(NotSha1))
}

/// `hash` as gix keys it.
pub(crate) fn object_id(hash: ContentHash) -> ObjectId {
    ObjectId::Sha1(*hash.as_bytes())
}

/// Review keys content by SHA-1 ids only.
#[derive(Debug, thiserror::Error)]
#[error("the repository's objects aren't SHA-1")]
struct NotSha1;

/// How many lines `bytes` has: a last line without its newline counts.
pub(crate) fn count_lines(bytes: &[u8]) -> u32 {
    let newlines = bytes.find_iter("\n").count();
    let last = usize::from(bytes.last().is_some_and(|&byte| byte != b'\n'));
    u32::try_from(newlines + last).unwrap_or(u32::MAX)
}

/// Whether git would call `bytes` binary: a NUL byte near the start.
pub(crate) fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_PROBE).any(|&byte| byte == 0)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::Lines;
    use ensemblr_core::review::hunks::HunkSpan;

    use super::{Body, DISPLAY_LINES, Side, blob_hash, compute, count_lines};

    fn side(text: &str) -> Side {
        Side::new(
            blob_hash(text.as_bytes()).unwrap(),
            text.as_bytes().to_vec(),
        )
    }

    #[test]
    fn a_sides_hash_is_its_git_blob_id() {
        assert_eq!(
            blob_hash(b"").unwrap().to_string(),
            "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
        );
        assert_eq!(
            blob_hash(b"hello\n").unwrap().to_string(),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
    }

    #[test]
    fn lines_count_a_last_line_without_its_newline() {
        assert_eq!(count_lines(b""), 0);
        assert_eq!(count_lines(b"a\n"), 1);
        assert_eq!(count_lines(b"a\nb"), 2);
    }

    #[test]
    fn a_diff_has_hunks_and_counts_and_a_missing_side_is_empty() {
        let computed = compute(Some(&side("a\nb\nc\n")), Some(&side("a\nB\nc\nd\n")));
        assert_eq!(
            computed.hunks,
            [
                HunkSpan {
                    old: 1..2,
                    new: 1..2
                },
                HunkSpan {
                    old: 3..3,
                    new: 3..4
                }
            ]
        );
        assert_eq!(
            computed.lines,
            Some(Lines {
                added: 2,
                removed: 1
            })
        );

        let added = compute(None, Some(&side("x\n")));
        assert_eq!(added.old.hash, None);
        assert_eq!(
            added.lines,
            Some(Lines {
                added: 1,
                removed: 0
            })
        );
    }

    #[test]
    fn a_long_text_shows_its_first_lines_and_says_it_is_cut() {
        let text: String = (0..DISPLAY_LINES + 5)
            .map(|line| line.to_string() + "\n")
            .collect();
        let long = side(&text);

        let shown = long.display().unwrap();
        assert_eq!(shown.lines().count(), DISPLAY_LINES);
        assert!(long.meta().truncated);
        assert!(!side("short\n").meta().truncated);
    }

    #[test]
    fn a_binary_or_large_side_has_no_hunks_or_counts() {
        let binary = Side {
            body: Body::Binary,
            ..side("")
        };
        let computed = compute(Some(&side("a\n")), Some(&binary));
        assert!(computed.binary());
        assert_eq!((computed.hunks.len(), computed.lines), (0, None));
    }
}
