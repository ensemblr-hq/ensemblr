//! The ways the clipboard offers a copied picture: read with a cap, and
//! encoded as a PNG, which every app that pastes pictures reads, on Linux
//! and on macOS alike.

use std::io::{self, Cursor, Read as _};
use std::path::Path;
use std::sync::Arc;

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ImageFormat, ImageReader};

use crate::desktop::open_plain_file;

/// The largest picture copied, as a file and as the PNG it becomes. A photo
/// from a 50-megapixel camera or an 8K screenshot fits; past that, holding
/// the picture in memory for as long as it's on the clipboard, and asking
/// the app it's pasted into to take it, stops being reasonable.
pub(super) const MAX_PICTURE_BYTES: u64 = 64 << 20;

/// The clipboard type every app that pastes pictures reads.
pub(super) const PNG: &str = "image/png";

/// One way the clipboard offers the picture: its type and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Format {
    pub(super) mime_type: &'static str,
    pub(super) bytes: Arc<[u8]>,
}

/// Why a picture can't be offered.
#[derive(Debug, thiserror::Error)]
pub(super) enum PictureError {
    #[error("couldn't read the picture: {0}")]
    Read(io::Error),
    #[error("the picture is larger than {} MB", MAX_PICTURE_BYTES >> 20)]
    TooLarge,
    #[error("the file isn't a picture that can be copied")]
    NotAPicture,
    #[error("couldn't convert the picture to PNG: {0}")]
    Encode(String),
}

/// The file at `path`, refused past [`MAX_PICTURE_BYTES`].
pub(super) fn read_picture(path: &Path) -> Result<Vec<u8>, PictureError> {
    let file = open_plain_file(path).map_err(PictureError::Read)?;
    let length = file.metadata().map_err(PictureError::Read)?.len();
    if length > MAX_PICTURE_BYTES {
        return Err(PictureError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_PICTURE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(PictureError::Read)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PICTURE_BYTES {
        return Err(PictureError::TooLarge);
    }
    Ok(bytes)
}

/// The ways to offer `picture`, by what its bytes are: a PNG as it is,
/// anything else the app decodes as a PNG first and as itself after, for the
/// apps that take it so.
pub(super) fn formats(picture: &[u8]) -> Result<Vec<Format>, PictureError> {
    let format = image::guess_format(picture).map_err(|_| PictureError::NotAPicture)?;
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
fn to_png(picture: &[u8], format: ImageFormat) -> Result<Vec<u8>, PictureError> {
    let decoded = ImageReader::with_format(Cursor::new(picture), format)
        .decode()
        .map_err(|error| {
            tracing::debug!(%error, "couldn't decode a picture to copy");
            PictureError::NotAPicture
        })?;
    let mut png = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive);
    decoded
        .write_with_encoder(encoder)
        .map_err(|error| PictureError::Encode(error.to_string()))?;
    if u64::try_from(png.len()).unwrap_or(u64::MAX) > MAX_PICTURE_BYTES {
        return Err(PictureError::TooLarge);
    }
    Ok(png)
}

/// `message`, an error's text, as a sentence for the user: a capital first
/// and a full stop after.
pub(super) fn sentence(message: &str) -> String {
    let mut letters = message.chars();
    let first = letters.next().map(|first| first.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), letters.as_str())
}

#[cfg(test)]
pub(super) mod tests;
