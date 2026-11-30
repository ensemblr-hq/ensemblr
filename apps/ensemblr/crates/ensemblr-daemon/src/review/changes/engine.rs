//! The diff engine's caches and reads (plan §2.2): one diff per blob pair
//! in a byte-bounded diff cache, texts by content in a text cache, word
//! diffs per hunk in a word cache, a commit's files by its id. Everything
//! here runs on the blocking pool.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use ensemblr_core::review::hunks::{HunkSpan, LineMap};
use ensemblr_core::review::patch::{self, FilePatch};
use ensemblr_core::review::{CommitId, ContentHash};
use ensemblr_protocol::{
    DiffKey, FileDiff, HunkWords, LineWords, ReviewFailure, SideText, TextAnswer, TextMeta,
};
use gix::Repository;
use gix::diff::blob::sources::words;
use gix::diff::blob::{Diff, Hunk, InternedInput};

use super::Fault;
use super::lists::{Listing, New, Resolved};
use super::lru::ByteLru;
use crate::state::lock;
use crate::stats::side::{self, Computed, Reader, Side};

/// The diff cache's budget.
const DIFFS: usize = 32 * 1024 * 1024;
/// The text cache's budget.
const TEXTS: usize = 64 * 1024 * 1024;
/// The word cache's budget.
const WORDS: usize = 8 * 1024 * 1024;
/// The budget for commits' file lists.
const COMMITS: usize = 4 * 1024 * 1024;

/// A text the cache holds: what a diff says of it, and the text as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Known {
    /// Its facts.
    pub(super) meta: TextMeta,
    /// The text, cut at the display limit; `None` when binary.
    pub(super) text: Option<Arc<str>>,
}

/// The daemon-wide caches, in memory only.
#[derive(Debug)]
pub(super) struct Caches {
    diffs: Mutex<ByteLru<DiffKey, Arc<Computed>>>,
    texts: Mutex<ByteLru<ContentHash, Arc<Known>>>,
    words: Mutex<ByteLru<(DiffKey, u32), Arc<HunkWords>>>,
    commits: Mutex<ByteLru<CommitId, Arc<Listing>>>,
}

impl Default for Caches {
    fn default() -> Self {
        Self {
            diffs: Mutex::new(ByteLru::new(DIFFS)),
            texts: Mutex::new(ByteLru::new(TEXTS)),
            words: Mutex::new(ByteLru::new(WORDS)),
            commits: Mutex::new(ByteLru::new(COMMITS)),
        }
    }
}

impl Caches {
    /// The diff of `key`'s sides, if worked out already.
    pub(super) fn diff(&self, key: DiffKey) -> Option<Arc<Computed>> {
        lock(&self.diffs).get(&key)
    }

    /// Keeps the diff of `key`'s sides.
    pub(super) fn put_diff(&self, key: DiffKey, computed: &Arc<Computed>) {
        lock(&self.diffs).insert(key, Arc::clone(computed), computed.weight());
    }

    /// The text with content `hash`, if held.
    pub(super) fn text(&self, hash: ContentHash) -> Option<Arc<Known>> {
        lock(&self.texts).get(&hash)
    }

    /// Keeps `side`'s text, and answers it.
    pub(super) fn put_text(&self, side: &Side) -> Arc<Known> {
        let known = Arc::new(Known {
            meta: side.meta(),
            text: side.display(),
        });
        let bytes = 64 + known.text.as_ref().map_or(0, |text| text.len());
        lock(&self.texts).insert(side.hash, Arc::clone(&known), bytes);
        known
    }

    pub(super) fn commit(&self, commit: CommitId) -> Option<Arc<Listing>> {
        lock(&self.commits).get(&commit)
    }

    pub(super) fn put_commit(&self, commit: CommitId, files: &Listing) {
        let bytes = 64 + files.files.len() * 256;
        lock(&self.commits).insert(commit, Arc::new(files.clone()), bytes);
    }
}

