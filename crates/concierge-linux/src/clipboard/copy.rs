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
use std::io::{self, Cursor, Read as _, Write as _};
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ImageFormat, ImageReader};
use rustix::event::{PollFd, PollFlags, Timespec};

mod wayland;
mod x11;

/// The largest picture copied, as a file and as the PNG it becomes. A photo
/// from a 50-megapixel camera or an 8K screenshot fits; past that, holding
/// the picture in memory for as long as it's on the clipboard, and asking
/// the app it's pasted into to take it, stops being reasonable.
const MAX_PICTURE_BYTES: u64 = 64 << 20;

/// How long a paste may go without taking any of the picture before it's
/// given up on, so an app that asks and never reads can't stall the
/// clipboard for good.
const STALL_TIMEOUT: Duration = Duration::from_secs(5);

/// What the user hears when there is no clipboard to copy to.
const NO_CLIPBOARD: &str = "There's no clipboard to copy the picture to: the desktop offers neither Wayland data control nor X11.";

/// The clipboard type every app that pastes pictures reads.
const PNG: &str = "image/png";

/// One way the clipboard offers the picture: its type and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Format {
    mime_type: &'static str,
    bytes: Arc<[u8]>,
}

/// Why a picture couldn't be copied.
#[derive(Debug, thiserror::Error)]
enum CopyError {
    #[error("couldn't read the picture: {0}")]
    Read(io::Error),
    #[error("the picture is larger than {} MB", MAX_PICTURE_BYTES >> 20)]
    TooLarge,
    #[error("the file isn't a picture that can be copied")]
    NotAPicture,
    #[error("couldn't convert the picture to PNG: {0}")]
    Encode(String),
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
            let message = self.to_string();
            let mut letters = message.chars();
            let first = letters.next().map(|first| first.to_uppercase().to_string());
            format!("{}{}.", first.unwrap_or_default(), letters.as_str())
        }
    }
}

/// Puts the picture at `path` on the clipboard as an image and leaves a
/// thread serving it. Blocks while the picture is read and the clipboard is
/// taken; returns what to tell the user when either fails.
pub(super) fn image(path: &Path) -> Result<(), String> {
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

/// The file at `path`, refused past [`MAX_PICTURE_BYTES`].
fn read_picture(path: &Path) -> Result<Vec<u8>, CopyError> {
    let file = File::open(path).map_err(CopyError::Read)?;
    let length = file.metadata().map_err(CopyError::Read)?.len();
    if length > MAX_PICTURE_BYTES {
        return Err(CopyError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_PICTURE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(CopyError::Read)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PICTURE_BYTES {
        return Err(CopyError::TooLarge);
    }
    Ok(bytes)
}

/// The ways to offer `picture`, by what its bytes are: a PNG as it is,
/// anything else the app decodes as a PNG first and as itself after, for the
/// apps that take it so.
fn formats(picture: &[u8]) -> Result<Vec<Format>, CopyError> {
    let format = image::guess_format(picture).map_err(|_| CopyError::NotAPicture)?;
    if format == ImageFormat::Png {
        return Ok(vec![Format {
            mime_type: PNG,
            bytes: picture.into(),
        }]);
    }
    let png = to_png(picture, format)?;
    Ok(vec![
        Format {
            mime_type: PNG,
            bytes: png.into(),
        },
        Format {
            mime_type: format.to_mime_type(),
            bytes: picture.into(),
        },
    ])
}

/// `picture`, in `format`, encoded as a PNG.
fn to_png(picture: &[u8], format: ImageFormat) -> Result<Vec<u8>, CopyError> {
    let decoded = ImageReader::with_format(Cursor::new(picture), format)
        .decode()
        .map_err(|error| {
            tracing::debug!(%error, "couldn't decode a picture to copy");
            CopyError::NotAPicture
        })?;
    let mut png = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive);
    decoded
        .write_with_encoder(encoder)
        .map_err(|error| CopyError::Encode(error.to_string()))?;
    if u64::try_from(png.len()).unwrap_or(u64::MAX) > MAX_PICTURE_BYTES {
        return Err(CopyError::TooLarge);
    }
    Ok(png)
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
