//! The walk and the ranking behind "@": which files a Task reaches match
//! what the user typed, best first.
//!
//! The walk goes breadth first through each place in turn, so what is near
//! the top of the Scratch comes before what is deep in the home directory,
//! and stops at a budget of entries and time. It skips hidden entries,
//! symbolic links, what a `.gitignore` on the way ignores, and whatever
//! the Task's level doesn't show.
//!
//! The daemon runs outside the sandbox, and the Scratch and the Folders are
//! the sandbox's to write, so the walk never follows a link there: each
//! directory is opened from its root without following one on the way,
//! where the kernel can (Linux 5.6 and later), and must be the directory
//! its parent listed, and a `.gitignore` is read through its directory,
//! never through a link, never from a FIFO, and only its first 64 KiB.

use std::cmp::Reverse;
use std::collections::{HashSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::Read;
use std::ops::ControlFlow;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use concierge_protocol::{FileMatch, Place};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use rustix::fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags};
use rustix::io::Errno;

/// Directories never worth walking into, ignored or not: they hold
/// thousands of files nobody mentions.
const SKIPPED: [&str; 3] = ["node_modules", "__pycache__", "target"];

/// How deep a walk for an empty query goes: what is at the top of each
/// place and one level down.
const SHALLOW: usize = 2;

/// How deep any walk goes.
const DEEP: usize = 16;

/// The name of the files whose patterns the walk leaves out.
const GITIGNORE: &str = ".gitignore";

/// How much of a `.gitignore` the walk reads; the rest is ignored. One the
/// sandbox wrote could otherwise be as large as the disk.
const GITIGNORE_BYTES: u64 = 64 * 1024;

/// How the walk opens a directory: never through a link.
const DIRECTORY_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// When a walk stops.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Budget {
    /// The most directory entries it looks at.
    pub(crate) entries: usize,
    /// The longest it takes.
    pub(crate) time: Duration,
}

/// A place the Task reaches, as the walk starts from it.
#[derive(Debug, Clone)]
pub(crate) struct Root {
    pub(crate) place: Place,
    /// Its path without links.
    pub(crate) path: PathBuf,
}

/// What one search looks through.
pub(crate) struct Search<'a> {
    /// The places, in the order they are walked.
    pub(crate) roots: Vec<Root>,
    /// The Task's Outputs, without links.
    pub(crate) outputs: Vec<PathBuf>,
    /// Where the Task's `claude` runs, without links.
    pub(crate) working_directory: PathBuf,
    /// Whether the Task's level shows a path.
    pub(crate) shows: &'a dyn Fn(&Path) -> bool,
    pub(crate) budget: Budget,
}

/// A file the search found.
#[derive(Debug, Clone)]
struct Candidate {
    path: PathBuf,
    place: Place,
    shown: String,
    depth: usize,
    /// Which root it came from, for the order of an empty query.
    root: usize,
    modified: Option<SystemTime>,
}

/// The files that match `query`, at most `limit` of them, best first.
///
/// An empty query lists the Task's Outputs, newest first, then what is
/// near the top of each place. Otherwise each file whose path holds the
/// query's characters in order matches; matches in the file name come
/// first, then tighter matches, then shorter paths.
pub(crate) fn find(search: &Search<'_>, query: &str, limit: usize) -> Vec<FileMatch> {
    let query: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    let mut found = outputs(search);
    let depth = if query.is_empty() { SHALLOW } else { DEEP };
    let seen: HashSet<PathBuf> = found.iter().map(|output| output.path.clone()).collect();
    found.extend(walk(search, depth, seen));
    let ranked: Vec<Candidate> = if query.is_empty() {
        let (mut outputs, mut rest): (Vec<_>, Vec<_>) = found
            .into_iter()
            .partition(|candidate| candidate.place == Place::Output);
        outputs.sort_by_key(|output| Reverse(output.modified));
        rest.sort_by(|a, b| (a.depth, a.root, &a.shown).cmp(&(b.depth, b.root, &b.shown)));
        outputs.into_iter().chain(rest).collect()
    } else {
        let mut scored: Vec<(Score, Candidate)> = found
            .into_iter()
            .filter_map(|candidate| Some((score(&query, &candidate.shown)?, candidate)))
            .collect();
        scored.sort_by(|(a, first), (b, second)| {
            b.cmp(a)
                .then(first.shown.len().cmp(&second.shown.len()))
                .then(first.shown.cmp(&second.shown))
        });
        scored.into_iter().map(|(_, candidate)| candidate).collect()
    };
    ranked
        .into_iter()
        .take(limit)
        .map(|candidate| FileMatch {
            mention: mention(&candidate.path, &search.working_directory),
            path: candidate.path,
            place: candidate.place,
            shown: candidate.shown,
        })
        .collect()
}

