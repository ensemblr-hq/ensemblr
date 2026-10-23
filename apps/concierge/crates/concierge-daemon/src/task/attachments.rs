//! Attachments: files the user adds to a message (ADR 0026).
//!
//! The daemon copies each into `attachments/` in the Task's Scratch, which
//! every Access level reaches, so Claude can read it whatever the level,
//! and tells Claude where the copies are. The Outputs scan leaves that
//! directory out: an Attachment is the user's file, not one the Task made.
//!
//! The daemon runs outside the sandbox and the Scratch is the sandbox's
//! to write, so nothing here follows a link there. The sandbox shows
//! `attachments/` read-only (`concierge_sandbox::ATTACHMENTS`), and the
//! copies are made relative to the directory opened without following a
//! link, so a link put in its place is refused rather than written
//! through. Each file the user picked is opened once, without waiting on
//! a FIFO, and checked and copied through that one handle (`source`).

mod kept;
mod links;
mod source;

use std::fs::{self, DirBuilder, File};
use std::io::{self, ErrorKind, Read};
use std::os::fd::OwnedFd;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use concierge_core::TaskId;
use concierge_protocol::{Failure, FailureKind};
use rustix::fs::{AtFlags, Mode, OFlags};
use rustix::io::Errno;
use tokio::sync::oneshot;

use crate::registry::Registry;
use kept::Kept;
use source::{Scratches, Source, open_source};

/// The directory in a Scratch that holds Attachments.
pub(crate) const DIRECTORY: &str = concierge_sandbox::ATTACHMENTS;

/// The most Attachments one message takes.
pub(crate) const MAX_COUNT: usize = 20;

/// The largest file one Attachment can be.
pub(crate) const MAX_BYTES: u64 = 50 * 1024 * 1024;

/// How many numbered names a copy tries before giving up.
const MAX_SUFFIX: u32 = 1000;

/// How a directory on the way to a copy is opened: never through a link.
const DIRECTORY_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// Checks every file in `files`, then copies each into the Attachments
/// directory of `task`'s Scratch: [`copy_into`], with what Concierge keeps
/// out of `task`'s reach.
pub(crate) async fn copy_in(
    registry: &Registry,
    task: TaskId,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>, Failure> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let kept = kept::for_task(registry, task).await?;
    let layout = &registry.shared.layout;
    copy_into(&layout.scratch(task), &layout.scratches(), kept, files).await
}

/// Checks every file in `files`, then copies each into the Attachments
/// directory of `scratch`, keeping its name and numbering it when a file
/// of that name is already there. Returns the copies, in order.
/// `scratches` is the directory every Task's Scratch is in: a file the
/// user picked in one is reached without following a link. A file reached
/// through a link anywhere else is refused if it is one `kept` keeps out.
///
/// Nothing is copied unless every file passes, and a copy that fails
/// halfway removes the ones made before it. The error is a message for
/// the user. The copying runs on a blocking thread; if the caller stops
/// waiting, the copies it made are removed.
async fn copy_into(
    scratch: &Path,
    scratches: &Path,
    kept: Kept,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>, Failure> {
    if files.len() > MAX_COUNT {
        return Err(refused(format!(
            "A message can have at most {MAX_COUNT} attachments; this one has {}.",
            files.len()
        )));
    }
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let scratch = scratch.to_owned();
    let scratches = scratches.to_owned();
    let files = files.to_vec();
    let (sender, receiver) = oneshot::channel();
    tokio::task::spawn_blocking(move || {
        // Nobody waits for the copies any more: the request was dropped.
        if let Err(Ok(copies)) = sender.send(copy_all(&scratch, &scratches, &kept, &files)) {
            remove_now(&copies);
        }
    });
    receiver.await.map_err(|_| {
        Failure::new(
            FailureKind::Internal,
            "Copying the attachments stopped before it finished.",
        )
    })?
}

/// Removes copies a message that failed won't use.
pub(crate) async fn remove(copies: &[PathBuf]) {
    for copy in copies {
        if let Err(error) = tokio::fs::remove_file(copy).await {
            warn_unremoved(copy, &error);
        }
    }
}

/// [`remove`], on a thread that may block.
fn remove_now(copies: &[PathBuf]) {
    for copy in copies {
        if let Err(error) = fs::remove_file(copy) {
            warn_unremoved(copy, &error);
        }
    }
}

fn warn_unremoved(copy: &Path, error: &io::Error) {
    tracing::warn!(%error, copy = %copy.display(), "couldn't remove an unused attachment");
}

/// What Claude is told: the user's `text`, then where the copies are.
pub(crate) fn message_for_claude(text: &str, copies: &[PathBuf]) -> String {
    if copies.is_empty() {
        return text.to_owned();
    }
    let mut message = text.to_owned();
    if !message.is_empty() {
        message.push_str("\n\n");
    }
    message.push_str(
        "The user attached these files. They are copies in this task's scratch directory:",
    );
    for copy in copies {
        message.push_str("\n- ");
        message.push_str(&copy.display().to_string());
    }
    message
}

/// [`copy_into`]'s work, once there is at least one file.
fn copy_all(
    scratch: &Path,
    scratches: &Path,
    kept: &Kept,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>, Failure> {
    let scratches = Scratches::new(scratches);
    let sources = files
        .iter()
        .map(|file| open_source(file, &scratches, kept))
        .collect::<Result<Vec<_>, _>>()?;
    let target = scratch.join(DIRECTORY);
    let directory = open_directory(scratch, &target)?;
    let mut names: Vec<String> = Vec::with_capacity(sources.len());
    for source in &sources {
        match copy_one(source, &directory, &target) {
            Ok(name) => names.push(name),
            Err(failure) => {
                for name in &names {
                    unlink(&directory, &target, name);
                }
                return Err(failure);
            }
        }
    }
    Ok(names.iter().map(|name| target.join(name)).collect())
}

/// Opens the Attachments directory `target` in `scratch`, making either
/// when it isn't there, without following a link in place of either.
fn open_directory(scratch: &Path, target: &Path) -> Result<OwnedFd, Failure> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(scratch)
        .map_err(|error| failed(scratch, &error))?;
    let scratch_handle = rustix::fs::open(scratch, DIRECTORY_FLAGS, Mode::empty())
        .map_err(|errno| unopened(scratch, errno))?;
    match rustix::fs::mkdirat(&scratch_handle, DIRECTORY, Mode::RWXU) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(errno) => return Err(failed(target, &errno.into())),
    }
    rustix::fs::openat(&scratch_handle, DIRECTORY, DIRECTORY_FLAGS, Mode::empty())
        .map_err(|errno| unopened(target, errno))
}

