//! A Project's Instructions and Memory as the Sync server holds them
//! (ADR 0075).
//!
//! A Project's files are the `CLAUDE.md` and the `CLAUDE.conflict-*.md` in
//! its directory and everything in the Memory folder of its directory's
//! entry under `~/.claude/projects`. Each Machine remembers, per file, the
//! version it last agreed with the log on: the base. [`super::merge`] says
//! what to do from the file here, the log's version and the base;
//! [`settle`] carries it out.
//!
//! A pass says nothing about a file it couldn't see. A place it couldn't
//! list whole, or a file it couldn't read, is never read as a removal:
//! sending one would delete the file on every Machine.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::iter;
use std::path::PathBuf;
use std::sync::Arc;

use concierge_core::{MachineId, Project, ProjectId};
use concierge_event::{BlobHash, FileContent};
use concierge_store::ProjectFileEntry;

use super::disk::{self, Stamp};
use super::error::FilesError;
use super::merge::{Here, Log, Versions};
use crate::registry::Shared;
use crate::sync::ServerSession;
use ensemblr_sync::files::case::Placed;

mod scan;
mod settle;

use self::scan::{Key, Listing, Places, Scanned, list, list_conflicts};
use self::settle::Pass;

/// The meta key, with the Project's id after it, that holds the bases.
const BASE_PREFIX: &str = "project-files:";

/// What follows a base's hash when this Machine made that version and sent
/// it, rather than taking it from the log.
const SENT_HERE: char = '*';

/// How many passes one call makes at most: the second sends what the first
/// made.
const PASSES: usize = 2;

/// The Conflict copies of `project`, by absolute path.
pub(crate) async fn conflicts(shared: &Shared, project: &Project) -> Vec<PathBuf> {
    let places = Places::of(shared, project);
    tokio::task::spawn_blocking(move || list_conflicts(&places))
        .await
        .unwrap_or_default()
}

fn base_key(project: ProjectId) -> String {
    format!("{BASE_PREFIX}{project}")
}

/// What a Project's files looked like when a pass found nothing to do. The
/// next pass has nothing to do either until an event names the files, or
/// a file here has another length or modification time.
#[derive(Debug, Default)]
pub(super) struct Memo(Option<BTreeMap<Key, Stamp>>);

/// What the store and the disk say of a Project's files.
struct State {
    log: HashMap<Key, ProjectFileEntry>,
    bases: BTreeMap<String, String>,
    scanned: Scanned,
    /// Every version the log has, the newest first, of each file whose
    /// newest one may have been made apart from the one this Machine sent.
    past: HashMap<Key, Vec<ProjectFileEntry>>,
}

/// What the store says of `project`'s files on `this` Machine, and what
/// `listing` found at `places`, hashed. Returns both.
///
/// # Errors
///
/// A [`FilesError`] when the store can't be read or the pass is stopping.
async fn read_state(
    shared: &Shared,
    project: ProjectId,
    places: &Places,
    listing: Listing,
    this: MachineId,
) -> Result<State, FilesError> {
    let (directory, memory) = (places.directory.clone(), places.memory.clone());
    let (entries, cache) = shared
        .store
        .read(move |reader| {
            let mut cache = reader.known_hashes_under(&directory)?;
            cache.extend(reader.known_hashes_under(&memory)?);
            Ok((reader.project_files(project)?, cache))
        })
        .await?;
    let saved = shared.store.meta(&base_key(project)).await?;
    let bases = saved
        .and_then(|saved| match serde_json::from_str(&saved) {
            Ok(bases) => Some(bases),
            Err(error) => {
                tracing::warn!(%project, %error, "couldn't read the versions a Project's files last agreed on");
                None
            }
        })
        .unwrap_or_default();
    let log: HashMap<Key, ProjectFileEntry> = entries
        .into_iter()
        .map(|entry| (Key::of(&entry.file), entry))
        .collect();
    let past = read_past(shared, project, &log, &bases, this).await?;
    let scanned = disk::blocking(move || listing.hashed(cache)).await?;
    Ok(State {
        log,
        bases,
        scanned,
        past,
    })
}

