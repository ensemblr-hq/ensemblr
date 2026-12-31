//! Reading the package the target holds (ADR 0194): its hash, then two
//! passes. The first takes out the git bundle and `state.json`, which tell
//! what the second needs; the second puts `.context/` and the transcripts
//! where they go. Blocking: callers run it off the async threads.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, Write as _};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use ensemblr_core::session::HarnessId;
use ensemblr_core::{SessionId, Workspace};
use ensemblr_protocol::{BlobHash, MoveFailure};
use sha2::{Digest as _, Sha256};

use super::created::Placed;
use super::failed;
use super::place::{destination, place_at};
use crate::config::Homes;
use crate::moves::pack::{Kind, PackError, Reader};
use crate::moves::state::MovedState;

/// The most `state.json` may be: events and rows as text, far more than
/// any Workspace has.
const STATE_MOST: u64 = 256 * 1024 * 1024;

/// What the first pass found.
#[derive(Debug)]
pub(super) struct Opened {
    /// The git bundle, in the staging directory.
    pub(super) bundle: PathBuf,
    /// `state.json`, read.
    pub(super) state: MovedState,
}

/// A package that doesn't read, for `error`, as the Move's failure.
fn unreadable(error: &PackError) -> MoveFailure {
    tracing::warn!(%error, "a Move package didn't read");
    failed(format!("the package doesn't read: {error}"))
}

/// The disk failure `error` on `what`, logged, as the Move's.
fn disk(error: &io::Error, what: &Path) -> MoveFailure {
    tracing::warn!(%error, path = %what.display(), "a Move couldn't use a file");
    failed(format!("couldn't use {}", what.display()))
}

/// The SHA-256 of the file at `path`.
///
/// # Errors
///
/// The disk's, as a refusal.
pub(super) fn hash_of(path: &Path) -> Result<BlobHash, MoveFailure> {
    let mut file = File::open(path).map_err(|error| disk(&error, path))?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher).map_err(|error| disk(&error, path))?;
    Ok(BlobHash(format!("{:x}", hasher.finalize())))
}

/// First pass over the package at `package`: the bundle into `staging`, and
/// `state.json`. The package must hold both, and only one of each.
///
/// # Errors
///
/// A refusal naming what is wrong with the package or the disk.
pub(super) fn first_pass(package: &Path, staging: &Path) -> Result<Opened, MoveFailure> {
    let file = File::open(package).map_err(|error| disk(&error, package))?;
    let mut reader = Reader::new(BufReader::new(file)).map_err(|error| unreadable(&error))?;
    let bundle = staging.join("bundle");
    let (mut have_bundle, mut state) = (false, None);
    while let Some(record) = reader.next_record().map_err(|error| unreadable(&error))? {
        match record.kind {
            Kind::Bundle if record.name == "bundle" => {
                let mut out = File::create(&bundle).map_err(|error| disk(&error, &bundle))?;
                reader
                    .copy_body(&mut out)
                    .map_err(|error| unreadable(&error))?;
                out.flush().map_err(|error| disk(&error, &bundle))?;
                have_bundle = true;
            }
            Kind::State if record.name == "state.json" => {
                if record.len > STATE_MOST {
                    return Err(failed("state.json is far too large"));
                }
                let mut bytes = Vec::new();
                reader
                    .copy_body(&mut bytes)
                    .map_err(|error| unreadable(&error))?;
                state = Some(
                    serde_json::from_slice::<MovedState>(&bytes)
                        .map_err(|error| failed(format!("state.json doesn't read: {error}")))?,
                );
            }
            _ => {}
        }
    }
    match (have_bundle, state) {
        (true, Some(state)) => Ok(Opened { bundle, state }),
        _ => Err(failed("the package lacks its bundle or its state.json")),
    }
}

/// How a Session's transcripts are placed: its Harness and the id that
/// Harness knows its conversation by.
pub(super) type Plans = HashMap<SessionId, (HarnessId, ensemblr_base::SessionId)>;

/// The Harness and conversation id of each of `workspace`'s Sessions that has
/// both.
pub(super) fn plans(workspace: &Workspace) -> Plans {
    workspace
        .sessions
        .iter()
        .filter_map(|(id, record)| {
            let conversation = record.harness_session?.to_base();
            Some((*id, (record.harness, conversation)))
        })
        .collect()
}

