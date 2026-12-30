//! Doing what [`merge::decide`] says for one file of a Project (ADR 0075).
//!
//! Before a pass replaces or removes a file here, it looks at the file
//! again: one whose length or modification time isn't what the pass read
//! changed since, perhaps under a turn that is running now, and is left for
//! the next pass to see as the change it is.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind, Read, Seek as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_core::ProjectId;
use concierge_event::{BlobHash, BlobRef, Event, FileContent, FilesEvent};
use concierge_store::KnownHash;

use super::scan::{Found, Key, Places};
use super::{SENT_HERE, State, base_key};
use crate::registry::Shared;
use crate::sync::files::blobs::{self, Outgoing, Sealed};
use crate::sync::files::disk::{self, Stamp};
use crate::sync::files::error::FilesError;
use crate::sync::files::merge::{self, Here, Log, Merged, Step, Versions, Winner};
use crate::sync::{ServerSession, machine_name};

/// The largest a version is that gets merged. A bigger file is a conflict.
const MAX_MERGE_BYTES: u64 = 4 * 1024 * 1024;

/// How many Conflict copies of one file, one per Machine, a pass numbers
/// before it stops making more.
const MAX_COPIES: u32 = 20;

/// What a pass changed.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is a separate fact about the pass, read on its own"
)]
struct Changes {
    events: Vec<Event>,
    bases: BTreeMap<String, Option<String>>,
    remember: Vec<KnownHash>,
    /// Whether a file was made that the next pass sends.
    wrote_new_files: bool,
    /// Whether a file here was written or removed.
    wrote_files: bool,
    /// Whether a Conflict copy was made or removed, which the Project's
    /// badge shows.
    copies_changed: bool,
    /// Whether a file was left unsent, as the Account is full or locked
    /// here, for the next pass to send.
    left_unsent: bool,
}

/// Staged copies of the log's versions, removed when this goes.
#[derive(Debug, Default)]
struct Staged(Vec<PathBuf>);

impl Drop for Staged {
    fn drop(&mut self) {
        for path in &self.0 {
            // Gone already.
            let _ = fs::remove_file(path);
        }
    }
}

/// What came of keeping a version beside its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kept {
    /// A copy was made.
    Saved,
    /// One with the same bytes was there already.
    Present,
    /// There are too many copies to make another.
    NoRoom,
}

pub(super) struct Pass<'a> {
    shared: &'a Arc<Shared>,
    server: &'a ServerSession,
    project: ProjectId,
    places: Places,
    staging: Option<PathBuf>,
    staged: Staged,
    changes: Changes,
}

impl<'a> Pass<'a> {
    pub(super) fn new(
        shared: &'a Arc<Shared>,
        server: &'a ServerSession,
        project: ProjectId,
        places: Places,
    ) -> Self {
        Self {
            shared,
            server,
            project,
            places,
            staging: None,
            staged: Staged::default(),
            changes: Changes::default(),
        }
    }

    /// Where the files of the place `key` is in are.
    pub(super) fn root(&self, key: &Key) -> &Path {
        self.places.root(key)
    }

    /// Whether the pass made or removed a Conflict copy.
    pub(super) fn copies_changed(&self) -> bool {
        self.changes.copies_changed
    }

    /// Whether the pass made files that another one sends.
    pub(super) fn made_new_files(&self) -> bool {
        self.changes.wrote_new_files
    }

    /// Whether the pass left a file unsent that the next one sends.
    pub(super) fn left_unsent(&self) -> bool {
        self.changes.left_unsent
    }

