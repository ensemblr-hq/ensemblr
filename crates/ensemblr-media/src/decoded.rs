//! How much memory a picture takes once decoded. A UI keeps every frame of
//! an animation as full RGBA, so a few megabytes of GIF can unpack into
//! gigabytes: a fetch's byte limit alone doesn't bound it.

use std::io::{BufRead, Seek};

use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ImageDecoder as _, ImageError, ImageFormat, ImageReader, Limits};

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
/// one past what fits. A frame that doesn't decode isn't counted, as the
/// UI skips it too (a cut-off last frame, say); `None` when one passes
/// [`limits`], which the UI decodes with none, or when as many fail as
/// could fit, a stream that may never end.
fn frames<'a>(decoder: impl AnimationDecoder<'a>, frame: u64) -> Option<u64> {
    let most = MAX_DECODED / frame.max(1) + 1;
    let (mut counted, mut failed) = (0, 0);
    for decoded in decoder.into_frames() {
        match decoded {
            Ok(_) => counted += 1,
            Err(ImageError::Limits(_)) => return None,
            Err(_) => failed += 1,
        }
        if counted == most || failed == most {
            break;
        }
    }
    (failed < most).then_some(counted)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use image::codecs::gif::GifEncoder;
    use image::codecs::webp::WebPEncoder;
    use image::{Delay, ExtendedColorType, Frame, RgbaImage};

    use super::{MAX_DECODED, fits};

    /// A 16² GIF whose canvas then claims 65535²: 16 GiB a frame.
    pub(crate) fn huge_canvas() -> Vec<u8> {
        let mut bytes = gif(16, 1);
        bytes[6..10].copy_from_slice(&[0xFF; 4]);
        bytes
    }

    /// Where the image descriptor of `gif`'s first frame starts.
    fn first_frame(gif: &[u8]) -> usize {
        let flags = gif[10];
        let mut at = 13
            + if flags & 0x80 == 0 {
                0
            } else {
                3 << ((flags & 7) + 1)
            };
        while gif[at] == 0x21 {
            at += 2;
            while gif[at] != 0 {
                at += usize::from(gif[at]) + 1;
            }
            at += 1;
        }
        assert_eq!(gif[at], 0x2C);
        at
    }

    /// An animated WebP of `count` 1×1 frames on a `side`² canvas, each
    /// decoded as the whole canvas.
    fn webp(side: u32, count: usize) -> Vec<u8> {
        fn chunk(name: [u8; 4], body: &[u8]) -> Vec<u8> {
            let mut chunk = name.to_vec();
            chunk.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
            chunk.extend(body);
            if body.len() % 2 == 1 {
                chunk.push(0);
            }
            chunk
        }
        let u24 = |value: u32| value.to_le_bytes()[..3].to_vec();
        let mut still = Vec::new();
        WebPEncoder::new_lossless(&mut still)
            .encode(&[0; 4], 1, 1, ExtendedColorType::Rgba8)
            .unwrap();
        // Past `RIFF`, its size and `WEBP`: the one `VP8L` chunk.
        let picture = &still[12..];
        // Alpha and animation.
        let mut header = vec![0b0001_0010, 0, 0, 0];
        header.extend(u24(side - 1));
        header.extend(u24(side - 1));
        let mut body = b"WEBP".to_vec();
        body.extend(chunk(*b"VP8X", &header));
        body.extend(chunk(*b"ANIM", &[0; 6]));
        for _ in 0..count {
            let mut frame = [u24(0), u24(0), u24(0), u24(0), u24(100)].concat();
            frame.push(0);
            frame.extend(picture);
            body.extend(chunk(*b"ANMF", &frame));
        }
        chunk(*b"RIFF", &body)
    }

    pub(crate) fn gif(side: u32, count: usize) -> Vec<u8> {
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
    fn an_animated_webp_whose_frames_together_pass_the_budget_does_not_fit() {
        let fitting = usize::try_from(MAX_DECODED / (2048 * 2048 * 4)).unwrap();
        assert!(fits(Cursor::new(webp(2048, fitting))));
        assert!(!fits(Cursor::new(webp(2048, fitting + 1))));
    }

    #[test]
    fn a_gif_whose_last_frame_is_cut_off_fits_as_the_ui_shows_the_rest() {
        let mut bytes = gif(16, 3);
        // The trailer, the last block's end and two bytes of its pixels.
        bytes.truncate(bytes.len() - 4);
        assert!(fits(Cursor::new(bytes)));
    }

    #[test]
    fn a_frame_claiming_more_than_its_canvas_does_not_fit() {
        let mut bytes = gif(16, 1);
        let at = first_frame(&bytes);
        // Its width and height, past the descriptor's mark, left and top.
        bytes[at + 5..at + 9].copy_from_slice(&[0xFF; 4]);
        assert!(!fits(Cursor::new(bytes)));
        assert!(!fits(Cursor::new(huge_canvas())));
    }

    #[test]
    fn a_small_picture_and_what_image_cannot_read_fit() {
        assert!(fits(Cursor::new(gif(16, 3))));
        assert!(fits(Cursor::new(
            b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec()
        )));
    }
}
