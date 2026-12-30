//! Finding a Project's files on this Machine: `CLAUDE.md` and the conflict
//! copies in its directory, and everything in its Memory folder (ADR 0075).
//!
//! A listing says what it found, and whether that is everything. One that
//! couldn't read a directory, stopped at its cap, or found nothing because
//! the folder isn't there says nothing about a file it didn't find: that
//! file may be there all the same, so it mustn't be taken for a removal.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use concierge_core::{Instructions, MEMORY_INDEX, Project};
use concierge_event::{BlobHash, ProjectFile, ProjectFileRoot};
use concierge_store::KnownHash;

use crate::registry::Shared;
use crate::sync::files::disk::{self, Stamp};
use crate::sync::files::merge;

/// The most files of a Project's Memory a pass reads.
const MAX_MEMORY_FILES: usize = 2_000;

/// A file of a Project: which of the two places it is in, and where
/// relative to it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Key {
    pub(super) memory: bool,
    pub(super) path: PathBuf,
}

impl Key {
    pub(super) fn directory(name: &str) -> Self {
        Self {
            memory: false,
            path: PathBuf::from(name),
        }
    }

    pub(super) fn root(&self) -> ProjectFileRoot {
        if self.memory {
            ProjectFileRoot::Memory
        } else {
            ProjectFileRoot::Directory
        }
    }

    pub(super) fn file(&self) -> ProjectFile {
        ProjectFile {
            root: self.root(),
            path: self.path.clone(),
        }
    }

    pub(super) fn of(file: &ProjectFile) -> Self {
        Self {
            memory: file.root == ProjectFileRoot::Memory,
            path: file.path.clone(),
        }
    }

    /// Whether this is the index of the Memory.
    pub(super) fn is_memory_index(&self) -> bool {
        self.memory && self.path == Path::new(MEMORY_INDEX)
    }

    /// The key as the bases are keyed.
    pub(super) fn text(&self) -> String {
        format!(
            "{}:{}",
            if self.memory { 'm' } else { 'd' },
            self.path.display()
        )
    }
}

/// Where a Project's files are on this Machine.
#[derive(Debug, Clone)]
pub(super) struct Places {
    pub(super) directory: PathBuf,
    pub(super) memory: PathBuf,
}

impl Places {
    pub(super) fn of(shared: &Shared, project: &Project) -> Self {
        let directory = shared.layout.project_directory(project);
        let memory = shared.layout.memory_directory(project.id());
        Self { directory, memory }
    }

    pub(super) fn root(&self, key: &Key) -> &Path {
        if key.memory {
            &self.memory
        } else {
            &self.directory
        }
    }

    pub(super) fn path(&self, key: &Key) -> PathBuf {
        self.root(key).join(&key.path)
    }
}

/// A file of the Project as this Machine has it.
#[derive(Debug, Clone)]
pub(super) struct Found {
    pub(super) stamp: Stamp,
    pub(super) hash: BlobHash,
    pub(super) cached: Option<KnownHash>,
}

/// A regular file of a Project's directory or Memory, as found.
struct Entry {
    /// Where it is relative to the place it is in.
    relative: PathBuf,
    /// Where it is.
    path: PathBuf,
    metadata: fs::Metadata,
}

/// What a read of one place found.
#[derive(Default)]
struct Listed {
    entries: Vec<Entry>,
    /// Whether every file the Project could have there is in `entries`, as
    /// far as the place could be read: a directory that couldn't be read, an
    /// entry that couldn't be asked about and a place with more files than a
    /// pass reads each make it `false`.
    whole: bool,
    /// Whether a directory of the place isn't there. That says nothing of
    /// what was in it: the folder may be on a volume that isn't mounted.
    missing: bool,
    /// The temporary files a pass left behind.
    leftovers: Vec<PathBuf>,
}

impl Listed {
    fn start() -> Self {
        Self {
            whole: true,
            ..Self::default()
        }
    }

    /// Notes that the directory at `path` couldn't be read.
    fn unreadable(&mut self, path: &Path, error: &std::io::Error) {
        if error.kind() == ErrorKind::NotFound {
            self.missing = true;
        } else {
            self.whole = false;
            tracing::warn!(path = %path.display(), %error, "couldn't read a Project's directory to sync it");
        }
    }

    /// Whether a file that isn't in `entries` can be said not to be there.
    fn is_conclusive(&self) -> bool {
        self.whole && !self.missing
    }
}

/// Whether `name`, at the top of a Project's directory, is a file of the
/// Project: its Instructions or a Conflict copy of them.
fn is_instructions(name: &Path) -> bool {
    name == Path::new(Instructions::FILE_NAME)
        || merge::is_conflict_copy(ProjectFileRoot::Directory, name)
}