/// The Outputs still there and shown, as candidates.
fn outputs(search: &Search<'_>) -> Vec<Candidate> {
    search
        .outputs
        .iter()
        .filter(|path| (search.shows)(path))
        .filter_map(|path| {
            let metadata = fs::symlink_metadata(path).ok()?;
            metadata.is_file().then(|| Candidate {
                shown: shown_from_roots(path, &search.roots),
                path: path.clone(),
                place: Place::Output,
                depth: 0,
                root: 0,
                modified: metadata.modified().ok(),
            })
        })
        .collect()
}

/// `path` relative to the first root it is in, or whole.
fn shown_from_roots(path: &Path, roots: &[Root]) -> String {
    roots
        .iter()
        .find_map(|root| path.strip_prefix(&root.path).ok())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// The `.gitignore` files above a directory, the nearest first.
struct Ignores {
    ignore: Gitignore,
    parent: Option<Arc<Ignores>>,
}

/// Whether the `.gitignore` files in `chain` ignore `path`. The nearest
/// one that says anything decides.
fn ignored(chain: Option<&Arc<Ignores>>, path: &Path, is_dir: bool) -> bool {
    let mut next = chain;
    while let Some(ignores) = next {
        let matched = ignores.ignore.matched(path, is_dir);
        if matched.is_ignore() {
            return true;
        }
        if matched.is_whitelist() {
            return false;
        }
        next = ignores.parent.as_ref();
    }
    false
}

/// `chain` with the `.gitignore` of `directory`, open as `handle`, in
/// front, if it has one.
fn with_gitignore(
    handle: &File,
    directory: &Path,
    chain: Option<Arc<Ignores>>,
) -> Option<Arc<Ignores>> {
    let Some(text) = read_gitignore(handle) else {
        return chain;
    };
    let file = directory.join(GITIGNORE);
    let mut builder = GitignoreBuilder::new(directory);
    for line in text.lines() {
        if let Err(error) = builder.add_line(Some(file.clone()), line) {
            tracing::debug!(%error, file = %file.display(), "skipping part of a .gitignore");
        }
    }
    match builder.build() {
        Ok(ignore) => Some(Arc::new(Ignores {
            ignore,
            parent: chain,
        })),
        Err(error) => {
            tracing::debug!(%error, file = %file.display(), "skipping a .gitignore");
            chain
        }
    }
}

/// The `.gitignore` in the directory open as `handle`, up to its last
/// whole line in the first [`GITIGNORE_BYTES`]. `None` when there is none,
/// or it is a link, a FIFO or anything else that isn't a file.
fn read_gitignore(handle: &File) -> Option<String> {
    let flags =
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC;
    let file = File::from(rustix::fs::openat(handle, GITIGNORE, flags, Mode::empty()).ok()?);
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(GITIGNORE_BYTES).read_to_end(&mut bytes).ok()?;
    if u64::try_from(bytes.len()).is_ok_and(|length| length >= GITIGNORE_BYTES) {
        let whole = bytes
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |end| end + 1);
        bytes.truncate(whole);
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Which directory a path named when its parent was listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    device: u64,
    inode: u64,
}

impl Identity {
    fn of(handle: &File) -> Option<Self> {
        let metadata = handle.metadata().ok()?;
        Some(Self {
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }
}

/// Opens the directory `name` in `parent` without following a link.
fn open_in(parent: &File, name: &OsStr) -> Option<File> {
    rustix::fs::openat(parent, name, DIRECTORY_FLAGS, Mode::empty())
        .ok()
        .map(File::from)
}

/// Opens the directory `pending` names from the root of `origin`, without
/// following a link on the way or at its end, if it is still the one its
/// parent listed: a sandbox that swapped it, or a directory on its way, for
/// a link, or it for another directory, gets nothing listed.
fn open_pending(origin: Origin<'_>, pending: &Pending) -> Option<File> {
    let relative = pending.path.strip_prefix(&origin.root.path).ok()?;
    let relative = if relative.as_os_str().is_empty() {
        Path::new(".")
    } else {
        relative
    };
    let handle: OwnedFd = match platform::open_beneath(origin.handle, relative, DIRECTORY_FLAGS) {
        Ok(handle) => handle,
        // A kernel that can't resolve without links: only the last name is
        // opened without following one, and the check below does the rest.
        Err(Errno::NOSYS) => {
            rustix::fs::openat(CWD, &pending.path, DIRECTORY_FLAGS, Mode::empty()).ok()?
        }
        Err(_) => return None,
    };
    let handle = File::from(handle);
    match pending.identity {
        Some(listed) if Identity::of(&handle) != Some(listed) => {
            tracing::debug!(
                directory = %pending.path.display(),
                "a directory changed while the search for files walked it"
            );
            None
        }
        _ => Some(handle),
    }
}

/// Walks each root breadth first, down to `max_depth`, until the budget
/// runs out. Files in `seen` are left out, and so is each later file at a
/// path already found.
fn walk(search: &Search<'_>, max_depth: usize, seen: HashSet<PathBuf>) -> Vec<Candidate> {
    let mut walk = Walk {
        search,
        max_depth,
        deadline: Instant::now() + search.budget.time,
        visited: 0,
        seen,
        found: Vec::new(),
    };
    for (index, root) in search.roots.iter().enumerate() {
        if !(search.shows)(&root.path) {
            continue;
        }
        let Ok(handle) = rustix::fs::openat(CWD, &root.path, DIRECTORY_FLAGS, Mode::empty()) else {
            continue;
        };
        let handle = File::from(handle);
        let origin = Origin {
            index,
            root,
            handle: &handle,
        };
        if walk.root(origin).is_break() {
            break;
        }
    }
    walk.found
}

/// The root a walk is in, where it comes in the search's order, and the
/// root open, for what is under it to be opened from.
#[derive(Clone, Copy)]
struct Origin<'a> {
    index: usize,
    root: &'a Root,
    handle: &'a File,
}

/// A directory waiting to be read, the `.gitignore` files above it, and
/// which directory its parent listed at its path (`None` for a root).
struct Pending {
    path: PathBuf,
    depth: usize,
    chain: Option<Arc<Ignores>>,
    identity: Option<Identity>,
}

/// One walk's progress.
struct Walk<'a> {
    search: &'a Search<'a>,
    max_depth: usize,
    deadline: Instant,
    /// The directory entries looked at so far, against the budget.
    visited: usize,
    seen: HashSet<PathBuf>,
    found: Vec<Candidate>,
}

impl Walk<'_> {
    /// Walks one root, breadth first. `Break` once the budget is spent,
    /// which ends the whole walk.
    fn root(&mut self, origin: Origin<'_>) -> ControlFlow<()> {
        let mut queue = VecDeque::new();
        queue.push_back(Pending {
            path: origin.root.path.clone(),
            depth: 0,
            chain: None,
            identity: None,
        });
        while let Some(directory) = queue.pop_front() {
            if self.visited >= self.search.budget.entries || Instant::now() >= self.deadline {
                tracing::debug!(
                    visited = self.visited,
                    "the search for files ran out of budget"
                );
                return ControlFlow::Break(());
            }
            self.directory(origin, directory, &mut queue);
        }
        ControlFlow::Continue(())
    }

    /// Looks at the entries of `directory` in name order, no more than the
    /// budget has left, queueing the directories worth entering.
    fn directory(&mut self, origin: Origin<'_>, directory: Pending, queue: &mut VecDeque<Pending>) {
        let Some(handle) = open_pending(origin, &directory) else {
            return;
        };
        let Ok(listing) = Dir::read_from(&handle) else {
            return;
        };
        let chain = with_gitignore(&handle, &directory.path, directory.chain);
        let left = self.search.budget.entries.saturating_sub(self.visited);
        let mut entries: Vec<(OsString, FileType)> = listing
            .map_while(Result::ok)
            .filter(|entry| !matches!(entry.file_name().to_bytes(), b"." | b".."))
            .take(left)
            .map(|entry| {
                let name = OsStr::from_bytes(entry.file_name().to_bytes()).to_owned();
                (name, entry.file_type())
            })
            .collect();
        entries.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        for (name, kind) in entries {
            self.visited += 1;
            let here = Pending {
                path: directory.path.join(&name),
                depth: directory.depth,
                chain: chain.clone(),
                identity: None,
            };
            self.entry(origin, &handle, &name, kind, here, queue);
        }
    }

    /// Queues the entry `name` of `parent` if it is a directory to enter,
    /// or keeps it if it is a file to show. `here` is its path with its
    /// parent's depth and ignores.
    fn entry(
        &mut self,
        origin: Origin<'_>,
        parent: &File,
        name: &OsStr,
        kind: FileType,
        here: Pending,
        queue: &mut VecDeque<Pending>,
    ) {
        let Some(text) = name.to_str() else {
            return;
        };
        if text.starts_with('.') {
            return;
        }
        // Not every file system says what an entry is while listing it.
        let kind = if kind == FileType::Unknown {
            match rustix::fs::statat(parent, name, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(stat) => FileType::from_raw_mode(stat.st_mode),
                Err(_) => return,
            }
        } else {
            kind
        };
        match kind {
            FileType::Directory if self.enters(text, &here) => {
                if let Some(identity) = open_in(parent, name).and_then(|dir| Identity::of(&dir)) {
                    queue.push_back(Pending {
                        depth: here.depth + 1,
                        identity: Some(identity),
                        ..here
                    });
                }
            }
            FileType::RegularFile if self.shows_file(&here) => self.keep(origin, here),
            // Directories not worth entering, files not shown, links,
            // FIFOs, sockets and devices.
            _ => {}
        }
    }

    /// Whether the directory `name` at `here` is walked into.
    fn enters(&self, name: &str, here: &Pending) -> bool {
        here.depth + 1 < self.max_depth
            && !SKIPPED.contains(&name)
            && !self.search.roots.iter().any(|root| root.path == here.path)
            && !ignored(here.chain.as_ref(), &here.path, true)
            && (self.search.shows)(&here.path)
    }

    /// Whether the file at `here` is new and shown.
    fn shows_file(&mut self, here: &Pending) -> bool {
        !ignored(here.chain.as_ref(), &here.path, false)
            && (self.search.shows)(&here.path)
            && self.seen.insert(here.path.clone())
    }

    /// Adds the file at `here` to what was found.
    fn keep(&mut self, origin: Origin<'_>, here: Pending) {
        let shown = here
            .path
            .strip_prefix(&origin.root.path)
            .unwrap_or(&here.path)
            .to_string_lossy()
            .into_owned();
        self.found.push(Candidate {
            path: here.path,
            place: origin.root.place,
            shown,
            depth: here.depth,
            root: origin.index,
            modified: None,
        });
    }
}