/// Every version of each of `project`'s files in `log` whose newest one may
/// have been made apart from the one `this` Machine sent, by `bases`.
///
/// # Errors
///
/// A [`FilesError`] when the store can't be read.
async fn read_past(
    shared: &Shared,
    project: ProjectId,
    log: &HashMap<Key, ProjectFileEntry>,
    bases: &BTreeMap<String, String>,
    this: MachineId,
) -> Result<HashMap<Key, Vec<ProjectFileEntry>>, FilesError> {
    let apart: Vec<Key> = log
        .iter()
        .filter(|(key, entry)| passed_over(bases, key, entry, this).is_some())
        .map(|(key, _)| key.clone())
        .collect();
    if apart.is_empty() {
        return Ok(HashMap::new());
    }
    let past = shared
        .store
        .read(move |reader| {
            apart
                .into_iter()
                .map(|key| {
                    let versions = reader.project_file_versions(project, &key.file())?;
                    Ok((key, versions))
                })
                .collect()
        })
        .await?;
    Ok(past)
}

/// The names put in each of a Project's two places so far in a pass.
#[derive(Default)]
struct Landed {
    directory: Placed,
    memory: Placed,
}

impl Landed {
    /// The names in the place `key` is in.
    fn of(&mut self, key: &Key) -> &mut Placed {
        if key.memory {
            &mut self.memory
        } else {
            &mut self.directory
        }
    }
}

/// What one pass came to.
enum Outcome {
    /// Nothing had changed since a pass that found nothing to do.
    Skipped,
    /// It looked and found nothing to do.
    Quiet,
    /// It changed something. `again` says it made files that another pass
    /// sends.
    Made { again: bool },
}

/// Brings `project`'s Instructions and Memory in step with the log: the
/// versions the log has that this Machine doesn't come down, the ones
/// changed here go up, and ones changed on both sides are merged. Call it
/// with the Project's files locked.
///
/// # Errors
///
/// A [`FilesError`] when the server can't be used or the store can't be
/// read or written; what was done before it stays done. A file that can't
/// be read or written is logged and left.
#[cfg(test)]
pub(super) async fn pass(
    shared: &Arc<Shared>,
    server: &ServerSession,
    project: &Project,
) -> Result<(), FilesError> {
    pass_remembering(shared, server, project, &mut Memo::default(), true)
        .await
        .map(drop)
}

/// [`pass`], unless `dirty` is off and a file here is as `memo` says it was
/// when a pass last found nothing to do. `memo` is kept up to date. Whether
/// it looked at the files.
pub(super) async fn pass_remembering(
    shared: &Arc<Shared>,
    server: &ServerSession,
    project: &Project,
    memo: &mut Memo,
    dirty: bool,
) -> Result<bool, FilesError> {
    let mut dirty = dirty;
    let mut looked = false;
    for _ in 0..PASSES {
        match pass_once(shared, server, project, memo, dirty).await {
            Ok(Outcome::Made { again: true }) => {
                looked = true;
                dirty = true;
            }
            Ok(Outcome::Made { again: false }) => {
                memo.0 = None;
                looked = true;
                break;
            }
            Ok(Outcome::Quiet) => {
                looked = true;
                break;
            }
            Ok(Outcome::Skipped) => break,
            Err(error) => {
                memo.0 = None;
                return Err(error);
            }
        }
    }
    Ok(looked)
}

/// One pass over `project`'s files, with `memo` of the last quiet one and
/// `dirty` as [`pass_remembering`] has them, on `shared` and `server`.
/// Returns what it came to. A Conflict copy made is shown at once, whether or
/// not the pass goes on to fail.
///
/// # Errors
///
/// As [`pass`].
///
/// Claude Code's earlier Memory comes in before anything is compared, so its
/// files are this Machine's edits rather than files to fill from the log (ADR
/// 0090); a Memory gone since stays gone. A file this computer failed to write,
/// or that couldn't come down or go up yet, isn't as the log says, so the next
/// pass mustn't skip it for unchanged stamps.
async fn pass_once(
    shared: &Arc<Shared>,
    server: &ServerSession,
    project: &Project,
    memo: &mut Memo,
    dirty: bool,
) -> Result<Outcome, FilesError> {
    if let Err(error) = crate::memory::ensure(shared, project, false).await {
        tracing::warn!(project = %project.id(), %error, "couldn't import the Project's earlier Memory");
    }
    let places = Places::of(shared, project);
    let listing = {
        let places = places.clone();
        disk::blocking(move || list(&places)).await?
    };
    let stamps = listing.is_whole().then(|| listing.stamps());
    if !dirty && stamps.is_some() && memo.0 == stamps {
        return Ok(Outcome::Skipped);
    }
    let state = read_state(shared, project.id(), &places, listing, server.stream).await?;
    let mut pass = Pass::new(shared, server, project.id(), places);
    let outcome = settle_all(&mut pass, &state, server.stream).await;
    let copies = pass.copies_changed();
    let again = pass.made_new_files();
    let unsent = pass.left_unsent();
    if copies {
        shared.publish_projects();
    }
    let changed = pass.finish(state.bases).await?;
    let left = outcome?;
    if changed {
        Ok(Outcome::Made { again })
    } else {
        memo.0 = if left || unsent { None } else { stamps };
        Ok(Outcome::Quiet)
    }
}