/// The regular files at the top of `directory`, links left out, whose names
/// are UTF-8.
fn top_files(directory: &Path) -> Listed {
    let mut listed = Listed::start();
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            listed.unreadable(directory, &error);
            return listed;
        }
    };
    for entry in entries {
        let Ok(entry) = entry else {
            listed.whole = false;
            continue;
        };
        let name = entry.file_name();
        let Some(text) = name.to_str() else {
            continue;
        };
        if disk::is_leftover(text) {
            listed.leftovers.push(entry.path());
            continue;
        }
        let relative = PathBuf::from(&name);
        match fs::symlink_metadata(entry.path()) {
            Ok(metadata) if metadata.is_file() => listed.entries.push(Entry {
                relative,
                path: entry.path(),
                metadata,
            }),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            // Only a file that could be the Project's is missed.
            Err(_) => listed.whole &= !is_instructions(&relative),
        }
    }
    listed
}

/// The regular files anywhere under `memory`, links left out, whose paths
/// are UTF-8: at most [`MAX_MEMORY_FILES`] are read. A file a pass is
/// writing isn't one.
fn memory_files(memory: &Path) -> Listed {
    let mut listed = Listed::start();
    // A link in the Memory's place, which a Task could leave, says nothing
    // about the Memory and is never looked through (ADR 0090).
    if fs::symlink_metadata(memory).is_ok_and(|metadata| !metadata.is_dir()) {
        listed.whole = false;
        return listed;
    }
    let mut directories = vec![memory.to_owned()];
    while let Some(directory) = directories.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) => {
                listed.unreadable(&directory, &error);
                continue;
            }
        };
        for entry in entries {
            let Ok(entry) = entry else {
                listed.whole = false;
                continue;
            };
            let path = entry.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Err(_) => {
                    listed.whole = false;
                    continue;
                }
            };
            if metadata.is_dir() {
                directories.push(path);
                continue;
            }
            let Ok(relative) = path.strip_prefix(memory).map(Path::to_owned) else {
                continue;
            };
            if disk::is_leftover(&entry.file_name().to_string_lossy()) {
                listed.leftovers.push(path);
                continue;
            }
            if !metadata.is_file() || relative.to_str().is_none() {
                continue;
            }
            if listed.entries.len() >= MAX_MEMORY_FILES {
                tracing::info!(directory = %memory.display(), "a Project's Memory holds too many files to sync them all");
                listed.whole = false;
                return listed;
            }
            listed.entries.push(Entry {
                relative,
                path,
                metadata,
            });
        }
    }
    listed
}

/// What a read of a Project's two places found, before any file is hashed.
pub(super) struct Listing {
    places: Places,
    directory: Listed,
    memory: Listed,
}

/// Lists the files of the Project at `places`, and sweeps the temporary
/// files an earlier pass left. Reads no file. Blocks.
pub(super) fn list(places: &Places) -> Listing {
    let mut directory = top_files(&places.directory);
    directory
        .entries
        .retain(|entry| is_instructions(&entry.relative));
    let memory = memory_files(&places.memory);
    disk::sweep(&directory.leftovers);
    disk::sweep(&memory.leftovers);
    Listing {
        places: places.clone(),
        directory,
        memory,
    }
}

impl Listing {
    /// How each file looks: what tells it from the same file read earlier.
    pub(super) fn stamps(&self) -> BTreeMap<Key, Stamp> {
        self.files()
            .map(|(key, entry)| (key, Stamp::of(&entry.metadata)))
            .collect()
    }

    /// Whether what the listing found is all there is to find, as far as the
    /// places could be read. A place that isn't there is found empty. The
    /// listing of a pass that finds nothing to do is kept only then.
    pub(super) fn is_whole(&self) -> bool {
        self.directory.whole && self.memory.whole
    }

    fn files(&self) -> impl Iterator<Item = (Key, &Entry)> {
        let directory = self
            .directory
            .entries
            .iter()
            .map(|entry| (Key::directory(&entry.relative.to_string_lossy()), entry));
        let memory = self.memory.entries.iter().map(|entry| {
            let key = Key {
                memory: true,
                path: entry.relative.clone(),
            };
            (key, entry)
        });
        directory.chain(memory)
    }