/// The key of a diff of `old` against `new`.
const fn key(old: Option<&Side>, new: Option<&Side>) -> DiffKey {
    DiffKey {
        old: match old {
            Some(side) => Some(side.hash),
            None => None,
        },
        new: match new {
            Some(side) => Some(side.hash),
            None => None,
        },
    }
}

/// Both sides of `resolved`, read from the repository and the worktree.
pub(super) fn sides(
    repo: &Repository,
    resolved: &Resolved,
) -> Result<(Option<Side>, Option<Side>), Fault> {
    let mut reader = Reader::new(repo)?;
    let old = match &resolved.old {
        Some((id, path)) => Some(reader.blob(*id, path)?),
        None => None,
    };
    let new = match resolved.new {
        New::Worktree => reader.worktree(resolved.path.as_str())?,
        New::Blob(id) => Some(reader.blob(id, resolved.path.as_str())?),
        New::Gone => None,
    };
    if old.is_none() && new.is_none() {
        return Err(ReviewFailure::NotAFile {
            path: resolved.path.clone(),
        }
        .into());
    }
    Ok((old, new))
}

/// The diff of `resolved`'s sides, worked out once per pair of contents:
/// `listed` is what the stats worked out already, if they did.
pub(super) fn computed(
    caches: &Caches,
    (old, new): (Option<&Side>, Option<&Side>),
    listed: Option<&Arc<Computed>>,
) -> (DiffKey, Arc<Computed>) {
    let key = key(old, new);
    let computed = caches
        .diff(key)
        .or_else(|| {
            listed
                .filter(|computed| (computed.old.hash, computed.new.hash) == (key.old, key.new))
                .cloned()
        })
        .unwrap_or_else(|| Arc::new(side::compute(old, new)));
    caches.put_diff(key, &computed);
    (key, computed)
}

/// One file's diff, with the sides' texts the client doesn't `have`.
pub(super) fn file_diff(
    repo: &Repository,
    caches: &Caches,
    resolved: Resolved,
    listed: Option<&Arc<Computed>>,
    have: &[ContentHash],
) -> Result<FileDiff, Fault> {
    let (old, new) = sides(repo, &resolved)?;
    let (key, computed) = computed(caches, (old.as_ref(), new.as_ref()), listed);
    let texts = [old.as_ref(), new.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|side| {
            let known = caches.put_text(side);
            let text = known.text.as_ref()?;
            (!have.contains(&side.hash)).then(|| SideText {
                hash: side.hash,
                text: text.to_string(),
            })
        })
        .collect();
    Ok(FileDiff {
        path: resolved.path,
        status: resolved.status,
        key,
        old: computed.old,
        new: computed.new,
        hunks: computed.hunks.clone(),
        lines: computed.lines,
        texts,
    })
}

/// One file's patch text, from its sides' whole texts.
pub(super) fn file_patch(
    repo: &Repository,
    resolved: &Resolved,
    budget: usize,
) -> Result<FilePatch, Fault> {
    let (old, new) = sides(repo, resolved)?;
    let text = |side: Option<&Side>| {
        side.map_or(Some(String::new()), |side| {
            side.text()
                .map(|text| String::from_utf8_lossy(text).into_owned())
        })
    };
    let (Some(before), Some(after)) = (text(old.as_ref()), text(new.as_ref())) else {
        // shortcut: binary and large files read as one line, as git's
        // "Binary files differ"; split them out if agents need their sizes.
        let mut cut = patch::file_patch(&resolved.path, &resolved.status, &[], ("", ""), budget);
        cut.text.push_str("Binary files differ\n");
        return Ok(cut);
    };
    let computed = side::compute(old.as_ref(), new.as_ref());
    Ok(patch::file_patch(
        &resolved.path,
        &resolved.status,
        &computed.hunks,
        (&before, &after),
        budget,
    ))
}

/// The text with content `hash`: from the cache, else the repository's
/// objects.
pub(super) fn text(
    repo: &Repository,
    caches: &Caches,
    hash: ContentHash,
) -> Result<Arc<Known>, Fault> {
    if let Some(known) = caches.text(hash) {
        return Ok(known);
    }
    let id = side::object_id(hash);
    if !repo.has_object(id) {
        return Err(ReviewFailure::TextGone { hash }.into());
    }
    // A text known by its content alone has no path for attributes.
    Ok(caches.put_text(&Reader::new(repo)?.blob(id, "text")?))
}