/// Settles each file of a Project in turn. A file that can't be read or
/// written is logged and left, and the pass goes on; only a failure of the
/// server or the store ends it. Answers whether a file was left for a
/// failure of this computer or a blob the server doesn't hold yet, which a
/// later pass tries again.
async fn settle_all(
    pass: &mut Pass<'_>,
    state: &State,
    this: MachineId,
) -> Result<bool, FilesError> {
    let mut left = false;
    // The files here first, then the log's in the order it said them: the
    // first of two names that differ only by case is the one that lands.
    let mut landed = Landed::default();
    for key in state.scanned.found.keys() {
        landed.of(key).add(&key.path);
    }
    for key in keys(state) {
        let versions = versions(state, &key, this);
        if skipped(state, &key, &versions) {
            continue;
        }
        let names = landed.of(&key);
        if names.shadowed(pass.root(&key), &key.path) {
            tracing::info!(file = %key.path.display(), "left a Project file out: another file here has the same name in other letters");
            continue;
        }
        match pass.settle(state, &key, versions).await {
            Ok(()) => names.add(&key.path),
            Err(error) if error.is_about_one_file() => {
                tracing::warn!(file = %key.path.display(), %error, "couldn't sync a Project file; going on with the others");
                left |= error.is_local() || error.is_missing_blob();
            }
            Err(error) => return Err(error),
        }
    }
    Ok(left)
}

/// Every file a pass looks at: the ones here, the log's, and the ones a base
/// names, each file once.
fn keys(state: &State) -> Vec<Key> {
    let mut keys: BTreeSet<Key> = state.scanned.found.keys().cloned().collect();
    keys.extend(state.log.keys().cloned());
    keys.extend(state.bases.keys().filter_map(|text| key_of(text)));
    let mut keys: Vec<Key> = keys.into_iter().collect();
    keys.sort_by_key(|key| {
        (
            !state.scanned.found.contains_key(key),
            state.log.get(key).map(|entry| entry.at),
        )
    });
    keys
}

/// Whether a pass leaves the file at `key` alone, which `versions` says is
/// this way.
fn skipped(state: &State, key: &Key, versions: &Versions) -> bool {
    // Nothing of it anywhere.
    if versions.here.is_none() && versions.log == Log::Absent && versions.base.is_none() {
        return true;
    }
    // It is there and couldn't be read, so it can't be said what it holds.
    if state.scanned.is_unread(key) {
        return true;
    }
    // A file this Machine agreed on that it didn't see: if the place it is
    // in couldn't be read whole, that isn't a removal.
    versions.here.is_none() && versions.base.is_some() && state.scanned.is_blind_to(key)
}

/// The key a base is kept under, read back.
fn key_of(text: &str) -> Option<Key> {
    let (place, path) = text.split_once(':')?;
    Some(Key {
        memory: place == "m",
        path: PathBuf::from(path),
    })
}

/// The three versions of the file at `key`, which `this` Machine settles
/// with what `state` says.
///
/// A version this Machine sent is what it agreed on with the log, but
/// another Machine that hadn't seen it may have sent its own made from an
/// older one. The log then holds a version this Machine's isn't an ancestor
/// of, and whatever the file here is now, the log's newest version and the
/// file here were made apart: the last version both come from is the base
/// (ADR 0075, 0320). A file made empty that never was agreed on is no change:
/// Claude Code and this daemon make an empty `CLAUDE.md` before anyone wrote
/// in it.
fn versions(state: &State, key: &Key, this: MachineId) -> Versions {
    let (agreed, _) = agreed(&state.bases, key);
    let here = state
        .scanned
        .found
        .get(key)
        .map(|found| Here {
            hash: found.hash,
            modified_millis: found.stamp.millis(),
        })
        .filter(|here| agreed.is_some() || here.hash != BlobHash::of(b""));
    let entry = state.log.get(key);
    let log = match entry.map(|entry| entry.content) {
        Some(FileContent::Stored(blob)) => Log::Stored {
            hash: blob.hash,
            at_millis: entry.map_or(0, |entry| entry.at.wall_millis()),
        },
        Some(FileContent::TooLarge { .. }) => Log::TooLarge,
        Some(FileContent::Removed) | None => Log::Absent,
    };
    let base = match entry.and_then(|entry| passed_over(&state.bases, key, entry, this)) {
        Some(sent) => state
            .past
            .get(key)
            .and_then(|past| last_in_common(past, sent, this)),
        None => agreed,
    };
    Versions { here, log, base }
}