    /// The listing with each file hashed, unless `cache` remembers it as it
    /// is now. Blocks.
    pub(super) fn hashed(self, cache: Vec<KnownHash>) -> Scanned {
        let cache: HashMap<PathBuf, KnownHash> = cache
            .into_iter()
            .map(|known| (known.path.clone(), known))
            .collect();
        let mut scanned = Scanned {
            found: BTreeMap::new(),
            unread: BTreeSet::new(),
            directory_conclusive: self.directory.is_conclusive(),
            memory_conclusive: self.memory.is_conclusive(),
        };
        for (key, entry) in self.files() {
            let root = self.places.root(&key);
            scanned.take(root, key, entry, &cache);
        }
        scanned
    }
}

/// A Project's files as this Machine has them.
#[derive(Debug, Default)]
pub(super) struct Scanned {
    pub(super) found: BTreeMap<Key, Found>,
    /// Files that are there but couldn't be read, so nothing is known of
    /// them.
    pub(super) unread: BTreeSet<Key>,
    /// Whether a file of the Project's directory that wasn't found can be
    /// said not to be there, and the same of the Memory folder.
    directory_conclusive: bool,
    memory_conclusive: bool,
}

impl Scanned {
    /// Notes the file of `entry`, which is `key`'s and under `root`, with its
    /// hash: the one `cache` remembers when it looks as it did, else read
    /// without following a link below `root`.
    fn take(&mut self, root: &Path, key: Key, entry: &Entry, cache: &HashMap<PathBuf, KnownHash>) {
        let stamp = Stamp::of(&entry.metadata);
        let cached = cache.get(&entry.path);
        let hash = match cached {
            Some(known) if known.size == stamp.size && known.mtime_nanos == stamp.mtime_nanos => {
                known.hash
            }
            _ => match disk::hash_below(root, &entry.relative) {
                Ok(hash) => hash,
                Err(error) => {
                    tracing::warn!(path = %entry.path.display(), %error, "couldn't read a Project file to sync it");
                    self.unread.insert(key);
                    return;
                }
            },
        };
        let cached = cached.cloned();
        self.found.insert(
            key,
            Found {
                stamp,
                hash,
                cached,
            },
        );
    }

    /// Whether the absence of the file at `key` proves nothing: it is there
    /// but couldn't be read, or the place it should be in is missing or
    /// wasn't read whole.
    pub(super) fn is_blind_to(&self, key: &Key) -> bool {
        self.unread.contains(key)
            || !(if key.memory {
                self.memory_conclusive
            } else {
                self.directory_conclusive
            })
    }

    /// Whether the file at `key` is there but couldn't be read.
    pub(super) fn is_unread(&self, key: &Key) -> bool {
        self.unread.contains(key)
    }
}

/// Lists the files of the Project at `places` and hashes the ones whose
/// length or modification time isn't what `cache` remembers. Blocks.
#[cfg(test)]
pub(super) fn scan(places: &Places, cache: Vec<KnownHash>) -> Scanned {
    list(places).hashed(cache)
}

