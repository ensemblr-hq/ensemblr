//! The relay's directory, treated as what the sandbox under it may write.
//!
//! Concierge keeps it in the Task's own Codex state directory, so anything
//! the Task runs can rename, replace or plant what is inside. The daemon
//! holds the directory open and reaches each entry relative to that handle,
//! follows no link, never waits to open one, accepts only the types the
//! script makes and removes only the names the script uses.

use std::fs::{File, Permissions};
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use nix::sys::stat::Mode;
use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, CWD, Dir, FileType, Mode as FileMode, OFlags, openat, statat, unlinkat};
use tokio::net::unix::pipe;

/// The FIFO the script posts each call's directory to.
pub(super) const QUEUE: &str = "q";
/// Each call's FIFO for the answer, in its own directory.
pub(super) const ANSWER: &str = "a";
/// Each call's hook input, in its own directory.
pub(super) const REQUEST: &str = "r";
/// What each call's directory is named after.
pub(super) const CALL_PREFIX: &str = "c.";
/// The largest hook input read; a bigger one is refused.
pub(super) const MAX_REQUEST: u64 = 16 * 1024 * 1024;
/// The most entries the clean-up looks at, so a directory filled on purpose
/// can't hold it up for long.
const MAX_CLEARED: usize = 4096;
/// Opens a directory and nothing else, following no link.
const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
/// Follows no link and never waits for the other end of a FIFO.
const NO_WAIT: OFlags = OFlags::NOFOLLOW
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// One session's relay directory, held open.
#[derive(Debug)]
pub(super) struct RelayDir {
    path: PathBuf,
    root: OwnedFd,
}

/// One call's directory, held open from the moment it is read.
#[derive(Debug)]
pub(super) struct CallDir {
    relay: Arc<RelayDir>,
    name: String,
    handle: OwnedFd,
}

impl RelayDir {
    /// Makes a private relay directory with its queue, in `parent` or else in
    /// the temporary directory, and returns it.
    ///
    /// # Errors
    ///
    /// When it can't be made or opened, or its path can't be quoted for a
    /// shell.
    pub(super) fn create(parent: Option<&Path>) -> io::Result<Self> {
        let mut builder = tempfile::Builder::new();
        builder
            .prefix("ensemblr-codex-gate-")
            .permissions(Permissions::from_mode(0o700));
        let made = match parent {
            Some(parent) => builder.tempdir_in(parent)?,
            None => builder.tempdir()?,
        };
        let quotable = made
            .path()
            .to_str()
            .is_some_and(|path| !path.contains(['\'', '\\', '\n']));
        if !quotable {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "the gate's directory can't be quoted for a shell",
            ));
        }
        nix::unistd::mkfifo(&made.path().join(QUEUE), Mode::S_IRUSR | Mode::S_IWUSR)?;
        let root = openat(CWD, made.path(), DIRECTORY, FileMode::empty())?;
        Ok(Self {
            path: made.keep(),
            root,
        })
    }

    /// The path the script is given.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// The queue's two ends: the one the session reads, and one held open so
    /// the queue never reads as ended between calls.
    ///
    /// # Errors
    ///
    /// When the queue is no longer the FIFO it was made as.
    pub(super) fn open_queue(&self) -> io::Result<(pipe::Receiver, pipe::Sender)> {
        let receiver = pipe::Receiver::from_file(self.queue_end(OFlags::RDONLY)?)?;
        let keep_open = pipe::Sender::from_file(self.queue_end(OFlags::WRONLY)?)?;
        Ok((receiver, keep_open))
    }

    /// Opens one end of the queue, for reading or writing as `access` says.
    ///
    /// # Errors
    ///
    /// When there is no queue to open.
    fn queue_end(&self, access: OFlags) -> io::Result<File> {
        let handle = openat(&self.root, QUEUE, access | NO_WAIT, FileMode::empty())?;
        Ok(File::from(handle))
    }

    /// Opens the call directory `name`, which has to be a directory of this
    /// one and not a link to one.
    ///
    /// # Errors
    ///
    /// When there is no such directory.
    pub(super) fn call(self: &Arc<Self>, name: &str) -> io::Result<CallDir> {
        let handle = openat(&self.root, name, DIRECTORY, FileMode::empty())?;
        Ok(CallDir {
            relay: Arc::clone(self),
            name: name.to_owned(),
            handle,
        })
    }

    /// Removes the answer FIFO of the call `name` without opening a file,
    /// which tells its script to stop waiting and refuse the call. A `name`
    /// that is no directory of this one is left alone.
    pub(super) fn abandon(&self, name: &str) {
        let is_directory = statat(&self.root, name, AtFlags::SYMLINK_NOFOLLOW)
            .is_ok_and(|stat| FileType::from_raw_mode(stat.st_mode) == FileType::Directory);
        if is_directory {
            unlink(&self.root, &format!("{name}/{ANSWER}"), AtFlags::empty());
        }
    }

    /// Removes the queue, every call and the directory itself, as far as they
    /// hold only what the script makes. Anything else, and so the directory
    /// holding it, is left where it is.
    pub(super) fn clear(self: &Arc<Self>) {
        let names: Vec<String> = Dir::read_from(&self.root)
            .into_iter()
            .flatten()
            .take(MAX_CLEARED)
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().to_str().ok().map(str::to_owned))
            .filter(|name| name.starts_with(CALL_PREFIX))
            .collect();
        for name in names {
            match self.call(&name) {
                Ok(call) => call.remove(),
                Err(_) => unlink(&self.root, &name, AtFlags::empty()),
            }
        }
        unlink(&self.root, QUEUE, AtFlags::empty());
        if let Err(error) = std::fs::remove_dir(&self.path) {
            tracing::debug!(%error, "couldn't remove the gate's directory");
        }
    }
}