    /// Does what [`merge::decide`] says for the file at `key`, whose three
    /// versions are `versions`, with what the pass read in `state`.
    ///
    /// # Errors
    ///
    /// A [`FilesError`] when a version can't be fetched, sent or written.
    pub(super) async fn settle(
        &mut self,
        state: &State,
        key: &Key,
        versions: Versions,
    ) -> Result<(), FilesError> {
        let step = merge::decide(&versions);
        tracing::debug!(project = %self.project, file = %key.path.display(), memory = key.memory, ?step, ?versions, "settling a Project file");
        match step {
            Step::InSync => {
                let here = versions.here.map(|here| here.hash);
                if versions.base != here {
                    self.agree(key, here, false);
                }
                if let Some(found) = state.scanned.found.get(key) {
                    let known = self.known(key, found);
                    if found.cached.as_ref() != Some(&known) {
                        self.changes.remember.push(known);
                    }
                }
                Ok(())
            }
            Step::Leave => Ok(()),
            Step::TakeLog => self.take_log(state, key, versions.log).await,
            Step::Send => self.send(state, key, &versions).await,
            Step::Merge => self.merge(state, key, &versions).await,
        }
    }

    /// Notes that this Machine and the log agree on `hash` for `key`, or
    /// on there being no file.
    /// `sent` says this Machine made that version and sent it.
    fn agree(&mut self, key: &Key, hash: Option<BlobHash>, sent: bool) {
        self.changes.bases.insert(
            key.text(),
            hash.map(|hash| {
                if sent {
                    format!("{hash}{SENT_HERE}")
                } else {
                    hash.to_string()
                }
            }),
        );
    }

    fn known(&self, key: &Key, found: &Found) -> KnownHash {
        KnownHash {
            path: self.places.path(key),
            size: found.stamp.size,
            mtime_nanos: found.stamp.mtime_nanos,
            hash: found.hash,
        }
    }

    /// Sends `outgoing` encrypted, within the server's limit on one file.
    /// Returns what the log records of it, or `None` when it is left for the
    /// next pass.
    ///
    /// # Errors
    ///
    /// A [`FilesError`] when the server can't be used.
    async fn send_file(&self, outgoing: Outgoing) -> Result<Option<FileContent>, FilesError> {
        let (hash, size) = (outgoing.hash, outgoing.size);
        let limit = self.shared.files.file_limit(self.server).await;
        let data = self.shared.layout.data();
        Ok(
            match blobs::send_sealed_one(self.server, limit, data, outgoing).await? {
                Sealed::Stored(seal) => Some(FileContent::Stored(BlobRef {
                    hash,
                    size,
                    seal: Some(seal),
                })),
                Sealed::TooLarge => Some(FileContent::TooLarge { size }),
                Sealed::Left => None,
            },
        )
    }

    /// Whether the file at `key` is still as the pass found it, or is still
    /// not there when it wasn't. A file that isn't is left for the next
    /// pass.
    async fn unchanged(&self, state: &State, key: &Key) -> Result<bool, FilesError> {
        let path = self.places.path(key);
        let seen = state.scanned.found.get(key).map(|found| found.stamp);
        let now = {
            let path = path.clone();
            disk::blocking(move || fs::symlink_metadata(&path)).await?
        };
        let unchanged =
            as_seen(seen, now).map_err(|error| FilesError::disk("look at", &path, error))?;
        if !unchanged {
            tracing::info!(file = %key.path.display(), "left a Project file alone: it changed while the pass read the others");
        }
        Ok(unchanged)
    }