/// Why the directory `path` didn't open without following a link. `ELOOP`
/// says it's a link, `ENOTDIR` something else that isn't a directory.
fn unopened(path: &Path, errno: Errno) -> Failure {
    if errno == Errno::LOOP || errno == Errno::NOTDIR {
        replaced(path)
    } else {
        failed(path, &errno.into())
    }
}

/// Copies `source` into `directory`, `target` on disk, as its name, or as
/// its name numbered when that is taken, and returns the name it took.
/// Never more than [`MAX_BYTES`], even from a file that grows while it is
/// copied.
fn copy_one(source: &Source, directory: &OwnedFd, target: &Path) -> Result<String, Failure> {
    let (name, mut copy) = create(directory, target, &source.name)?;
    let mut reading = (&source.file).take(MAX_BYTES + 1);
    let outcome = match io::copy(&mut reading, &mut copy) {
        Ok(length) if length <= MAX_BYTES => return Ok(name),
        Ok(_) => Err(refused(format!(
            "{} grew past {} MB while it was attached.",
            source.path.display(),
            MAX_BYTES / (1024 * 1024)
        ))),
        Err(error) => Err(failed(&source.path, &error)),
    };
    drop(copy);
    unlink(directory, target, &name);
    outcome
}

/// Creates the file for a copy of `name` in `directory`: `name` itself,
/// or `name` with `-2`, `-3` and so on before its extension. A link at a
/// name counts as taken, and is never followed.
fn create(directory: &OwnedFd, target: &Path, name: &str) -> Result<(String, File), Failure> {
    let flags = OFlags::WRONLY
        | OFlags::CREATE
        | OFlags::EXCL
        | OFlags::NOFOLLOW
        | OFlags::NOCTTY
        | OFlags::CLOEXEC;
    for number in 1..=MAX_SUFFIX {
        let numbered = numbered(name, number);
        match rustix::fs::openat(directory, numbered.as_str(), flags, Mode::RUSR | Mode::WUSR) {
            Ok(file) => return Ok((numbered, File::from(file))),
            Err(Errno::EXIST) => {}
            Err(errno) => return Err(failed(&target.join(&numbered), &errno.into())),
        }
    }
    Err(refused(format!(
        "The Task already has too many attachments named {name}."
    )))
}

/// Removes the copy `name` from `directory`, `target` on disk.
fn unlink(directory: &OwnedFd, target: &Path, name: &str) {
    if let Err(errno) = rustix::fs::unlinkat(directory, name, AtFlags::empty()) {
        warn_unremoved(&target.join(name), &errno.into());
    }
}

/// `name` for the `number`th copy: as it is for the first, `report-2.pdf`
/// for the second.
fn numbered(name: &str, number: u32) -> String {
    if number == 1 {
        return name.to_owned();
    }
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => format!("{stem}-{number}.{extension}"),
        _ => format!("{name}-{number}"),
    }
}

fn refused(message: String) -> Failure {
    Failure::new(FailureKind::InvalidRequest, message)
}

fn too_large(file: &Path) -> Failure {
    refused(format!(
        "{} is larger than {} MB, the most an attachment can be.",
        file.display(),
        MAX_BYTES / (1024 * 1024)
    ))
}

/// The Scratch, or the Attachments directory in it, is a link or a file:
/// something the Task ran put it there.
fn replaced(path: &Path) -> Failure {
    refused(format!(
        "{} isn't a folder any more, so nothing was attached. Something the Task ran may have \
         replaced it; remove it, then attach the files again.",
        path.display()
    ))
}

fn failed(path: &Path, error: &io::Error) -> Failure {
    let what = match error.kind() {
        ErrorKind::NotFound => "isn't there".to_owned(),
        ErrorKind::PermissionDenied => "can't be read: permission denied".to_owned(),
        _ => format!("couldn't be attached: {error}"),
    };
    Failure::new(
        FailureKind::InvalidRequest,
        format!("{} {what}.", path.display()),
    )
}

#[cfg(test)]
mod tests;
