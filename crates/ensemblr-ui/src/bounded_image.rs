//! Every picture file the apps draw, read and decoded with one budget.
//! GPUI keeps every frame of an animation as full RGBA, so a few megabytes
//! of GIF can unpack into gigabytes: a fetch's byte limit alone doesn't
//! bound it. [`Bounded`] reads the file once, checks those bytes against
//! [`MAX_DECODED`] and decodes the same bytes, so a file swapped after a
//! check is never drawn unchecked.

use std::future::Future;
use std::io::{Cursor, Read as _};
use std::path::Path;
use std::sync::Arc;

use gpui::{App, Asset, Image, ImageCacheError, ImageSource, RenderImage, SvgRenderer};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ImageDecoder as _, ImageFormat, ImageReader, Limits};

use crate::timeline::read_pictures::{LARGEST, TOO_LARGE, UNREADABLE};

/// The most a picture's frames may take decoded, all of them together.
pub const MAX_DECODED: u64 = 256 * 1024 * 1024;

/// GPUI's loader for a picture file within the budget: an error whose
/// [`ImageCacheError::Asset`] says why it doesn't show.
#[derive(Debug)]
pub enum Bounded {}

impl Asset for Bounded {
    type Source = Arc<Path>;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(path: Arc<Path>, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let svg = cx.svg_renderer();
        async move { decode(&path, svg) }
    }
}

/// The picture at `path` for `img(..)`, through [`Bounded`].
#[must_use]
pub fn source(path: impl Into<Arc<Path>>) -> ImageSource {
    let path = path.into();
    ImageSource::Custom(Arc::new(move |window, cx| {
        window.use_asset::<Bounded>(&path, cx)
    }))
}

/// Why a [`Bounded`] load failed, as a placeholder says it.
#[must_use]
pub fn reason(error: &ImageCacheError) -> &str {
    match error {
        ImageCacheError::Asset(reason) => reason,
        _ => UNREADABLE,
    }
}

fn decode(path: &Path, svg: SvgRenderer) -> Result<Arc<RenderImage>, ImageCacheError> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(LARGEST + 1)
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).map_or(true, |read| read > LARGEST) || !fits(&bytes) {
        return Err(ImageCacheError::Asset(TOO_LARGE.into()));
    }
    let format = gpui_format(&bytes).ok_or_else(|| ImageCacheError::Asset(UNREADABLE.into()))?;
    Ok(Image::from_bytes(format, bytes).to_image_data(svg)?)
}

/// The format GPUI decodes `bytes` as: what `image` recognises, else an SVG,
/// as GPUI's own loader guesses.
fn gpui_format(bytes: &[u8]) -> Option<gpui::ImageFormat> {
    let Ok(format) = image::guess_format(bytes) else {
        return Some(gpui::ImageFormat::Svg);
    };
    Some(match format {
        ImageFormat::Png => gpui::ImageFormat::Png,
        ImageFormat::Jpeg => gpui::ImageFormat::Jpeg,
        ImageFormat::WebP => gpui::ImageFormat::Webp,
        ImageFormat::Gif => gpui::ImageFormat::Gif,
        ImageFormat::Bmp => gpui::ImageFormat::Bmp,
        ImageFormat::Tiff => gpui::ImageFormat::Tiff,
        ImageFormat::Ico => gpui::ImageFormat::Ico,
        ImageFormat::Pnm => gpui::ImageFormat::Pnm,
        _ => return None,
    })
}

/// Whether the picture in `bytes` fits in [`MAX_DECODED`] once decoded,
/// every frame of an animation counted. A gzip stream, a compressed SVG,
/// doesn't: usvg would expand it with no limit. Another picture `image`
/// can't read (an SVG, a broken file) fits: GPUI's decoder sizes or
/// refuses it.
#[must_use]
pub fn fits(bytes: &[u8]) -> bool {
    if gzipped(bytes) {
        return false;
    }
    let Ok(reader) = ImageReader::new(Cursor::new(bytes)).with_guessed_format() else {
        return true;
    };
    let format = reader.format();
    let Ok((width, height)) = reader.into_dimensions() else {
        return true;
    };
    let frame = u64::from(width) * u64::from(height) * 4;
    if frame > MAX_DECODED {
        return false;
    }
    let frames = match format {
        Some(ImageFormat::Gif) => {
            GifDecoder::new(Cursor::new(bytes))
                .ok()
                .and_then(|mut decoder| {
                    decoder.set_limits(limits()).ok()?;
                    frames(decoder, frame)
                })
        }
        Some(ImageFormat::WebP) => WebPDecoder::new(Cursor::new(bytes))
            .ok()
            .and_then(|decoder| {
                if decoder.has_animation() {
                    frames(decoder, frame)
                } else {
                    Some(1)
                }
            }),
        _ => Some(1),
    };
    frames.is_some_and(|frames| frames.saturating_mul(frame) <= MAX_DECODED)
}

/// Whether `bytes` are a gzip stream, as a compressed SVG is: usvg expands
/// one with no limit on what it unpacks to.
pub(crate) fn gzipped(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1f, 0x8b])
}

/// No one frame may take more than [`MAX_DECODED`]: a GIF's frame may
/// claim a size past its canvas.
fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODED);
    limits
}

/// How many frames `decoder` holds, `frame` bytes each, counting only to
/// one past what fits; `None` once one fails. `image`'s GIF frames never
/// end after a cut-off one (gif 0.14's `UnexpectedEof` isn't the I/O error
/// `image` 0.25 stops on) and GPUI skips failed frames, so it would decode
/// such a GIF forever.
fn frames<'a>(decoder: impl AnimationDecoder<'a>, frame: u64) -> Option<u64> {
    let most = MAX_DECODED / frame.max(1);
    let mut counted = 0;
    for decoded in decoder.into_frames() {
        decoded.ok()?;
        counted += 1;
        if counted > most {
            break;
        }
    }
    Some(counted)
}

#[cfg(test)]
mod tests;