    /// Writes the version of `key` the log has, `log`, here, or removes the
    /// file when the log has none. `state` is what the pass read.
    ///
    /// # Errors
    ///
    /// A [`FilesError`] when the version can't be fetched or the file can't
    /// be written or removed.
    async fn take_log(&mut self, state: &State, key: &Key, log: Log) -> Result<(), FilesError> {
        let Log::Stored { hash, .. } = log else {
            if !self.unchanged(state, key).await? {
                return Ok(());
            }
            let (root, relative) = (self.places.root(key).to_owned(), key.path.clone());
            disk::blocking(move || match disk::remove_below(&root, &relative) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                Err(error) => Err(FilesError::disk("remove", &root.join(&relative), error)),
            })
            .await??;
            self.wrote(key);
            self.agree(key, None, false);
            return Ok(());
        };
        let staged = self.stage(&hash).await?;
        if !self.unchanged(state, key).await? {
            return Ok(());
        }
        let (root, relative) = (self.places.root(key).to_owned(), key.path.clone());
        let (destination, stamp) = disk::blocking(move || {
            let destination = disk::place_inside(&root, &relative)?;
            let stamp = disk::install_staged(&staged, &root, &relative)?;
            Ok::<_, FilesError>((destination, stamp))
        })
        .await??;
        self.remember(destination, stamp, hash);
        self.wrote(key);
        self.agree(key, Some(hash), false);
        Ok(())
    }

    /// Notes that the file at `key` was written or removed here.
    fn wrote(&mut self, key: &Key) {
        self.changes.wrote_files = true;
        self.changes.copies_changed |= merge::is_conflict_copy(key.root(), &key.path);
    }

    /// Keeps that the file at `path`, as `stamp` says it is now, holds
    /// `hash`, so it isn't read again.
    fn remember(&mut self, path: PathBuf, stamp: Stamp, hash: BlobHash) {
        self.changes.remember.push(KnownHash {
            path,
            size: stamp.size,
            mtime_nanos: stamp.mtime_nanos,
            hash,
        });
    }

    /// Sends the file here, or its removal, made from the base.
    async fn send(
        &mut self,
        state: &State,
        key: &Key,
        versions: &Versions,
    ) -> Result<(), FilesError> {
        let Some(here) = versions.here else {
            self.record(key, FileContent::Removed, versions.base);
            self.agree(key, None, false);
            return Ok(());
        };
        let Some(found) = state.scanned.found.get(key) else {
            return Ok(());
        };
        let outgoing = Outgoing {
            hash: here.hash,
            size: found.stamp.size,
            root: self.places.root(key).to_owned(),
            relative: key.path.clone(),
        };
        let Some(content) = self.send_file(outgoing).await? else {
            self.changes.left_unsent = true;
            return Ok(());
        };
        self.record(key, content, versions.base);
        self.agree(key, Some(here.hash), true);
        let known = self.known(key, found);
        self.changes.remember.push(known);
        Ok(())
    }

    /// Asks the log to say `content` of the file at `key`, made from
    /// `base`.
    fn record(&mut self, key: &Key, content: FileContent, base: Option<BlobHash>) {
        self.changes
            .events
            .push(Event::Files(FilesEvent::ProjectFileStored {
                project: self.project,
                file: key.file(),
                content,
                base,
            }));
    }
}

