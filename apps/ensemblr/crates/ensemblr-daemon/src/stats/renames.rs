//! Renames among a Workspace's changes: a deleted file and an arrived one
//! (added or untracked) paired into one, identical content first, then by
//! git's 50% similarity through gix's rename tracker. The final similarity
//! pass considers at most 10,000 candidates; beyond that budget unmatched
//! files remain separate additions and deletions.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::convert::Infallible;
use std::ops::ControlFlow;
use std::sync::Arc;

use ensemblr_core::review::{ContentHash, Lines};
use ensemblr_protocol::FileStatus;
use gix::ObjectId;
use gix::bstr::{BStr, ByteSlice};
use gix::diff::Rewrites;
use gix::diff::rewrites::Tracker;
use gix::diff::rewrites::tracker::{Change, ChangeKind};
use gix::diff::tree::visit::Relation;
use gix::objs::tree::{EntryKind, EntryMode};

use super::side::{self, Computed};
use super::{Entry, Worktree};

/// How alike two files that alone share a name must be to pair before every
/// file is compared with every other: git's `diffcore-rename` does the same.
const SAME_NAME: f32 = 0.75;

/// Gix squares this limit, bounding the final similarity pass to 10,000
/// comparisons without restricting identical or unique same-name pairs.
const SIMILARITY_LIMIT: usize = 100;

/// One rename, kept under the path the file arrived at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rename {
    /// The path the file left.
    pub(super) from: String,
    /// The diff of the file that left against the one that arrived.
    pub(super) computed: Arc<Computed>,
}

/// A side of a possible rename, as the tracker takes it.
#[derive(Debug, Clone)]
struct Half {
    id: ObjectId,
    kind: ChangeKind,
}

impl Change for Half {
    /// Returns the file's blob id.
    fn id(&self) -> &gix::oid {
        &self.id
    }

    /// Returns none: files are paired one by one, not by directory.
    fn relation(&self) -> Option<Relation> {
        None
    }

    /// Returns whether the file left or arrived.
    fn kind(&self) -> ChangeKind {
        self.kind
    }

    /// Returns a plain file's mode: only regular text files get here.
    fn entry_mode(&self) -> EntryMode {
        EntryKind::Blob.into()
    }

    /// Returns [`Change::id`] and [`Change::entry_mode`] together.
    fn id_and_entry_mode(&self) -> (&gix::oid, EntryMode) {
        (&self.id, self.entry_mode())
    }
}

/// Returns whether `status` is a file that left or arrived, so that it can
/// be half of a rename.
pub(super) const fn may_pair(status: &FileStatus) -> bool {
    matches!(
        status,
        FileStatus::Deleted | FileStatus::Added | FileStatus::Untracked
    )
}

/// The renames among `files`, by the path each arrived at. A similarity
/// pair in `before` whose two files still hold what they held is kept, so
/// it isn't diffed again.
///
/// Fails when a side can't be read.
pub(super) fn pair(
    worktree: &mut Worktree<'_>,
    files: &BTreeMap<String, Entry>,
    before: &BTreeMap<String, Rename>,
) -> gix::Result<BTreeMap<String, Rename>> {
    let mut renames = identical(files);
    let claimed = carry(files, before, &mut renames);
    let (mut left, mut arrived) = unpaired(files, &claimed, &renames);
    let mut pairs = Vec::new();
    for (one, other) in same_name(&left, &arrived) {
        pairs.extend(similar(worktree, &[one], &[other], SAME_NAME)?);
    }
    left.retain(|(path, _)| !pairs.iter().any(|(from, _)| from == path));
    arrived.retain(|(path, _)| !pairs.iter().any(|(_, to)| to == path));
    let any = Rewrites::default().percentage.unwrap_or(SAME_NAME);
    pairs.extend(similar(worktree, &left, &arrived, any)?);
    for (from, to) in pairs {
        let old = files.get(&from).and_then(|entry| entry.old);
        let old = old
            .map(|hash| worktree.reader.blob(side::object_id(hash), &from))
            .transpose()?;
        let new = worktree.reader.worktree(&to)?;
        let computed = Arc::new(side::compute(old.as_ref(), new.as_ref()));
        renames.insert(to, Rename { from, computed });
    }
    Ok(renames)
}

/// Adds to `renames` each similarity pair of `before` whose two files in
/// `files` still hold what they held, and returns the paths every pair in
/// `renames` left.
fn carry(
    files: &BTreeMap<String, Entry>,
    before: &BTreeMap<String, Rename>,
    renames: &mut BTreeMap<String, Rename>,
) -> BTreeSet<String> {
    let mut claimed: BTreeSet<String> = renames.values().map(|pair| pair.from.clone()).collect();
    for (to, rename) in before {
        let hashes = (rename.computed.old.hash, rename.computed.new.hash);
        let holds = hashes.0 != hashes.1
            && !renames.contains_key(to)
            && !claimed.contains(rename.from.as_str())
            && files
                .get(&rename.from)
                .is_some_and(|left| left.status == FileStatus::Deleted && left.old == hashes.0)
            && files.get(to).is_some_and(|arrived| {
                arrived.status != FileStatus::Deleted
                    && may_pair(&arrived.status)
                    && arrived.new == hashes.1
            });
        if holds {
            claimed.insert(rename.from.clone());
            renames.insert(to.clone(), rename.clone());
        }
    }
    claimed
}

