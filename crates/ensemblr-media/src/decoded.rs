//! How much memory a picture takes once decoded. A UI keeps every frame of
//! an animation as full RGBA, so a few megabytes of GIF can unpack into
//! gigabytes: a fetch's byte limit alone doesn't bound it.

use std::io::{BufRead, Seek};

use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ImageDecoder as _, ImageFormat, ImageReader, Limits};

/// The most a picture's frames may take decoded, all of them together.
pub const MAX_DECODED: u64 = 256 * 1024 * 1024;

/// Whether the picture `source` holds fits in [`MAX_DECODED`] once decoded,
/// every frame of an animation counted. What `image` can't read (an SVG, a
/// broken file) fits: the UI's own decoder sizes or refuses it.
#[must_use]
pub fn fits<R: BufRead + Seek>(mut source: R) -> bool {
    let Ok(reader) = ImageReader::new(&mut source).with_guessed_format() else {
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
    if source.rewind().is_err() {
        return false;
    }
    let frames = match format {
        Some(ImageFormat::Gif) => GifDecoder::new(source).ok().and_then(|mut decoder| {
            decoder.set_limits(limits()).ok()?;
            frames(decoder, frame)
        }),
        Some(ImageFormat::WebP) => WebPDecoder::new(source).ok().and_then(|decoder| {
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

/// No one frame may take more than [`MAX_DECODED`]: a GIF's frame may
/// claim a size past its canvas.
fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODED);
    limits
}

/// How many frames `decoder` holds, `frame` bytes each, counting only to
/// one past what fits; `None` when one doesn't decode, as the UI would
/// skip it and decode the rest unbounded.
fn frames<'a>(decoder: impl AnimationDecoder<'a>, frame: u64) -> Option<u64> {
    let most = MAX_DECODED / frame.max(1) + 1;
    let mut counted = 0;
    for decoded in decoder
        .into_frames()
        .take(usize::try_from(most).unwrap_or(usize::MAX))
    {
        decoded.ok()?;
        counted += 1;
    }
    Some(counted)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::codecs::gif::GifEncoder;
    use image::{Delay, Frame, RgbaImage};

    use super::{MAX_DECODED, fits};

    fn gif(side: u32, count: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = GifEncoder::new_with_speed(&mut bytes, 30);
            let frames = (0..count).map(|_| {
                Frame::from_parts(
                    RgbaImage::new(side, side),
                    0,
                    0,
                    Delay::from_numer_denom_ms(10, 1),
                )
            });
            encoder.encode_frames(frames).unwrap();
        }
        bytes
    }

    #[test]
    fn an_animation_whose_frames_together_pass_the_budget_does_not_fit() {
        // 2048² RGBA is 16 MiB a frame: 16 fit, 17 don't.
        let fitting = usize::try_from(MAX_DECODED / (2048 * 2048 * 4)).unwrap();
        assert!(fits(Cursor::new(gif(2048, fitting))));
        assert!(!fits(Cursor::new(gif(2048, fitting + 1))));
    }

    #[test]
    fn a_small_picture_and_what_image_cannot_read_fit() {
        assert!(fits(Cursor::new(gif(16, 3))));
        assert!(fits(Cursor::new(
            b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec()
        )));
    }
}