/// `known` as a read's answer.
pub(super) fn answer(
    known: &Known,
    outside: bool,
    resolved: Option<std::path::PathBuf>,
) -> TextAnswer {
    TextAnswer {
        hash: known.meta.hash.unwrap_or(ContentHash::from_bytes([0; 20])),
        text: known.text.as_ref().map(ToString::to_string),
        bytes: known.meta.bytes,
        lines: known.meta.lines,
        truncated: known.meta.truncated,
        outside,
        resolved,
    }
}

/// The hunks from text `old` to text `new`, both held: what relocates a
/// comment.
pub(super) fn line_map(caches: &Caches, old: ContentHash, new: ContentHash) -> Option<LineMap> {
    let key = DiffKey {
        old: Some(old),
        new: Some(new),
    };
    if let Some(computed) = caches.diff(key) {
        return Some(LineMap::from_hunks(&computed.hunks));
    }
    let (before, after) = (
        caches.text(old)?.text.clone()?,
        caches.text(new)?.text.clone()?,
    );
    Some(LineMap::from_hunks(&side::hunks(
        before.as_bytes(),
        after.as_bytes(),
    )))
}

/// The word diffs of hunks `range` of the diff `key`, of those with lines
/// on both sides inside the shown texts.
pub(super) fn words_of(
    repo: &Repository,
    caches: &Caches,
    key: DiffKey,
    range: Range<u32>,
) -> Result<Vec<HunkWords>, Fault> {
    let text = |hash: Option<ContentHash>| -> Result<Arc<str>, Fault> {
        Ok(match hash {
            Some(hash) => text(repo, caches, hash)?.text.clone().unwrap_or_default(),
            None => Arc::from(""),
        })
    };
    let (old, new) = (text(key.old)?, text(key.new)?);
    let hunks = match caches.diff(key) {
        Some(computed) => computed.hunks.clone(),
        None => side::hunks(old.as_bytes(), new.as_bytes()),
    };
    let (old_lines, new_lines): (Vec<&str>, Vec<&str>) = (
        old.split_inclusive('\n').collect(),
        new.split_inclusive('\n').collect(),
    );
    let mut found = Vec::new();
    for index in range {
        let Some(hunk) = hunks.get(usize::try_from(index).unwrap_or(usize::MAX)) else {
            break;
        };
        if let Some(words) = lock(&caches.words).get(&(key, index)) {
            found.push((*words).clone());
            continue;
        }
        let Some(words) = hunk_words(index, hunk, &old_lines, &new_lines) else {
            continue;
        };
        let bytes = 64 + 32 * (words.old.len() + words.new.len());
        lock(&caches.words).insert((key, index), Arc::new(words.clone()), bytes);
        found.push(words);
    }
    Ok(found)
}

/// One hunk's word diff (`latin_word_diff`), as byte ranges of its lines;
/// `None` for a pure insertion or removal, or one past the shown text.
fn hunk_words(index: u32, hunk: &HunkSpan, old: &[&str], new: &[&str]) -> Option<HunkWords> {
    let lines = |lines: &[&str], range: &Range<u32>| -> Option<String> {
        let range = usize::try_from(range.start).ok()?..usize::try_from(range.end).ok()?;
        Some(lines.get(range)?.concat())
    };
    if hunk.old.is_empty() || hunk.new.is_empty() {
        return None;
    }
    let (before, after) = (lines(old, &hunk.old)?, lines(new, &hunk.new)?);
    let input = InternedInput::new(before.as_str(), after.as_str());
    let (mut tokens, mut diff) = (InternedInput::default(), Diff::default());
    let whole = Hunk {
        before: 0..u32::try_from(input.before.len()).ok()?,
        after: 0..u32::try_from(input.after.len()).ok()?,
    };
    whole.latin_word_diff(&input, &mut tokens, &mut diff);
    Some(HunkWords {
        hunk: index,
        old: changed(&before, hunk.old.start, |word| diff.is_removed(word)),
        new: changed(&after, hunk.new.start, |word| diff.is_added(word)),
    })
}