impl Pass<'_> {
    /// Downloads the version of a file that held `hash`, decrypted, to a
    /// file that goes when the pass does. The blob and its key are those of
    /// the Project's event that stored that version.
    async fn stage(&mut self, hash: &BlobHash) -> Result<PathBuf, FilesError> {
        let directory = if let Some(directory) = &self.staging {
            directory.clone()
        } else {
            let data = self.shared.layout.data().to_owned();
            let directory = disk::blocking(move || disk::staging(&data)).await??;
            self.staging = Some(directory.clone());
            directory
        };
        let path = disk::temporary_in(&directory);
        self.staged.0.push(path.clone());
        let (project, wanted) = (self.project, *hash);
        let blob = self
            .shared
            .store
            .read(move |reader| reader.project_blob(project, &wanted))
            .await?
            .ok_or_else(|| {
                FilesError::Unreadable(format!(
                    "no event of the Project gives the key to the version {hash} of a file"
                ))
            })?;
        blobs::fetch_sealed(self.server, &blob, None, &path).await?;
        Ok(path)
    }

    /// Both sides changed the file at `key`, which `versions` says are this
    /// way: merges the base, the file here and the log's version, line by
    /// line; when the same lines differ, the newer wins and the other is
    /// kept beside it, except in the index of a Memory, which takes the lines
    /// of both (ADR 0320). `state` is what the pass read. A base that can never
    /// be read, or that the server doesn't hold, is treated as none; any other
    /// failure to fetch it leaves the file for a later pass.
    ///
    /// # Errors
    ///
    /// A [`FilesError`] when a version can't be fetched or the files can't be
    /// read or written.
    ///
    /// An unreadable base is one no key opens, now or later. A missing one may
    /// never come: a Project's move to another Account copies the blobs the log
    /// names now, not each older version this Machine last agreed on.
    async fn merge(
        &mut self,
        state: &State,
        key: &Key,
        versions: &Versions,
    ) -> Result<(), FilesError> {
        let (
            Some(here),
            Log::Stored {
                hash: logged,
                at_millis,
            },
        ) = (versions.here, versions.log)
        else {
            return Ok(());
        };
        let path = self.places.path(key);
        let log_file = self.stage(&logged).await?;
        let base_file = match versions.base {
            Some(base) => match self.stage(&base).await {
                Ok(path) => Some(path),
                Err(error)
                    if matches!(error, FilesError::Unreadable(_)) || error.is_missing_blob() =>
                {
                    None
                }
                Err(error) => return Err(error),
            },
            None => None,
        };
        let newer_index = key
            .is_memory_index()
            .then(|| merge::winner(here.modified_millis, at_millis));
        let merged = {
            let (root, path) = (self.places.root(key).to_owned(), path.clone());
            let log_file = log_file.clone();
            disk::blocking(move || {
                merge_files(&root, base_file.as_deref(), &path, &log_file, newer_index)
            })
            .await?
        };
        match merged {
            Merged::Clean(text) => {
                if !self.unchanged(state, key).await? {
                    return Ok(());
                }
                self.after_merge(key, &path, text, logged).await
            }
            Merged::Conflict => {
                self.conflict(state, key, here, (logged, at_millis), &log_file)
                    .await
            }
        }
    }

    /// Writes the merged `text` to the file at `path`, which is `key`'s, and
    /// sends it unless it is what the log has, `logged`; what is sent is made
    /// from that version, which it supersedes.
    ///
    /// # Errors
    ///
    /// A [`FilesError`] when the file can't be written or the server can't be
    /// used.
    async fn after_merge(
        &mut self,
        key: &Key,
        path: &Path,
        text: Vec<u8>,
        logged: BlobHash,
    ) -> Result<(), FilesError> {
        let hash = BlobHash::of(&text);
        let stamp = {
            let (root, relative) = (self.places.root(key).to_owned(), key.path.clone());
            disk::blocking(move || {
                disk::install_below(&mut text.as_slice(), &root, &relative)
                    .map(|metadata| Stamp::of(&metadata))
                    .map_err(|error| FilesError::disk("write", &root.join(&relative), error))
            })
            .await??
        };
        self.wrote(key);
        self.remember(path.to_owned(), stamp, hash);
        if hash == logged {
            self.agree(key, Some(hash), false);
            return Ok(());
        }
        let outgoing = Outgoing {
            hash,
            size: stamp.size,
            root: self.places.root(key).to_owned(),
            relative: key.path.clone(),
        };
        let Some(content) = self.send_file(outgoing).await? else {
            self.changes.left_unsent = true;
            return Ok(());
        };
        self.record(key, content, Some(logged));
        self.agree(key, Some(hash), true);
        Ok(())
    }

    /// The same lines differ. The newer version becomes the file and the
    /// other is kept beside it, named for the Machine that wrote it. When
    /// there is no room for the copy, nothing changes: a version is never
    /// given up without one. What goes up is made from the log's version,
    /// which it supersedes. `key` is the file, `here` this Machine's version
    /// of it, `logged` and `at_millis` the log's version and when it was
    /// said, `log_file` that version staged, and `state` what the pass read.
    ///
    /// # Errors
    ///
    /// A [`FilesError`] when a copy or the file can't be written or the
    /// server can't be used.
    async fn conflict(
        &mut self,
        state: &State,
        key: &Key,
        here: Here,
        (logged, at_millis): (BlobHash, u64),
        log_file: &Path,
    ) -> Result<(), FilesError> {
        let path = self.places.path(key);
        let this = self.server.stream;
        match merge::winner(here.modified_millis, at_millis) {
            Winner::Log => {
                if !self.unchanged(state, key).await? {
                    return Ok(());
                }
                let name = machine_name(self.shared, this);
                if self.keep_copy(key, &name, &path).await? == Kept::NoRoom {
                    return Ok(());
                }
                let (root, relative) = (self.places.root(key).to_owned(), key.path.clone());
                let source = log_file.to_owned();
                let stamp = disk::blocking(move || disk::install_staged(&source, &root, &relative))
                    .await??;
                self.wrote(key);
                self.remember(path, stamp, logged);
                self.agree(key, Some(logged), false);
            }
            Winner::Here => {
                let writer = state.log.get(key).map_or(this, |entry| entry.machine);
                let name = machine_name(self.shared, writer);
                if self.keep_copy(key, &name, log_file).await? == Kept::NoRoom {
                    return Ok(());
                }
                let Some(found) = state.scanned.found.get(key) else {
                    return Ok(());
                };
                let outgoing = Outgoing {
                    hash: here.hash,
                    size: found.stamp.size,
                    root: self.places.root(key).to_owned(),
                    relative: key.path.clone(),
                };
                let Some(content) = self.send_file(outgoing).await? else {
                    self.changes.left_unsent = true;
                    return Ok(());
                };
                self.record(key, content, Some(logged));
                self.agree(key, Some(here.hash), true);
                let known = self.known(key, found);
                self.changes.remember.push(known);
            }
        }
        Ok(())
    }

    /// Keeps the version in the file at `source` beside the file at `key`,
    /// named for the Machine `name`, unless a copy of it is there already.
    async fn keep_copy(
        &mut self,
        key: &Key,
        name: &str,
        source: &Path,
    ) -> Result<Kept, FilesError> {
        let (root, relative) = (self.places.root(key).to_owned(), key.path.clone());
        let (name, source) = (name.to_owned(), source.to_owned());
        let kept = disk::blocking(move || copy_beside(&root, &relative, &name, &source)).await??;
        match kept {
            Kept::Saved => {
                self.changes.wrote_new_files = true;
                self.changes.wrote_files = true;
                self.changes.copies_changed = true;
            }
            Kept::Present => {}
            Kept::NoRoom => {
                tracing::warn!(file = %key.path.display(), "too many conflict copies of one file; leaving the conflict as it is");
            }
        }
        Ok(kept)
    }

    /// Records what the pass decided, in one transaction with the bases, and
    /// remembers the hashes it read. Whether it changed anything: recorded
    /// an event or a base, or wrote or removed a file here.
    pub(super) async fn finish(
        self,
        mut bases: BTreeMap<String, String>,
    ) -> Result<bool, FilesError> {
        let Changes {
            events,
            bases: changed,
            remember,
            wrote_files,
            ..
        } = self.changes;
        let recorded = !events.is_empty();
        let mut differs = false;
        for (text, hash) in changed {
            let before = bases.get(&text).cloned();
            if let Some(hash) = hash {
                differs |= before.as_deref() != Some(hash.as_str());
                bases.insert(text, hash);
            } else {
                differs |= before.is_some();
                bases.remove(&text);
            }
        }
        self.shared.store.remember_hashes(remember).await?;
        let meta = if differs {
            let saved = serde_json::to_string(&bases)?;
            vec![(base_key(self.project), saved)]
        } else {
            Vec::new()
        };
        self.shared.store.append_with_meta(events, meta).await?;
        Ok(recorded || differs || wrote_files)
    }
}

