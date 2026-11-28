//! The clipboard on macOS: the general pasteboard. Finder puts a copied
//! file there as an item of type `public.file-url`, one item a file, and a
//! picture copied as an image goes there as `public.png`, with its own
//! type after it, the way [`offer`](super::offer) offers it on Linux. The
//! pasteboard can be read and written from any thread.

use ensemblr_lang::Msg;
use std::path::{Path, PathBuf};

use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSData, NSString, NSURL};

use super::offer::{self, Format, PictureError};
use crate::words::msg;

/// What the user hears when a pasted picture can't be kept.
pub(super) const NOWHERE_FOR_PICTURES: Msg = msg("app-nowhere-for-pictures-macos");

/// The pasteboard type of a copied file.
const FILE_URL: &str = "public.file-url";

/// The pasteboard types of the pictures [`offer::formats`] offers, by
/// their MIME types.
const PICTURE_TYPES: [(&str, &str); 7] = [
    (offer::PNG, "public.png"),
    ("image/jpeg", "public.jpeg"),
    ("image/gif", "com.compuserve.gif"),
    ("image/tiff", "public.tiff"),
    ("image/bmp", "com.microsoft.bmp"),
    ("image/webp", "org.webmproject.webp"),
    ("image/heic", "public.heic"),
];

/// The local files on the pasteboard, in order: `None` when it holds none.
pub(super) fn read_copied_files() -> Option<Vec<PathBuf>> {
    let pasteboard = NSPasteboard::generalPasteboard();
    let file_url = NSString::from_str(FILE_URL);
    let paths: Vec<PathBuf> = pasteboard
        .pasteboardItems()?
        .to_vec()
        .iter()
        .filter_map(|item| item.stringForType(&file_url))
        .filter_map(|url| file_path(&url))
        .collect();
    (!paths.is_empty()).then_some(paths)
}

/// The path a file URL names. A file reference URL, as Finder sometimes
/// writes, is resolved to the file's path; any other URL names none.
fn file_path(url: &NSString) -> Option<PathBuf> {
    let path = NSURL::URLWithString(url)?.filePathURL()?.path()?;
    Some(PathBuf::from(path.to_string()))
}

/// Why a picture couldn't be copied.
#[derive(Debug, thiserror::Error)]
enum CopyError {
    #[error(transparent)]
    Picture(#[from] PictureError),
    #[error("the pasteboard didn't take the picture")]
    Refused,
}

/// Puts the picture at `path` on the pasteboard as an image. Returns what
/// to tell the user when it couldn't.
pub(super) fn copy_image(path: &Path) -> Result<(), String> {
    copy(path).map_err(|error| {
        tracing::warn!(%error, path = %path.display(), "couldn't copy a picture to the pasteboard");
        offer::sentence(&error.to_string())
    })
}

fn copy(path: &Path) -> Result<(), CopyError> {
    let formats = offer::formats(&offer::read_picture(path)?)?;
    let pasteboard = NSPasteboard::generalPasteboard();
    let _change_count = pasteboard.clearContents();
    let written = formats
        .iter()
        .filter_map(|format| Some((pasteboard_type(format)?, format)))
        .fold(false, |written, (kind, format)| {
            let data = NSData::with_bytes(&format.bytes);
            pasteboard.setData_forType(Some(&data), &NSString::from_str(kind)) || written
        });
    if written {
        Ok(())
    } else {
        Err(CopyError::Refused)
    }
}

/// The pasteboard type `format` goes on the pasteboard as, if macOS has one.
fn pasteboard_type(format: &Format) -> Option<&'static str> {
    PICTURE_TYPES
        .iter()
        .find(|(mime_type, _)| *mime_type == format.mime_type)
        .map(|(_, kind)| *kind)
}
