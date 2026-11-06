//! An app's icon as a small PNG the app can draw. Launch Services hands
//! over a TIFF of every size in 16-bit float samples, some 70 MB, which
//! GPUI's decoder refuses; this keeps one size and makes it 8-bit RGBA.

use std::io::Cursor;

use tiff::ColorType;
use tiff::decoder::{Decoder, DecodingResult};
use tiff::tags::Tag;

/// The smallest side kept: the title band's 16 pt icon at 2x.
const MIN_SIDE: u32 = 32;

/// `tiff`'s image nearest above [`MIN_SIDE`], as PNG bytes. `None` when it
/// doesn't read or isn't RGBA.
pub(super) fn png(tiff: &[u8]) -> Option<Vec<u8>> {
    let index = pick(tiff)?;
    let mut decoder = Decoder::new(Cursor::new(tiff)).ok()?;
    decoder.seek_to_image(index).ok()?;
    let (width, height) = decoder.dimensions().ok()?;
    let ColorType::RGBA(_) = decoder.colortype().ok()? else {
        return None;
    };
    // ExtraSamples 1: the alpha is associated, so the colours are premultiplied.
    let premultiplied = decoder
        .find_tag_unsigned::<u32>(Tag::ExtraSamples)
        .ok()
        .flatten()
        == Some(1);
    let samples: Vec<f32> = match decoder.read_image().ok()? {
        DecodingResult::U8(samples) => samples.iter().map(|s| f32::from(*s) / 255.).collect(),
        DecodingResult::U16(samples) => samples.iter().map(|s| f32::from(*s) / 65535.).collect(),
        DecodingResult::F16(samples) => samples.iter().map(|s| s.to_f32()).collect(),
        DecodingResult::F32(samples) => samples,
        _ => return None,
    };
    encode(width, height, &rgba8(&samples, premultiplied))
}

/// The index of the smallest image at least [`MIN_SIDE`] wide, else the widest.
fn pick(tiff: &[u8]) -> Option<usize> {
    let mut decoder = Decoder::new(Cursor::new(tiff)).ok()?;
    let mut best: Option<(usize, u32)> = None;
    for index in 0.. {
        let (width, _) = decoder.dimensions().ok()?;
        let better = best.is_none_or(|(_, kept)| {
            if kept < MIN_SIDE {
                width > kept
            } else {
                width >= MIN_SIDE && width < kept
            }
        });
        if better {
            best = Some((index, width));
        }
        if !decoder.more_images() || decoder.next_image().is_err() {
            break;
        }
    }
    best.map(|(index, _)| index)
}

/// Samples in 0..=1, four to a pixel, as straight 8-bit RGBA.
fn rgba8(samples: &[f32], premultiplied: bool) -> Vec<u8> {
    let byte = |value: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=255 first"
        )]
        let byte = (value.clamp(0., 1.) * 255.).round() as u8;
        byte
    };
    samples
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[red, green, blue, alpha]| {
            let alpha = alpha.clamp(0., 1.);
            let straight = |value: f32| {
                if premultiplied && alpha > 0. {
                    value / alpha
                } else {
                    value
                }
            };
            [
                byte(straight(red)),
                byte(straight(green)),
                byte(straight(blue)),
                byte(alpha),
            ]
        })
        .collect()
}

/// `pixels` as a PNG.
fn encode(width: u32, height: u32, pixels: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use tiff::encoder::{TiffEncoder, colortype};

    use super::{png, rgba8};

    /// A TIFF with one square image per side, every pixel `rgba`.
    fn tiff(sides: &[u32], rgba: [u16; 4]) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        let mut encoder = TiffEncoder::new(&mut bytes).unwrap();
        for side in sides {
            let pixels: Vec<u16> = (0..side * side).flat_map(|_| rgba).collect();
            encoder
                .write_image::<colortype::RGBA16>(*side, *side, &pixels)
                .unwrap();
        }
        bytes.into_inner()
    }

    fn decoded(png_bytes: &[u8]) -> (u32, Vec<u8>) {
        let decoder = ::png::Decoder::new(Cursor::new(png_bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        pixels.truncate(info.buffer_size());
        (info.width, pixels)
    }

    #[test]
    fn the_smallest_image_at_least_32_wide_becomes_an_8_bit_png() {
        let icon = png(&tiff(&[1024, 16, 64, 32, 128], [65535, 0, 0, 65535])).unwrap();

        let (width, pixels) = decoded(&icon);
        assert_eq!(width, 32);
        assert_eq!(&pixels[..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn premultiplied_colours_come_out_straight() {
        assert_eq!(rgba8(&[0.25, 0., 0.5, 0.5], true), [128, 0, 255, 128]);
        assert_eq!(rgba8(&[0.25, 0., 0.5, 0.5], false), [64, 0, 128, 128]);
        assert_eq!(rgba8(&[0.3, 0.3, 0.3, 0.], true), [77, 77, 77, 0]);
    }

    #[test]
    fn bytes_that_arent_a_tiff_make_no_icon() {
        assert!(png(b"not an image").is_none());
    }
}