/// How well a path matches: whether the query is in the file name, then
/// how tightly. Higher is better.
type Score = (bool, i64);

/// How well `query`, lowercase, matches `shown`, or `None` when the
/// query's characters aren't all in it in order.
fn score(query: &[char], shown: &str) -> Option<Score> {
    let name = shown.rsplit('/').next().unwrap_or(shown);
    if let Some(points) = subsequence(query, name) {
        let lower = name.to_lowercase();
        let typed: String = query.iter().collect();
        let prefix = if lower.starts_with(&typed) { 50 } else { 0 };
        return Some((true, points + prefix));
    }
    subsequence(query, shown).map(|points| (false, points))
}

/// Points for finding `query`'s characters in `text` in order, taking
/// each at the first place it fits: one per character, more for one that
/// follows the last match directly or starts a word. `None` when not all
/// are there.
fn subsequence(query: &[char], text: &str) -> Option<i64> {
    let mut points = 0_i64;
    let mut wanted = query.iter().peekable();
    let mut previous: Option<char> = None;
    let mut matched_previous = false;
    for character in text.chars() {
        let Some(&&next) = wanted.peek() else {
            break;
        };
        let matches = character.to_lowercase().eq(std::iter::once(next));
        if matches {
            points += 1;
            if matched_previous {
                points += 4;
            }
            if starts_word(previous, character) {
                points += 6;
            }
            wanted.next();
        }
        matched_previous = matches;
        previous = Some(character);
    }
    wanted.peek().is_none().then_some(points)
}