/// Removes `name` from `directory`, a directory with `AtFlags::REMOVEDIR`,
/// if it is there to remove.
fn unlink(directory: &OwnedFd, name: &str, flags: AtFlags) {
    if let Err(error) = unlinkat(directory, name, flags) {
        tracing::debug!(%error, "couldn't remove a gate entry");
    }
}

impl CallDir {
    /// Reads the hook's input: a regular file of at most [`MAX_REQUEST`]
    /// bytes, holding JSON. It is read through that limit rather than sized
    /// first, as it can grow after a check. Returns it with how many bytes it
    /// took and when the script wrote it, which is when it posted the call.
    ///
    /// # Errors
    ///
    /// When it is anything else, or can't be read.
    pub(super) fn request(&self) -> io::Result<(serde_json::Value, usize, SystemTime)> {
        let flags = OFlags::RDONLY | NO_WAIT;
        let file = File::from(openat(&self.handle, REQUEST, flags, FileMode::empty())?);
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "the hook's input isn't a file",
            ));
        }
        let mut bytes = Vec::new();
        file.take(MAX_REQUEST + 1).read_to_end(&mut bytes)?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_REQUEST {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "the hook's input is too big",
            ));
        }
        let input = serde_json::from_slice(&bytes)?;
        Ok((input, bytes.len(), metadata.modified()?))
    }

    /// Opens the answer FIFO for writing, without waiting for its reader.
    ///
    /// # Errors
    ///
    /// `ENXIO` while nothing reads it yet; another error when it isn't a FIFO.
    pub(super) fn answer(&self) -> io::Result<pipe::Sender> {
        let flags = OFlags::WRONLY | NO_WAIT;
        let handle = openat(&self.handle, ANSWER, flags, FileMode::empty())?;
        pipe::Sender::from_file(File::from(handle))
    }

    /// Removes the call's two entries and its directory, if nothing else is
    /// in it.
    pub(super) fn remove(&self) {
        unlink(&self.handle, ANSWER, AtFlags::empty());
        unlink(&self.handle, REQUEST, AtFlags::empty());
        unlink(&self.relay.root, &self.name, AtFlags::REMOVEDIR);
    }

    /// Where the call's directory is, for a test to plant things in.
    #[cfg(test)]
    pub(super) fn path(&self) -> PathBuf {
        self.relay.path.join(&self.name)
    }
}