/// The version of the file at `key` this Machine last agreed on with the
/// log, as `bases` keeps it, and whether this Machine made and sent it.
fn agreed(bases: &BTreeMap<String, String>, key: &Key) -> (Option<BlobHash>, bool) {
    let saved = bases.get(&key.text());
    (
        saved.and_then(|saved| saved.trim_end_matches(SENT_HERE).parse().ok()),
        saved.is_some_and(|saved| saved.ends_with(SENT_HERE)),
    )
}

/// The version `this` Machine sent of the file at `key`, by `bases`, when
/// `entry`, the log's newest one, is another Machine's and wasn't made from
/// it directly, so that the two may have been made apart. `None` otherwise.
fn passed_over(
    bases: &BTreeMap<String, String>,
    key: &Key,
    entry: &ProjectFileEntry,
    this: MachineId,
) -> Option<BlobHash> {
    let (agreed, sent_here) = agreed(bases, key);
    let sent = agreed.filter(|_| sent_here);
    let apart = entry.machine != this
        && entry.base != sent
        && held(entry) != sent
        && !matches!(entry.content, FileContent::TooLarge { .. });
    sent.filter(|_| apart)
}

/// What the file held in `version`, or `None` when it wasn't there or was
/// too large to send.
fn held(version: &ProjectFileEntry) -> Option<BlobHash> {
    match version.content {
        FileContent::Stored(blob) => Some(blob.hash),
        FileContent::TooLarge { .. } | FileContent::Removed => None,
    }
}

/// What the file held in the last version that both `sent`, which `this`
/// Machine made, and the log's newest one come from. `past` is every version
/// the log has, the newest first. `None` when they have none in common or it
/// held nothing.
///
/// Going by the version the newest one was made from isn't enough. A Machine
/// that saved twice made its second version from its first, which this one
/// never had, and what the first added would read as removed here.
fn last_in_common(past: &[ProjectFileEntry], sent: BlobHash, this: MachineId) -> Option<BlobHash> {
    let sent = past
        .iter()
        .position(|version| version.machine == this && held(version) == Some(sent))?;
    let behind_sent: BTreeSet<usize> = line_of(past, sent).collect();
    line_of(past, 0)
        .find(|version| behind_sent.contains(version))
        .and_then(|version| held(&past[version]))
}