/// Where the second pass puts things.
pub(super) struct Targets<'a> {
    /// The new worktree.
    pub(super) worktree: &'a Path,
    /// Where each Harness keeps its files.
    pub(super) homes: &'a Homes,
    /// How to place each Session's transcripts.
    pub(super) plans: &'a Plans,
    /// Where the copy of a replaced transcript goes.
    pub(super) staging: &'a Path,
}

/// Second pass over the package at `package`: `.context/` into `targets`'
/// worktree, each transcript where its Harness looks for it. `before` is told
/// of each transcript before it is touched, so the ledger can undo it.
///
/// A link where `.context` belongs is never followed, since a repository may
/// commit one.
///
/// # Errors
///
/// A refusal naming what is wrong with the package or the disk, two
/// `.context/` names the disk takes for one included.
pub(super) fn second_pass(
    package: &Path,
    targets: &Targets<'_>,
    mut before: impl FnMut(&Placed) -> Result<(), MoveFailure>,
) -> Result<(), MoveFailure> {
    let file = File::open(package).map_err(|error| disk(&error, package))?;
    let mut reader = Reader::new(BufReader::new(file)).map_err(|error| unreadable(&error))?;
    let context = crate::context_files::dir_inside(targets.worktree, Path::new(".context"), 0o755)
        .map_err(|error| disk(&error, &targets.worktree.join(".context")))?;
    let mut replaced = 0_u32;
    let mut arrived: HashMap<(u64, u64), String> = HashMap::new();
    while let Some(record) = reader.next_record().map_err(|error| unreadable(&error))? {
        match record.kind {
            Kind::Context => {
                let dest = context.join(&record.name);
                if let Some(first) = file_id(&dest)?.and_then(|id| arrived.get(&id)) {
                    return Err(collision(first, &record.name));
                }
                place_at(&context, &dest, record.mode, |out| {
                    reader.copy_body(out).map(|_| ())
                })
                .map_err(|error: PackError| unreadable(&error))?;
                let id = file_id(&dest)?
                    .ok_or_else(|| disk(&io::Error::from(io::ErrorKind::NotFound), &dest))?;
                arrived.insert(id, record.name);
            }
            Kind::Transcript => {
                let Some((root, dest)) = transcript_place(targets, &record.name) else {
                    continue;
                };
                let backup = targets.staging.join(format!("replaced-{replaced}"));
                replaced += 1;
                put_transcript(
                    &mut reader,
                    record.mode,
                    (&root, &dest),
                    backup,
                    &mut before,
                )?;
            }
            Kind::Bundle | Kind::State => {}
        }
    }
    Ok(())
}

