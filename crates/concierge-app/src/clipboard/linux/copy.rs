//! Copying a picture onto the desktop's clipboard as an image, for the menu
//! on a Task's files.
//!
//! GPUI writes only text to the clipboard on Wayland, and on X11 too, so the
//! app owns the clipboard itself: through the compositor's data-control
//! protocol on Wayland, and through the X server where the compositor has
//! none (GNOME's, which carries Xwayland's clipboard over to Wayland apps) or
//! there is no Wayland. Either way the picture is offered as `image/png`,
//! which every app that pastes pictures reads, and a thread of its own
//! serves it until another copy, the app's or anyone's, takes the clipboard.
//! GPUI's connections are never touched.

use std::fs::File;
use std::io::{self, Write as _};
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec};

use crate::clipboard::offer::{Format, PictureError, formats, read_picture, sentence};

mod wayland;
mod x11;

/// How long a paste may go without taking any of the picture before it's
/// given up on, so an app that asks and never reads can't stall the
/// clipboard for good.
const STALL_TIMEOUT: Duration = Duration::from_secs(5);

/// What the user hears when there is no clipboard to copy to.
const NO_CLIPBOARD: &str = "There's no clipboard to copy the picture to: the desktop offers neither Wayland data control nor X11.";

/// Why a picture couldn't be copied.
#[derive(Debug, thiserror::Error)]
enum CopyError {
    #[error(transparent)]
    Picture(#[from] PictureError),
    /// No Wayland compositor to ask.
    #[error("no Wayland compositor: {0}")]
    NoWayland(String),
    /// The compositor offers neither data-control protocol.
    #[error("the compositor offers no data-control protocol")]
    NoDataControl,
    /// No X server to ask.
    #[error("no X server: {0}")]
    NoX11(String),
    #[error("the Wayland connection failed: {0}")]
    Wayland(String),
    #[error("the X11 connection failed: {0}")]
    X11(String),
    #[error("another app took the clipboard first")]
    Taken,
    #[error("couldn't start serving the clipboard: {0}")]
    Thread(io::Error),
}

impl CopyError {
    /// Whether this only says there is no clipboard of the kind, rather than
    /// that copying to it went wrong.
    const fn is_absent(&self) -> bool {
        matches!(
            self,
            Self::NoWayland(_) | Self::NoDataControl | Self::NoX11(_)
        )
    }

    /// What to tell the user.
    fn user_message(&self) -> String {
        if self.is_absent() {
            NO_CLIPBOARD.to_owned()
        } else {
            sentence(&self.to_string())
        }
    }
}

/// Puts the picture at `path` on the clipboard as an image and leaves a
/// thread serving it. Blocks while the picture is read and the clipboard is
/// taken; returns what to tell the user when either fails.
pub(in crate::clipboard) fn image(path: &Path) -> Result<(), String> {
    copy(path).map_err(|error| {
        tracing::warn!(%error, path = %path.display(), "couldn't copy a picture to the clipboard");
        error.user_message()
    })
}

fn copy(path: &Path) -> Result<(), CopyError> {
    let formats: Arc<[Format]> = formats(&read_picture(path)?)?.into();
    match wayland::own(Arc::clone(&formats)) {
        Err(error) if error.is_absent() => {
            tracing::debug!(%error, "copying the picture to the X11 clipboard instead");
            x11::own(&formats)
        }
        owned => owned,
    }
}

/// The bytes the clipboard offers as `mime_type`, if it offers that type.
fn bytes_for<'a>(formats: &'a [Format], mime_type: &str) -> Option<&'a Arc<[u8]>> {
    formats
        .iter()
        .find(|format| format.mime_type == mime_type)
        .map(|format| &format.bytes)
}

/// Writes all of `bytes` into `fd` for an app pasting them, and closes it.
/// Gives up when the app takes none of them for [`STALL_TIMEOUT`].
fn write_paste(fd: OwnedFd, bytes: &[u8]) -> io::Result<()> {
    write_within(fd, bytes, STALL_TIMEOUT)
}

/// Writes all of `bytes` into `fd`, giving up when it takes none of them for
/// `stall`.
fn write_within(fd: OwnedFd, bytes: &[u8], stall: Duration) -> io::Result<()> {
    rustix::io::ioctl_fionbio(&fd, true)?;
    let mut file = File::from(fd);
    let mut rest = bytes;
    while !rest.is_empty() {
        match file.write(rest) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(written) => rest = rest.get(written..).unwrap_or_default(),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if !wait_for(&file, PollFlags::OUT, Instant::now() + stall)? {
                    return Err(io::ErrorKind::TimedOut.into());
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Waits until `fd` is ready for `flags`, or `deadline` passes: `false` when
/// it passed first.
fn wait_for(fd: impl AsFd, flags: PollFlags, deadline: Instant) -> io::Result<bool> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Ok(false);
    }
    let timeout =
        Timespec::try_from(left).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut fds = [PollFd::new(&fd, flags)];
    match rustix::event::poll(&mut fds, Some(&timeout)) {
        Ok(0) => Ok(false),
        Ok(_) | Err(rustix::io::Errno::INTR) => Ok(true),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests;