/// Where in `past`, which has the newest version first, the version at
/// `from` is, then the one it was made from, and so on to the first.
fn line_of(past: &[ProjectFileEntry], from: usize) -> impl Iterator<Item = usize> {
    iter::successors((from < past.len()).then_some(from), |&version| {
        let older = version + 1;
        past[older..]
            .iter()
            .position(|candidate| held(candidate) == past[version].base)
            .map(|steps| older + steps)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};

    use concierge_core::MachineId;
    use concierge_event::{BlobHash, BlobRef, FileContent, Hlc, ProjectFile, ProjectFileRoot};
    use concierge_store::ProjectFileEntry;
    use uuid::Uuid;

    use super::scan::{Found, Key, Scanned};
    use super::{SENT_HERE, State, versions};
    use crate::sync::files::disk::Stamp;
    use crate::sync::files::merge::Log;

    const THIS: MachineId = MachineId::from_uuid(Uuid::from_u128(1));
    const OTHER: MachineId = MachineId::from_uuid(Uuid::from_u128(2));

    fn hash(text: &str) -> BlobHash {
        BlobHash::of(text.as_bytes())
    }

    fn found(text: &str) -> Found {
        Found {
            stamp: Stamp {
                size: text.len() as u64,
                mtime_nanos: 5_000_000,
            },
            hash: hash(text),
            cached: None,
        }
    }

    /// A version of `CLAUDE.md` that `machine` sent at `at`, holding `text`,
    /// or nothing for a removal, made from `base`.
    fn version(
        machine: MachineId,
        at: u64,
        text: Option<&str>,
        base: Option<&str>,
    ) -> ProjectFileEntry {
        ProjectFileEntry {
            file: ProjectFile {
                root: ProjectFileRoot::Directory,
                path: "CLAUDE.md".into(),
            },
            content: text.map_or(FileContent::Removed, |text| {
                FileContent::Stored(BlobRef {
                    hash: hash(text),
                    size: text.len() as u64,
                    seal: None,
                })
            }),
            base: base.map(hash),
            machine,
            at: Hlc::new(at, 0),
        }
    }

    /// `CLAUDE.md` as this Machine sent `sent`, has `here` now, and the log
    /// has `past`, the newest first.
    fn state(sent: &str, here: Option<&str>, past: Vec<ProjectFileEntry>) -> State {
        let key = Key::directory("CLAUDE.md");
        let mut scanned = Scanned::default();
        if let Some(here) = here {
            scanned.found.insert(key.clone(), found(here));
        }
        State {
            log: HashMap::from([(key.clone(), past[0].clone())]),
            bases: BTreeMap::from([(key.text(), format!("{}{SENT_HERE}", hash(sent)))]),
            scanned,
            past: HashMap::from([(key, past)]),
        }
    }

    /// The base of `CLAUDE.md` in `state`, on this Machine.
    fn base(state: &State) -> Option<BlobHash> {
        versions(state, &Key::directory("CLAUDE.md"), THIS).base
    }

    #[test]
    fn a_version_sent_here_that_the_log_didnt_build_on_is_merged_from_what_the_log_did_build_on() {
        let state = state(
            "Y",
            Some("Y, and a line"),
            vec![
                version(OTHER, 3, Some("Z"), Some("X")),
                version(THIS, 2, Some("Y"), Some("X")),
                version(THIS, 1, Some("X"), None),
            ],
        );

        assert_eq!(base(&state), Some(hash("X")));
        assert!(matches!(
            versions(&state, &Key::directory("CLAUDE.md"), THIS).log,
            Log::Stored { .. }
        ));
    }

    #[test]
    fn versions_sent_one_after_the_other_are_merged_from_the_last_one_both_machines_had() {
        let apart = state(
            "Y",
            Some("Y"),
            vec![
                version(OTHER, 4, Some("Z2"), Some("Z1")),
                version(OTHER, 3, Some("Z1"), Some("X")),
                version(THIS, 2, Some("Y"), Some("X")),
                version(THIS, 1, Some("X"), None),
            ],
        );
        let built_on = state(
            "Y",
            Some("Y, and a line"),
            vec![
                version(OTHER, 4, Some("Z2"), Some("Z1")),
                version(OTHER, 3, Some("Z1"), Some("Y")),
                version(THIS, 2, Some("Y"), Some("X")),
            ],
        );

        assert_eq!(base(&apart), Some(hash("X")));
        assert_eq!(base(&built_on), Some(hash("Y")));
    }

    #[test]
    fn a_version_whose_text_came_back_later_isnt_taken_for_the_one_in_common() {
        let state = state(
            "Y",
            Some("Y"),
            vec![
                version(OTHER, 5, Some("Z"), Some("X")),
                version(OTHER, 4, Some("X"), Some("Y")),
                version(THIS, 3, Some("Y"), Some("X")),
                version(THIS, 1, Some("X"), None),
            ],
        );

        assert_eq!(base(&state), Some(hash("Y")));
    }

    #[test]
    fn versions_that_come_from_none_in_common_have_no_base() {
        let state = state(
            "Y",
            Some("Y"),
            vec![
                version(OTHER, 2, Some("Z"), None),
                version(THIS, 1, Some("Y"), None),
            ],
        );

        assert_eq!(base(&state), None);
    }

    #[test]
    fn a_version_the_log_built_on_stays_the_base() {
        let state = state(
            "Y",
            Some("Y, and a line"),
            vec![version(OTHER, 2, Some("Z"), Some("Y"))],
        );

        assert_eq!(base(&state), Some(hash("Y")));
    }

    #[test]
    fn a_version_this_machine_wrote_itself_is_never_a_late_one() {
        let state = state("Y", Some("Y"), vec![version(THIS, 2, Some("Z"), Some("X"))]);

        assert_eq!(base(&state), Some(hash("Y")));
    }
}