/// Returns the files of `files` still open to pairing, each with its content:
/// those deleted whose path isn't `claimed`, and those that arrived with no
/// pair in `renames`. A file with no line counts is in neither.
fn unpaired<'a>(
    files: &'a BTreeMap<String, Entry>,
    claimed: &BTreeSet<String>,
    renames: &BTreeMap<String, Rename>,
) -> (Vec<File<'a>>, Vec<File<'a>>) {
    let mut left = Vec::new();
    let mut arrived = Vec::new();
    for (path, entry) in files {
        if entry.computed.lines.is_none() {
            continue;
        }
        match entry.status {
            FileStatus::Deleted if !claimed.contains(path.as_str()) => {
                left.extend(entry.old.map(|hash| (path.as_str(), hash)));
            }
            FileStatus::Added | FileStatus::Untracked if !renames.contains_key(path) => {
                arrived.extend(entry.new.map(|hash| (path.as_str(), hash)));
            }
            _ => {}
        }
    }
    (left, arrived)
}

/// Pairs each arrived file with a deleted one of the same content.
fn identical(files: &BTreeMap<String, Entry>) -> BTreeMap<String, Rename> {
    let mut deleted: HashMap<ContentHash, VecDeque<&str>> = HashMap::new();
    for (path, entry) in files {
        if let (FileStatus::Deleted, Some(old)) = (&entry.status, entry.old) {
            deleted.entry(old).or_default().push_back(path);
        }
    }
    files
        .iter()
        .filter(|(_, entry)| entry.status != FileStatus::Deleted && may_pair(&entry.status))
        .filter_map(|(to, entry)| {
            let from = deleted.get_mut(&entry.new?)?.pop_front()?.to_owned();
            let mut computed = (*entry.computed).clone();
            computed.old = computed.new;
            computed.hunks.clear();
            computed.lines = computed.lines.map(|_| Lines::default());
            let computed = Arc::new(computed);
            Some((to.clone(), Rename { from, computed }))
        })
        .collect()
}

/// A file that left or arrived: its path, and its content.
type File<'a> = (&'a str, ContentHash);

/// Returns the files of `left` and `arrived` whose file name no other file
/// of their side has.
fn same_name<'a>(left: &[File<'a>], arrived: &[File<'a>]) -> Vec<(File<'a>, File<'a>)> {
    let unique = |files: &[File<'a>]| {
        let mut names = BTreeMap::new();
        for &(path, hash) in files {
            let name = path.rsplit('/').next().unwrap_or(path);
            names
                .entry(name)
                .and_modify(|only| *only = None)
                .or_insert(Some((path, hash)));
        }
        names
    };
    let arrived = unique(arrived);
    unique(left)
        .into_iter()
        .filter_map(|(name, one)| Some((one?, (*arrived.get(name)?)?)))
        .collect()
}

/// Returns the `(from, to)` pairs among `left`, read from the object
/// database, and `arrived`, read from the worktree, that are at least half
/// `percentage` alike, each file used once.
///
/// Fails when a side can't be read.
fn similar(
    worktree: &mut Worktree<'_>,
    left: &[File<'_>],
    arrived: &[File<'_>],
    percentage: f32,
) -> gix::Result<Vec<(String, String)>> {
    if left.is_empty() || arrived.is_empty() {
        return Ok(Vec::new());
    }
    let reader = &mut worktree.reader;
    let mut tracker = Tracker::new(Rewrites {
        percentage: Some(percentage),
        limit: SIMILARITY_LIMIT,
        ..Rewrites::default()
    });
    let halves = left
        .iter()
        .map(|file| (file, ChangeKind::Deletion))
        .chain(arrived.iter().map(|file| (file, ChangeKind::Addition)));
    for (&(path, hash), kind) in halves {
        let id = side::object_id(hash);
        tracker.try_push_change(Half { id, kind }, path.into());
    }
    let mut pairs = Vec::new();
    let text = |path: &BStr| path.to_str_lossy().into_owned();
    tracker
        .emit(
            |destination, source| {
                if let Some(source) = source {
                    pairs.push((text(source.location), text(destination.location)));
                }
                ControlFlow::Continue(())
            },
            reader.similarity_cache(),
            &worktree.repo.objects,
            |_| Ok::<_, Infallible>(()),
        )
        .map_err(gix::Error::from_error)?;
    reader
        .similarity_cache()
        .clear_resource_cache_keep_allocation();
    Ok(pairs)
}