/// The changed words of `text`'s lines, numbered from `first`, the word
/// tokens in order as `latin_word_diff` made them.
fn changed(text: &str, first: u32, is_changed: impl Fn(u32) -> bool) -> Vec<LineWords> {
    let mut token = 0;
    let mut lines = Vec::new();
    for (line, text) in (first..).zip(text.split_inclusive('\n')) {
        let mut ranges: Vec<Range<u32>> = Vec::new();
        let mut at = 0;
        for word in words(text) {
            let end = at + u32::try_from(word.len()).unwrap_or(u32::MAX);
            if is_changed(token) && !word.trim_end_matches(['\r', '\n']).is_empty() {
                match ranges.last_mut() {
                    Some(last) if last.end == at => last.end = end,
                    _ => ranges.push(at..end),
                }
            }
            (token, at) = (token + 1, end);
        }
        if !ranges.is_empty() {
            lines.push(LineWords { line, ranges });
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ensemblr_core::review::hunks::HunkSpan;
    use ensemblr_protocol::LineWords;

    use super::{Caches, computed, hunk_words, line_map};
    use crate::stats::side::{Side, blob_hash};

    fn side(text: &str) -> Side {
        let bytes = text.as_bytes().to_vec();
        Side {
            hash: blob_hash(&bytes).unwrap(),
            bytes: bytes.len() as u64,
            lines: crate::stats::side::count_lines(&bytes),
            body: crate::stats::side::Body::Text(bytes),
        }
    }

    #[test]
    fn large_binary_file_reads_are_not_truncated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.png");
        let bytes = 1024 * 1024 + 1;
        std::fs::write(&path, vec![0; bytes]).unwrap();
        let side = crate::stats::side::raw_file(&path).unwrap();
        let known = Caches::default().put_text(&side);
        let answer = super::answer(&known, false, None);

        assert!(known.meta.binary);
        assert!(answer.text.is_none());
        assert_eq!(answer.bytes, bytes as u64);
        assert!(!answer.truncated);
    }

    #[test]
    fn a_pair_of_contents_is_diffed_once_and_its_texts_map_lines() {
        let caches = Caches::default();
        let (old, new) = (side("a\nb\n"), side("x\na\nb\n"));

        let (key, first) = computed(&caches, (Some(&old), Some(&new)), None);
        let (again, second) = computed(&caches, (Some(&old), Some(&new)), None);

        assert_eq!(key, again);
        assert!(Arc::ptr_eq(&first, &second), "the second is the cache's");
        assert_eq!(
            line_map(&caches, old.hash, new.hash).unwrap().map(1),
            ensemblr_core::review::hunks::Mapped::Line(2)
        );
        caches.put_text(&old);
        assert!(caches.text(old.hash).is_some());
    }

    #[test]
    fn a_hunks_words_are_byte_ranges_of_its_changed_lines() {
        let old = ["let a = 1;\n"];
        let new = ["let b = 1;\n", "more\n"];
        let hunk = HunkSpan {
            old: 0..1,
            new: 0..2,
        };

        let words = hunk_words(4, &hunk, &old, &new).unwrap();

        let spans = |lines: &[LineWords]| -> Vec<(u32, Vec<(u32, u32)>)> {
            lines
                .iter()
                .map(|words| {
                    let ranges = words.ranges.iter().map(|range| (range.start, range.end));
                    (words.line, ranges.collect())
                })
                .collect()
        };
        assert_eq!(words.hunk, 4);
        assert_eq!(spans(&words.old), [(0, vec![(4, 5)])]);
        assert_eq!(spans(&words.new), [(0, vec![(4, 5)]), (1, vec![(0, 4)])]);
        let insertion = HunkSpan {
            old: 1..1,
            new: 1..2,
        };
        assert_eq!(hunk_words(0, &insertion, &old, &new), None);
    }
}