/// The Conflict copies in a Project's directory and its Memory, as paths on
/// this Machine: the directory's first, each in order. Blocks.
pub(super) fn list_conflicts(places: &Places) -> Vec<PathBuf> {
    let copies = |listed: Listed, root: ProjectFileRoot| {
        let mut paths: Vec<PathBuf> = listed
            .entries
            .into_iter()
            .filter(|entry| merge::is_conflict_copy(root, &entry.relative))
            .map(|entry| entry.path)
            .collect();
        paths.sort();
        paths
    };
    let mut listed = copies(top_files(&places.directory), ProjectFileRoot::Directory);
    listed.extend(copies(
        memory_files(&places.memory),
        ProjectFileRoot::Memory,
    ));
    listed
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use concierge_event::BlobHash;
    use concierge_store::KnownHash;

    use super::{Key, Places, list_conflicts, scan};
    use crate::sync::files::tests::support::write;

    fn places(root: &Path) -> Places {
        Places {
            directory: root.join("projects/p"),
            memory: root.join("claude/projects/-p/memory"),
        }
    }

    #[test]
    fn a_scan_finds_the_instructions_their_conflict_copies_and_the_memory() {
        let root = tempfile::tempdir().unwrap();
        let places = places(root.path());
        write(&places.directory.join("CLAUDE.md"), "rules");
        write(
            &places.directory.join("CLAUDE.conflict-laptop.md"),
            "theirs",
        );
        write(&places.directory.join(".mcp.json"), "{}");
        write(&places.directory.join("notes.md"), "not synced");
        write(&places.memory.join("MEMORY.md"), "index");
        write(&places.memory.join("topics/a.md"), "topic");
        write(&places.memory.join(".concierge-sync.1.0.part"), "half");

        let found = scan(&places, Vec::new()).found;

        let keys: Vec<(bool, String)> = found
            .keys()
            .map(|key| (key.memory, key.path.display().to_string()))
            .collect();
        assert_eq!(
            keys,
            vec![
                (false, "CLAUDE.conflict-laptop.md".to_owned()),
                (false, "CLAUDE.md".to_owned()),
                (true, "MEMORY.md".to_owned()),
                (true, "topics/a.md".to_owned()),
            ]
        );
        assert_eq!(
            found[&Key::directory("CLAUDE.md")].hash,
            BlobHash::of(b"rules")
        );
    }

    #[test]
    fn a_scan_trusts_the_cache_for_a_file_whose_stamp_hasnt_changed() {
        let root = tempfile::tempdir().unwrap();
        let places = places(root.path());
        let path = places.directory.join("CLAUDE.md");
        write(&path, "rules");
        let metadata = fs::metadata(&path).unwrap();
        let cache = vec![KnownHash {
            path: path.clone(),
            size: metadata.len(),
            mtime_nanos: crate::sync::files::disk::nanos(metadata.modified().ok()),
            hash: BlobHash::of(b"what was read before"),
        }];

        let found = scan(&places, cache).found;

        assert_eq!(
            found[&Key::directory("CLAUDE.md")].hash,
            BlobHash::of(b"what was read before")
        );
    }

    #[test]
    fn the_badge_lists_conflict_copies_in_the_directory_and_in_the_memory_by_absolute_path() {
        let root = tempfile::tempdir().unwrap();
        let places = places(root.path());
        write(&places.directory.join("CLAUDE.md"), "rules");
        write(&places.directory.join("CLAUDE.conflict-laptop.md"), "x");
        write(&places.memory.join("topics/a.conflict-studio.md"), "y");
        write(&places.memory.join("topics/a.md"), "z");

        let copies = list_conflicts(&places);

        assert_eq!(
            copies,
            vec![
                places.directory.join("CLAUDE.conflict-laptop.md"),
                places.memory.join("topics/a.conflict-studio.md"),
            ]
        );
        assert!(copies.iter().all(|copy| copy.is_absolute()));
    }

    #[test]
    fn a_memory_folder_that_isnt_there_says_nothing_about_the_files_that_were_in_it() {
        let root = tempfile::tempdir().unwrap();
        let places = places(root.path());
        write(&places.directory.join("CLAUDE.md"), "rules");

        let scanned = scan(&places, Vec::new());

        assert!(scanned.is_blind_to(&Key {
            memory: true,
            path: "MEMORY.md".into()
        }));
        assert!(!scanned.is_blind_to(&Key::directory("CLAUDE.md")));
        // Once the folder is there, a file it lacks is gone.
        write(&places.memory.join("other.md"), "x");
        let scanned = scan(&places, Vec::new());
        assert!(!scanned.is_blind_to(&Key {
            memory: true,
            path: "MEMORY.md".into()
        }));
    }

    #[test]
    fn a_folder_or_file_that_cant_be_read_is_blind_not_removed() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let places = places(root.path());
        write(&places.memory.join("open.md"), "x");
        write(&places.memory.join("closed/a.md"), "x");
        write(&places.memory.join("secret.md"), "x");
        let (closed, secret) = (
            places.memory.join("closed"),
            places.memory.join("secret.md"),
        );
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
        let can_read = fs::read_dir(&closed).is_ok();

        let scanned = scan(&places, Vec::new());

        // Let the temporary directory be removed.
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o644)).unwrap();
        if can_read {
            // Running as a user that nothing is closed to.
            return;
        }
        let memory = |path: &str| Key {
            memory: true,
            path: path.into(),
        };
        assert!(scanned.is_blind_to(&memory("closed/a.md")), "the folder");
        assert!(scanned.is_unread(&memory("secret.md")));
        assert!(!scanned.found.contains_key(&memory("secret.md")));
        assert!(scanned.found.contains_key(&memory("open.md")));
    }

    #[test]
    fn the_temporary_files_of_a_pass_are_left_out_and_swept_when_they_are_old() {
        let root = tempfile::tempdir().unwrap();
        let places = places(root.path());
        let hash = "c".repeat(64);
        let old = places.directory.join(format!(".{hash}.0123.part"));
        write(&places.directory.join("CLAUDE.md"), "rules");
        write(&old, "half");
        write(&places.memory.join(".concierge-sync.1.part"), "half");
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200))
            .unwrap();

        let found = scan(&places, Vec::new()).found;

        assert_eq!(found.len(), 1);
        assert!(!old.exists(), "an old one is removed");
        assert!(
            places.memory.join(".concierge-sync.1.part").exists(),
            "a young one may still be written"
        );
    }
}