/// Puts the transcript whose body `reader` is at in the file `dest` under
/// `root`, with `mode`. What was there is copied to `backup`, once `before`
/// was told of both.
///
/// Its folders are checked and it is opened before it is journaled: a link
/// among them or a pipe there is refused now, not met again by a Discard
/// that can't put it back.
///
/// # Errors
///
/// `before`'s, or a refusal naming what is wrong with the package or the
/// disk.
fn put_transcript(
    reader: &mut Reader<BufReader<File>>,
    mode: u32,
    (root, dest): (&Path, &Path),
    backup: PathBuf,
    before: &mut impl FnMut(&Placed) -> Result<(), MoveFailure>,
) -> Result<(), MoveFailure> {
    super::place::directories(root, dest).map_err(|error| disk(&error, dest))?;
    let existing = match crate::context_files::open_plain(dest) {
        Ok(file) => Some(file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(disk(&error, dest)),
    };
    let placed = Placed {
        dest: dest.to_owned(),
        had: existing.is_some(),
        backup,
    };
    before(&placed)?;
    if let Some(mut input) = existing {
        super::created::backup(&placed, &mut input).map_err(|error| disk(&error, dest))?;
    }
    place_at(root, dest, mode, |out| reader.copy_body(out).map(|_| ()))
        .map_err(|error: PackError| unreadable(&error))?;
    Ok(())
}

/// The device and inode of what is at `path`, the same for two names the disk
/// takes for one; `None` for nothing there.
///
/// # Errors
///
/// The disk's, as a refusal, when it can't say what is there.
fn file_id(path: &Path) -> Result<Option<(u64, u64)>, MoveFailure> {
    match std::fs::symlink_metadata(path) {
        Ok(found) => Ok(Some((found.dev(), found.ino()))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(disk(&error, path)),
    }
}

/// The refusal of `second`, which this disk takes for `first`, both in
/// `.context/`, logged.
fn collision(first: &str, second: &str) -> MoveFailure {
    tracing::warn!(
        first,
        second,
        "a Move's disk takes two .context names for one"
    );
    MoveFailure::NamesCollide {
        first: format!(".context/{first}"),
        second: format!(".context/{second}"),
    }
}

/// The root and the file a transcript record of `name`, `<session>/<rest>`,
/// goes to; `None` for a Session this Move doesn't place.
fn transcript_place(targets: &Targets<'_>, name: &str) -> Option<(PathBuf, PathBuf)> {
    let (session, rest) = name.split_once('/')?;
    let session: SessionId = session.parse().ok()?;
    let (harness, conversation) = targets
        .plans
        .values()
        .find(|(_, conversation)| conversation.uuid() == session.uuid())?;
    let (dest, root) = destination(
        targets.homes,
        *harness,
        *conversation,
        targets.worktree,
        rest,
    )?;
    Some((root, dest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::pack::Writer;

    fn package(directory: &Path, with_bundle: bool) -> PathBuf {
        let path = directory.join("package");
        let mut writer = Writer::new(File::create(&path).unwrap()).unwrap();
        if with_bundle {
            writer
                .add_bytes(Kind::Bundle, "bundle", 0o600, b"BUNDLE")
                .unwrap();
        }
        writer
            .add_bytes(
                Kind::State,
                "state.json",
                0o600,
                br#"{"events":[],"rows":{"timeline":[],"branch_points":[],"session_allowances":[],"session_connectors":[],"queued_messages":[],"comment_positions":[]}}"#,
            )
            .unwrap();
        writer
            .add_bytes(Kind::Context, "notes/a.md", 0o644, b"context")
            .unwrap();
        writer.finish().unwrap();
        path
    }

    #[test]
    fn the_first_pass_takes_the_bundle_and_the_state_and_wants_both() {
        let directory = tempfile::tempdir().unwrap();
        let staging = directory.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        let opened = first_pass(&package(directory.path(), true), &staging).unwrap();
        assert_eq!(std::fs::read(opened.bundle).unwrap(), b"BUNDLE");
        assert_eq!(opened.state.events, []);
        assert!(opened.state.bundle.is_none());

        let lacking = tempfile::tempdir().unwrap();
        assert!(first_pass(&package(lacking.path(), false), &staging).is_err());
    }

    #[test]
    fn the_second_pass_puts_context_in_the_worktree_and_the_hash_is_the_files() {
        let directory = tempfile::tempdir().unwrap();
        let worktree = directory.path().join("worktree");
        let staging = directory.path().join("staging");
        std::fs::create_dir_all(&worktree).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        let path = package(directory.path(), true);
        let homes = Homes {
            home: directory.path().join("home"),
            codex: directory.path().join("codex"),
            pi: directory.path().join("pi"),
            muse: directory.path().join("muse"),
        };
        let plans = Plans::new();
        second_pass(
            &path,
            &Targets {
                worktree: &worktree,
                homes: &homes,
                plans: &plans,
                staging: &staging,
            },
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(
            std::fs::read(worktree.join(".context/notes/a.md")).unwrap(),
            b"context"
        );
        let bytes = std::fs::read(&path).unwrap();
        let expected = format!("{:x}", Sha256::digest(&bytes));
        assert_eq!(hash_of(&path).unwrap(), BlobHash(expected));
    }

    #[test]
    fn a_context_link_in_the_worktree_is_refused_and_nothing_lands_outside() {
        let directory = tempfile::tempdir().unwrap();
        let (worktree, outside, staging) = (
            directory.path().join("worktree"),
            directory.path().join("outside"),
            directory.path().join("staging"),
        );
        for dir in [&worktree, &outside, &staging] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::os::unix::fs::symlink(&outside, worktree.join(".context")).unwrap();
        let homes = Homes {
            home: directory.path().join("home"),
            codex: directory.path().join("codex"),
            pi: directory.path().join("pi"),
            muse: directory.path().join("muse"),
        };
        let plans = Plans::new();
        let targets = Targets {
            worktree: &worktree,
            homes: &homes,
            plans: &plans,
            staging: &staging,
        };
        let path = package(directory.path(), true);
        assert!(second_pass(&path, &targets, |_| Ok(())).is_err());
        assert!(super::super::keep_context_out_of_git(&worktree).is_err());
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
    }

    #[test]
    fn a_transcript_under_a_linked_folder_is_refused_before_it_is_journaled() {
        let directory = tempfile::tempdir().unwrap();
        let (worktree, outside, staging) = (
            directory.path().join("worktree"),
            directory.path().join("outside"),
            directory.path().join("staging"),
        );
        for dir in [&worktree, &outside, &staging] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(outside.join("a.jsonl"), b"not this Move's").unwrap();
        let homes = Homes {
            home: directory.path().join("home"),
            codex: directory.path().join("codex"),
            pi: directory.path().join("pi"),
            muse: directory.path().join("muse"),
        };
        let conversation = ensemblr_base::SessionId::from_uuid(uuid::Uuid::now_v7());
        let entry = ensemblr_sandbox::claude_projects_entry(&homes.home, &worktree);
        std::fs::create_dir_all(entry.join(conversation.to_string())).unwrap();
        std::os::unix::fs::symlink(&outside, entry.join(format!("{conversation}/sub"))).unwrap();
        let session = SessionId::from_uuid(conversation.uuid());
        let plans = Plans::from([(session, (HarnessId::ClaudeCode, conversation))]);
        let path = directory.path().join("package");
        let mut writer = Writer::new(File::create(&path).unwrap()).unwrap();
        let name = format!("{conversation}/{conversation}/sub/a.jsonl");
        writer
            .add_bytes(Kind::Transcript, &name, 0o600, b"{}\n")
            .unwrap();
        writer.finish().unwrap();
        let targets = Targets {
            worktree: &worktree,
            homes: &homes,
            plans: &plans,
            staging: &staging,
        };
        let mut journaled = 0;
        let placed = second_pass(&path, &targets, |_| {
            journaled += 1;
            Ok(())
        });
        assert!(placed.is_err());
        assert_eq!(journaled, 0, "nothing for a Discard to put back");
        assert_eq!(
            std::fs::read(outside.join("a.jsonl")).unwrap(),
            b"not this Move's"
        );
    }

    #[test]
    fn two_context_names_the_disk_takes_for_one_are_refused_not_merged() {
        let directory = tempfile::tempdir().unwrap();
        let worktree = directory.path().join("worktree");
        std::fs::create_dir_all(&worktree).unwrap();
        let path = directory.path().join("package");
        let mut writer = Writer::new(File::create(&path).unwrap()).unwrap();
        for (name, body) in [("A.md", "upper"), ("a.md", "lower")] {
            writer
                .add_bytes(Kind::Context, name, 0o644, body.as_bytes())
                .unwrap();
        }
        writer.finish().unwrap();
        let homes = Homes {
            home: directory.path().join("home"),
            codex: directory.path().join("codex"),
            pi: directory.path().join("pi"),
            muse: directory.path().join("muse"),
        };

        let placed = second_pass(
            &path,
            &Targets {
                worktree: &worktree,
                homes: &homes,
                plans: &Plans::new(),
                staging: directory.path(),
            },
            |_| Ok(()),
        );

        let read = |name: &str| std::fs::read_to_string(worktree.join(".context").join(name));
        assert_eq!(read("A.md").unwrap(), "upper");
        match placed {
            Ok(()) => assert_eq!(read("a.md").unwrap(), "lower", "both arrived whole"),
            Err(failure) => assert_eq!(
                failure,
                MoveFailure::NamesCollide {
                    first: ".context/A.md".to_owned(),
                    second: ".context/a.md".to_owned(),
                }
            ),
        }
    }

    #[test]
    fn a_disk_that_cannot_say_what_is_there_is_a_failure_not_an_empty_place() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("file");
        assert_eq!(file_id(&file), Ok(None));
        std::fs::write(&file, "x").unwrap();
        assert!(matches!(file_id(&file), Ok(Some(_))));
        assert!(file_id(&file.join("below")).is_err());
    }
}