/// Whether a file that a pass `seen` as `Some` stamp, or as not there, is
/// still that, going by what the system says of it `now`.
fn as_seen(seen: Option<Stamp>, now: io::Result<fs::Metadata>) -> io::Result<bool> {
    match (seen, now) {
        (Some(seen), Ok(metadata)) => Ok(Stamp::of(&metadata) == seen),
        (None, Ok(_)) => Ok(false),
        (_, Err(error)) if error.kind() == ErrorKind::NotFound => Ok(seen.is_none()),
        (_, Err(error)) => Err(error),
    }
}

/// Copies the file at `source` beside the file at `relative` under `root`,
/// named for the Machine `name`, unless a copy with the same bytes is there
/// already. `source` is a file under `root` or one the daemon staged.
/// Nothing is read or written through a link under `root`. Blocks.
///
/// # Errors
///
/// A [`FilesError`] when `source` can't be read or the copy can't be written.
fn copy_beside(
    root: &Path,
    relative: &Path,
    name: &str,
    source: &Path,
) -> Result<Kept, FilesError> {
    let unread = |error| FilesError::disk("read", source, error);
    let mut from = disk::open_source(root, source).map_err(unread)?;
    let hash = disk::hash_open(&mut from).map_err(unread)?;
    for attempt in 0..MAX_COPIES {
        let copy = merge::conflict_copy(relative, name, attempt);
        let destination = disk::place_inside(root, &copy)?;
        match fs::symlink_metadata(&destination) {
            Ok(_) if disk::hash_below(root, &copy).is_ok_and(|held| held == hash) => {
                return Ok(Kept::Present);
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {
                from.rewind().map_err(unread)?;
                disk::install_below(&mut from, root, &copy)
                    .map_err(|error| FilesError::disk("write", &destination, error))?;
                return Ok(Kept::Saved);
            }
            Err(error) => return Err(FilesError::disk("look at", &destination, error)),
        }
    }
    Ok(Kept::NoRoom)
}

/// Merges the base (when there is one), the file `here` and the log's
/// version. A version too large, or one that can't be read, is a conflict.
/// `root` is the directory `here` is under, which nothing is read through a
/// link of, and `newer_index` is as [`merge::merge`] has it. Blocks.
fn merge_files(
    root: &Path,
    base: Option<&Path>,
    here: &Path,
    log: &Path,
    newer_index: Option<Winner>,
) -> Merged {
    let read = |path: &Path| -> Option<Vec<u8>> {
        let mut file = disk::open_source(root, path).ok()?;
        if file.metadata().ok()?.len() > MAX_MERGE_BYTES {
            return None;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    };
    let base_bytes = match base {
        Some(base) => match read(base) {
            Some(bytes) => Some(bytes),
            None => return Merged::Conflict,
        },
        None => None,
    };
    match (read(here), read(log)) {
        (Some(here), Some(log)) => merge::merge(base_bytes.as_deref(), &here, &log, newer_index),
        _ => Merged::Conflict,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{Kept, MAX_COPIES, MAX_MERGE_BYTES, as_seen, copy_beside, merge_files};
    use crate::sync::files::disk::Stamp;
    use crate::sync::files::merge::{Merged, Winner, conflict_copy};

    #[test]
    fn two_files_are_merged_from_their_base_and_a_version_too_large_to_merge_is_a_conflict() {
        let root = tempfile::tempdir().unwrap();
        let (base, here, log) = (
            root.path().join("base"),
            root.path().join("here"),
            root.path().join("log"),
        );
        fs::write(&base, "one\ntwo\nthree\nfour\n").unwrap();
        fs::write(&here, "ONE\ntwo\nthree\nfour\n").unwrap();
        fs::write(&log, "one\ntwo\nthree\nFOUR\n").unwrap();

        assert_eq!(
            merge_files(root.path(), Some(&base), &here, &log, None),
            Merged::Clean(b"ONE\ntwo\nthree\nFOUR\n".to_vec())
        );
        assert_eq!(
            merge_files(
                root.path(),
                Some(&base),
                &here,
                &root.path().join("missing"),
                None
            ),
            Merged::Conflict
        );
    }

    #[test]
    fn an_index_too_large_to_merge_is_a_conflict() {
        let root = tempfile::tempdir().unwrap();
        let (here, log) = (root.path().join("here"), root.path().join("log"));
        fs::write(&here, "- [a](a.md)\n").unwrap();
        fs::File::create(&log)
            .unwrap()
            .set_len(MAX_MERGE_BYTES + 1)
            .unwrap();

        assert_eq!(
            merge_files(root.path(), None, &here, &log, Some(Winner::Log)),
            Merged::Conflict
        );
    }

    #[test]
    fn a_copy_is_made_beside_the_file_and_not_made_again() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        fs::write(&source, "kept").unwrap();

        let first = copy_beside(root.path(), "CLAUDE.md".as_ref(), "Studio", &source).unwrap();
        let again = copy_beside(root.path(), "CLAUDE.md".as_ref(), "Studio", &source).unwrap();

        assert_eq!((first, again), (Kept::Saved, Kept::Present));
        assert_eq!(
            fs::read_to_string(root.path().join("CLAUDE.conflict-Studio.md")).unwrap(),
            "kept"
        );
    }

    #[test]
    fn with_no_room_for_another_copy_none_is_made_and_nothing_is_overwritten() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        fs::write(&source, "the newest").unwrap();
        for attempt in 0..MAX_COPIES {
            let copy = root
                .path()
                .join(conflict_copy("CLAUDE.md".as_ref(), "Studio", attempt));
            fs::write(copy, format!("an older version {attempt}")).unwrap();
        }

        let kept = copy_beside(root.path(), "CLAUDE.md".as_ref(), "Studio", &source).unwrap();

        assert_eq!(kept, Kept::NoRoom);
        assert_eq!(
            fs::read_to_string(root.path().join("CLAUDE.conflict-Studio.md")).unwrap(),
            "an older version 0"
        );
    }

    #[test]
    fn a_file_whose_stamp_changed_since_the_pass_read_it_isnt_as_it_was_seen() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("CLAUDE.md");
        fs::write(&path, "before").unwrap();
        let seen = Stamp::of(&fs::symlink_metadata(&path).unwrap());

        assert!(as_seen(Some(seen), fs::symlink_metadata(&path)).unwrap());

        fs::write(&path, "after, and longer").unwrap();
        assert!(!as_seen(Some(seen), fs::symlink_metadata(&path)).unwrap());

        fs::remove_file(&path).unwrap();
        assert!(
            !as_seen(Some(seen), fs::symlink_metadata(&path)).unwrap(),
            "a file that was there and is gone"
        );
        assert!(
            as_seen(None, fs::symlink_metadata(&path)).unwrap(),
            "a file that wasn't there and still isn't"
        );
        fs::write(&path, "new").unwrap();
        assert!(
            !as_seen(None, fs::symlink_metadata(&path)).unwrap(),
            "a file that wasn't there and is now"
        );
    }

    #[test]
    fn nothing_is_merged_or_copied_from_behind_a_directory_swapped_for_a_link() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let log = outside.path().join("log");
        fs::write(&log, "theirs\n").unwrap();
        fs::write(outside.path().join("secret"), "mine\n").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("sub")).unwrap();
        let here = root.path().join("sub/secret");

        assert_eq!(
            merge_files(root.path(), None, &here, &log, None),
            Merged::Conflict
        );
        assert!(copy_beside(root.path(), "a.md".as_ref(), "Studio", &here).is_err());
        assert!(
            !root
                .path()
                .join(conflict_copy("a.md".as_ref(), "Studio", 0))
                .exists()
        );
    }
}