/// Whether `character` starts a word after `previous`: at the start, after
/// a separator, or an upper-case letter after a lower-case one.
fn starts_word(previous: Option<char>, character: char) -> bool {
    match previous {
        None => true,
        Some(previous) => {
            matches!(previous, '/' | '_' | '-' | '.' | ' ')
                || (previous.is_lowercase() && character.is_uppercase())
        }
    }
}

/// The text the UI inserts after "@" for `path`: relative to the working
/// directory when inside it, absolute otherwise, in double quotes when it
/// has whitespace.
pub(crate) fn mention(path: &Path, working_directory: &Path) -> String {
    let text = path
        .strip_prefix(working_directory)
        .ok()
        .filter(|relative| !relative.as_os_str().is_empty())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned();
    if text.chars().any(char::is_whitespace) {
        format!("\"{text}\"")
    } else {
        text
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs::File;
    use std::os::fd::OwnedFd;
    use std::path::Path;

    use rustix::fs::{Mode, OFlags, ResolveFlags};
    use rustix::io::Errno;

    /// Opens `relative` in the directory open as `root` with `flags`,
    /// following no link on the way or at its end and never leaving
    /// `root`. `ENOSYS` on a kernel older than 5.6.
    pub(super) fn open_beneath(
        root: &File,
        relative: &Path,
        flags: OFlags,
    ) -> Result<OwnedFd, Errno> {
        let resolve =
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS;
        rustix::fs::openat2(root, relative, flags, Mode::empty(), resolve)
    }
}

#[cfg(not(target_os = "linux"))]
mod platform {
    use std::fs::File;
    use std::os::fd::OwnedFd;
    use std::path::Path;

    use rustix::fs::OFlags;
    use rustix::io::Errno;

    /// Only Linux resolves a path without links in one call: `ENOSYS`.
    pub(super) fn open_beneath(
        _root: &File,
        _relative: &Path,
        _flags: OFlags,
    ) -> Result<OwnedFd, Errno> {
        Err(Errno::NOSYS)
    }
}

#[cfg(test)]
mod tests;
